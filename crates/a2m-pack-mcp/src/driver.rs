//! The driver of the mode `mcp`: one connection per surface and identity,
//! the server's tool list compared with the mapping's pins, and one call of
//! one mapped tool per step.
//!
//! It never retries, never reaches a tool the mapping does not name, and
//! says of every failure whether the call was sent.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use a2m_auth::{ChallengeScheme, CredentialSink, SessionLease};
use a2m_core::{Coverage, Digest, RecordKey, Redact, Secret, Step, Value, Values};
use a2m_logs::{Acting, Detail};
use a2m_provider::{
    BoxFuture, Capture, Cleanup, Deadline, Driver, DriverHealth, Observed, PrepareContext,
    Prepared, StepFailure, StepInput, StepOutcome, SurfaceRef,
};
use serde_json::{Value as Json, json};

use crate::client::{Client, HttpLink, Limits, Link, Revision, ToolResult};
use crate::codes::{self, unsent};
use crate::json::{
    ToolDefinition, cannot_hold_free_text, canonical, definition_digest, digest_text, fits,
    from_json, parse_digest, to_json, unchecked_keywords,
};
use crate::mapping::{
    CallPayload, ErrorClasses, LOCAL_ADDRESS, Mapping, RESULT_JSON_TEXT, RESULT_TEXT, Section,
    SurfaceFields, ToolEntry,
};
use crate::names;
use crate::screens::{self, CheckPayload, ScreenSection};

/// What a connection reaches, as the run's own surface states it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum FarEnd {
    /// A remote server, at the surface's address in the run's environment,
    /// or a local service at the address its discovery file named once the
    /// service proved it holds the pinned key.
    Http { address: String },
    /// A local service named by its discovery file, before the file is
    /// read (decision 0534). `prepare` resolves it to `Http` at every pass.
    Service {
        file: String,
        key: crate::service::ServiceKey,
    },
    /// A local server program, as the surface declares it.
    Program {
        path: String,
        digest: Option<String>,
        /// The entry file a launcher runs, and the digest that pins it.
        entry: Option<(String, String)>,
        launcher_args: Vec<String>,
        args: Vec<String>,
        environment: BTreeMap<String, String>,
        pass_environment: Vec<String>,
    },
}

impl FarEnd {
    /// The far end the run's surface names, checked against what the run
    /// may reach. It is worked out at every `prepare`, whether or not a
    /// connection is open already, so an open connection never stands in
    /// for a check.
    fn of(cx: &PrepareContext<'_>, fields: &SurfaceFields) -> Result<Self, StepFailure> {
        let address = cx.surface.surface.address.as_str();
        if let Some(file) = crate::service::discovery_path(address) {
            // The compiler refuses each of these (`mcp.service_unpinned`);
            // the driver is the second line behind it.
            let key = fields
                .service_identity
                .as_deref()
                .and_then(crate::service::ServiceKey::parse);
            let (Some(key), None, true) = (
                key,
                fields.program.as_deref(),
                crate::service::path_is_usable(file),
            ) else {
                return Err(unsent(codes::compiled_target_unreadable(
                    "a surface named by a discovery file gives its absolute path, pins the service's key, and names no program",
                )));
            };
            if !cx.destinations.contains(address) {
                return Err(unsent(codes::not_granted(
                    "The discovery file of the local service is not among the addresses this run may reach.",
                )));
            }
            return Ok(Self::Service {
                file: file.to_owned(),
                key,
            });
        }
        // A key pins a service named by its discovery file. An environment
        // that gives such a surface a plain address in place of the file
        // would leave the key unchecked, so it is refused, not ignored.
        if fields.service_identity.is_some() {
            return Err(unsent(codes::not_granted(
                "The run's environment gives a surface that pins a local service's key an address that is not a discovery file, so the key could not be checked.",
            )));
        }
        if let Some(program) = fields.program.as_deref() {
            if address != LOCAL_ADDRESS {
                return Err(unsent(codes::compiled_target_unreadable(
                    "a surface with a local server program must have the address `stdio`",
                )));
            }
            // The program must be one the run's compiled target declares for
            // the surface, with the digest the surface states. The supervisor
            // asks the same when it starts a program; this asks it of a
            // program that is running already.
            let pinned = fields.digest.as_deref().and_then(parse_digest);
            let declared = cx.surface.surface.programs.iter().any(|declared| {
                declared.path == program && (declared.digest.is_none() || declared.digest == pinned)
            });
            if !declared {
                return Err(unsent(codes::not_granted(
                    "The local server program of the surface is not one the published compiled target declares for it.",
                )));
            }
            // An entry file is started only pinned, and only as the compiled
            // target declares it for the surface (decision 0371).
            let entry = match (fields.entry.as_deref(), fields.entry_digest.as_deref()) {
                (None, None) => None,
                (Some(entry), Some(stated)) => {
                    let pinned = parse_digest(stated);
                    let declared =
                        pinned.is_some()
                            && cx.surface.surface.programs.iter().any(|declared| {
                                declared.path == entry && declared.digest == pinned
                            });
                    if !declared {
                        return Err(unsent(codes::not_granted(
                            "The entry file of the surface's local server is not one the published compiled target declares for it, pinned by its digest.",
                        )));
                    }
                    Some((entry.to_owned(), stated.to_owned()))
                }
                _ => {
                    return Err(unsent(codes::compiled_target_unreadable(
                        "a surface names an entry file and no digest for it, or a digest and no entry file",
                    )));
                }
            };
            if entry.is_none() && !fields.launcher_args.is_empty() {
                return Err(unsent(codes::compiled_target_unreadable(
                    "a surface gives a launcher's arguments and names no entry file",
                )));
            }
            // Whatever the compiled target holds, the engine's own variables
            // and credentials never reach a program through its environment.
            if let Some((name, why)) = fields
                .environment
                .keys()
                .chain(fields.pass_environment.iter())
                .find_map(|name| crate::mapping::refused_variable(name).map(|why| (name, why)))
            {
                return Err(unsent(codes::variable_refused(name, why)));
            }
            return Ok(Self::Program {
                path: program.to_owned(),
                digest: fields.digest.clone(),
                entry,
                launcher_args: fields.launcher_args.clone(),
                args: fields.args.clone(),
                environment: fields.environment.clone(),
                pass_environment: fields.pass_environment.clone(),
            });
        }
        #[cfg(not(feature = "tls"))]
        if address.starts_with("https://") {
            return Err(unsent(codes::tls_not_enabled()));
        }
        if !address.starts_with("http://") && !address.starts_with("https://") {
            return Err(unsent(codes::compiled_target_unreadable(
                "a surface of the kind `mcp` has an `http://` or `https://` address, or the address `stdio` with a program",
            )));
        }
        // A user name or a password in the address is a credential the
        // HTTP client would send on its own, in plain text over `http`,
        // past the link check that counts only a session's credentials
        // (decision 0188). A credential comes from a session, never from
        // the address (MC-1, decision 0194).
        let parsed = reqwest::Url::parse(address).map_err(|_| {
            unsent(codes::compiled_target_unreadable(
                "the surface's address is not an address",
            ))
        })?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(unsent(codes::compiled_target_unreadable(
                "the surface's address holds a user name or a password; a credential comes from a session",
            )));
        }
        if !cx.destinations.contains(address) {
            return Err(unsent(codes::not_granted(
                "The address of the upstream server is not among the addresses this run may reach.",
            )));
        }
        Ok(Self::Http {
            address: address.to_owned(),
        })
    }
}

/// Which connection: one surface of one target in one environment, for one
/// session at one epoch of its credentials, to one far end, in one protocol
/// revision. Two identities never share one, and a compiled target that names
/// another address, program, or revision is never served by the connection an
/// earlier compiled target opened.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ConnKey {
    target: String,
    environment: String,
    surface: String,
    /// The session and the epoch of its credentials; nothing for a surface
    /// with no session.
    session: Option<(String, u64)>,
    /// The address, or the program with its digest, arguments, and
    /// environment.
    far_end: FarEnd,
    /// The protocol revision the connection speaks.
    revision: &'static str,
}

impl ConnKey {
    /// Whether `other` is a connection of the same surface and session that
    /// this key replaces: its credentials are of another epoch, or it
    /// reaches another far end, or it speaks another revision.
    fn replaces(&self, other: &Self) -> bool {
        other != self
            && other.target == self.target
            && other.environment == self.environment
            && other.surface == self.surface
            && other.session.as_ref().map(|(session, _)| session)
                == self.session.as_ref().map(|(session, _)| session)
    }
}

/// One open connection.
struct Connection {
    client: Client,
    /// The digest of the local server program that runs, when there is one.
    program_digest: Option<Digest>,
}

impl Connection {
    /// Whether the program that runs is the one `far_end` pins: the digest
    /// the supervisor measured when it started the program is the digest
    /// the surface states. True for a remote server, and for a program the
    /// surface does not pin.
    fn runs_what(&self, far_end: &FarEnd) -> bool {
        match (far_end, &self.program_digest) {
            (
                FarEnd::Program {
                    digest: Some(pinned),
                    ..
                },
                Some(running),
            ) => parse_digest(pinned).as_ref() == Some(running),
            _ => true,
        }
    }
}

/// The open connections, by surface and identity.
#[derive(Default)]
pub(crate) struct Connections {
    open: tokio::sync::Mutex<BTreeMap<ConnKey, Arc<Connection>>>,
}

/// The server's tool list as it was last read.
#[derive(Debug, Clone)]
struct Listing {
    /// The tools in the order the server lists them.
    order: Vec<String>,
    tools: BTreeMap<String, ToolDefinition>,
    /// When it was read. It decides only whether the list is read again;
    /// it is never part of a result.
    read_at: tokio::time::Instant,
}

impl Listing {
    fn of(tools: Vec<ToolDefinition>) -> Self {
        let mut listing = Self {
            order: Vec::new(),
            tools: BTreeMap::new(),
            read_at: tokio::time::Instant::now(),
        };
        for tool in tools {
            if !listing.tools.contains_key(&tool.name) {
                listing.order.push(tool.name.clone());
            }
            listing.tools.insert(tool.name.clone(), tool);
        }
        listing
    }
}

/// How a mapped tool stands to its pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pin {
    Matches,
    Changed,
    Gone,
    Unpinned,
}

impl Pin {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Matches => "matches",
            Self::Changed => "changed",
            Self::Gone => "gone",
            Self::Unpinned => "unpinned",
        }
    }
}

fn pin_of(entry: &ToolEntry, listed: Option<&ToolDefinition>) -> Pin {
    match (entry.digest.as_deref().and_then(parse_digest), listed) {
        (None, _) => Pin::Unpinned,
        (Some(_), None) => Pin::Gone,
        (Some(pinned), Some(definition)) if definition_digest(definition) == pinned => Pin::Matches,
        (Some(_), Some(_)) => Pin::Changed,
    }
}

/// What `prepare` acquired for one run.
struct State {
    /// The run, which every call names to the server (decision 0538).
    run: a2m_core::RunId,
    key: ConnKey,
    conn: Arc<Connection>,
    surface: String,
    mapping: Mapping,
    /// The screen models of the compiled target (decision 0539).
    screens: ScreenSection,
    listing: Listing,
}

/// Collects what a session's provider places for an HTTP connection.
#[derive(Default)]
struct HeaderSink {
    headers: Vec<(String, Secret)>,
    /// Something was placed that an MCP connection has no place for.
    other: bool,
    /// The name of the first header placed whose name begins `a2m-`: one
    /// of the product's own carriers between its parts, never kept and
    /// never sent (decision 0270).
    product_header: Option<String>,
}

impl CredentialSink for HeaderSink {
    fn header(&mut self, name: &str, value: &Secret) {
        let product = name
            .get(..4)
            .is_some_and(|start| start.eq_ignore_ascii_case("a2m-"));
        if product {
            self.product_header.get_or_insert_with(|| name.to_owned());
            return;
        }
        self.headers
            .push((name.to_owned(), Secret::new(value.expose())));
    }

    fn cookie(&mut self, _origin: &str, _name: &str, _value: &Secret) {
        self.other = true;
    }

    fn tls_identity(&mut self, _certificate: &[u8], _key: &Secret) {
        self.other = true;
    }

    fn challenge_credential(&mut self, _scheme: ChallengeScheme, _user: &str, _secret: &Secret) {
        self.other = true;
    }
}

/// The driver of the mode `mcp`.
pub struct McpDriver {
    conns: Connections,
    redact: Arc<dyn Redact>,
    limits: Limits,
}

impl std::fmt::Debug for McpDriver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpDriver").finish_non_exhaustive()
    }
}

impl McpDriver {
    pub(crate) fn new(redact: Arc<dyn Redact>, limits: Limits) -> Self {
        Self {
            conns: Connections::default(),
            redact,
            limits,
        }
    }

    /// Starts the surface's local server program through the supervisor and
    /// connects over its standard streams, on every system.
    ///
    /// Before anything starts, the program is held to the provider's check
    /// of who may change it, as the command pack's programs are (decision
    /// 0250): its file and every folder on the way to it must be closed to
    /// other users, and it may not be a shell, an interpreter, a batch file,
    /// or a script. No group counts as the administrators' beyond the
    /// system's own: the pack has no setting that names one.
    ///
    /// A surface that names an entry file starts its program as a launcher
    /// of the provider's closed table of interpreter forms, in its one form,
    /// given the entry file and then the surface's arguments; the entry
    /// file is checked and its digest measured before every start (decision
    /// 0371). A package runner is refused whatever the surface names.
    async fn open_local(
        &self,
        cx: &PrepareContext<'_>,
        fields: &SurfaceFields,
        program: &str,
    ) -> Result<Connection, StepFailure> {
        use a2m_provider::{
            EnvAllowlist, LaunchSpec, ProgramRef, ProgramRefused, ProgramRole, ProgramTrust,
            SubsystemKind, check_program,
        };

        // A package runner fetches what it runs as it starts: refused, by
        // its declared name and by the name of the file the path leads to,
        // with what to do instead (decision 0299, point 5).
        let real = {
            let program = program.to_owned();
            tokio::task::spawn_blocking(move || std::fs::canonicalize(program).ok())
                .await
                .ok()
                .flatten()
        };
        let names = std::iter::once(std::path::PathBuf::from(program)).chain(real);
        if names
            .clone()
            .any(|name| crate::mapping::is_package_runner(&name.to_string_lossy()))
        {
            return Err(unsent(codes::package_runner_refused(program)));
        }
        let entry = fields.entry.as_deref().zip(fields.entry_digest.as_deref());
        // A launcher runs an entry file only in the one form the provider's
        // closed table gives it, by both names (decision 0371).
        if entry.is_some() {
            for name in names {
                let why = match a2m_provider::interpreter_form(
                    &name.to_string_lossy(),
                    &fields.launcher_args,
                ) {
                    Ok(()) => continue,
                    Err(a2m_provider::InterpreterRefused::NotItsForm(_)) => {
                        "the arguments given before the entry file are not its launcher's form"
                    }
                    Err(_) => "it is not a launcher of the provider's table",
                };
                return Err(unsent(codes::launcher_not_in_table(program, why)));
            }
        }
        let role = if entry.is_some() {
            ProgramRole::Interpreter
        } else {
            ProgramRole::Program
        };
        let checked = std::path::PathBuf::from(program);
        let verdict = tokio::task::spawn_blocking(move || {
            check_program(&checked, &ProgramTrust::default(), role)
        })
        .await
        .unwrap_or(Err(ProgramRefused::Missing));
        if let Err(why) = verdict {
            let noun = if entry.is_some() {
                "launcher of the local server"
            } else {
                "local server program"
            };
            return Err(unsent(codes::file_refused(&why, program, noun)));
        }
        let mut args: Vec<std::ffi::OsString> = Vec::new();
        if let Some((entry, stated)) = entry {
            let pinned = parse_digest(stated).ok_or_else(|| {
                unsent(codes::compiled_target_unreadable(
                    "the entry file's digest is not a SHA-256 digest",
                ))
            })?;
            checked_entry(entry, pinned).await?;
            args.extend(fields.launcher_args.iter().map(Into::into));
            args.push(entry.into());
        }
        args.extend(fields.args.iter().map(Into::into));
        let spec = LaunchSpec {
            program: ProgramRef {
                path: program.into(),
                digest: fields.digest.as_deref().and_then(parse_digest),
            },
            args,
            env: EnvAllowlist {
                pass: passed(&fields.pass_environment),
                set: fields
                    .environment
                    .iter()
                    .map(|(name, value)| (name.clone(), value.into()))
                    .collect(),
            },
            cwd: None,
            kind: SubsystemKind::new("mcp_server").map_err(unsent)?,
            place: None,
        };
        // The program's own protocol runs over its standard input and
        // output: on Linux and macOS the two ends of the pipe are placed on
        // descriptors 0 and 1, on Windows they are its standard handles.
        let link = cx
            .supervisor
            .start_on_standard_streams(spec)
            .await
            .map_err(unsent)?;
        let program_digest = link.program_digest;
        let stdio = crate::client::StdioLink::new(
            link.to_child,
            link.from_child,
            Some((cx.supervisor.clone(), link.id)),
            self.limits,
        );
        let client = Client::connect(
            Link::Stdio(stdio),
            Revision::of(fields.revision.as_deref()),
            self.limits,
            cx.deadline,
        )
        .await?;
        Ok(Connection {
            client,
            program_digest: Some(program_digest),
        })
    }

    async fn open(
        &self,
        cx: &PrepareContext<'_>,
        lease: Option<&SessionLease>,
        fields: &SurfaceFields,
        far_end: &FarEnd,
    ) -> Result<Connection, StepFailure> {
        let mut sink = HeaderSink::default();
        if let Some(lease) = lease {
            lease.apply(&mut sink).map_err(unsent)?;
        }
        if let Some(name) = &sink.product_header {
            return Err(unsent(codes::product_header_refused(name)));
        }
        if sink.other {
            return Err(unsent(codes::not_built(
                "use a credential that is not a request header on a connection to an upstream server",
            )));
        }
        let address = match far_end {
            FarEnd::Program { path, .. } => {
                if !sink.headers.is_empty() {
                    return Err(unsent(codes::not_built(
                        "hand a credential to a local server program: the supervisor has no private way to give one to a program on a foreign link",
                    )));
                }
                return self.open_local(cx, fields, path).await;
            }
            // `FarEnd::of` checked the address against the run's
            // destinations, or the service named by its discovery file
            // proved itself at it.
            FarEnd::Http { address } => address,
            FarEnd::Service { .. } => {
                return Err(unsent(codes::compiled_target_unreadable(
                    "a local service was not resolved before its connection was opened",
                )));
            }
        };
        let link = HttpLink::new(
            address,
            sink.headers,
            fields.accepts_unencrypted(),
            self.limits,
        )?;
        let client = Client::connect(
            Link::Http(link),
            Revision::of(fields.revision.as_deref()),
            self.limits,
            cx.deadline,
        )
        .await?;
        Ok(Connection {
            client,
            program_digest: None,
        })
    }

    /// The connection for `key`, reused while it lives, opened otherwise.
    /// A connection of the same surface and session under another key is
    /// closed, and its program with it: its credentials were replaced, or
    /// the compiled target now names another far end or revision.
    async fn connection(
        &self,
        key: &ConnKey,
        cx: &PrepareContext<'_>,
        lease: Option<&SessionLease>,
        fields: &SurfaceFields,
    ) -> Result<Arc<Connection>, StepFailure> {
        let mut open = self.conns.open.lock().await;
        let replaced: Vec<ConnKey> = open
            .keys()
            .filter(|other| key.replaces(other))
            .cloned()
            .collect();
        for old in replaced {
            if let Some(conn) = open.remove(&old) {
                conn.client.close().await;
            }
        }
        if let Some(conn) = open.get(key) {
            if !conn.client.lost() && conn.runs_what(&key.far_end) {
                return Ok(Arc::clone(conn));
            }
            if let Some(dead) = open.remove(key) {
                dead.client.close().await;
            }
        }
        let conn = Arc::new(self.open(cx, lease, fields, &key.far_end).await?);
        open.insert(key.clone(), Arc::clone(&conn));
        Ok(conn)
    }
}

impl State {
    fn pin(&self, tool: &str) -> Option<Pin> {
        self.mapping
            .tools
            .get(tool)
            .map(|entry| pin_of(entry, self.listing.tools.get(tool)))
    }

    /// What the `list_tools` step returns: the server's list as canonical
    /// JSON, with how each tool stands to the mapping.
    fn listing_values(&self) -> Values {
        let tools: Vec<Json> = self
            .listing
            .order
            .iter()
            .filter_map(|name| self.listing.tools.get(name))
            .map(|tool| {
                let mut unchecked = unchecked_keywords(&tool.input_schema);
                if let Some(output) = &tool.output_schema {
                    unchecked.extend(unchecked_keywords(output));
                }
                json!({
                    "name": tool.name,
                    "digest": digest_text(&definition_digest(tool)),
                    "read_only": tool.marked_read_only(),
                    "free_text": tool.takes_free_text(),
                    "unchecked_keywords": unchecked,
                    "input_schema": tool.input_schema,
                    "output_schema": tool.output_schema,
                    "annotations": tool.annotations,
                    "title": tool.title,
                    "description": tool.description,
                    "pin": self.pin(&tool.name).map_or("unmapped", Pin::as_str),
                })
            })
            .collect();
        let gone: Vec<&String> = self
            .mapping
            .tools
            .keys()
            .filter(|name| !self.listing.tools.contains_key(*name))
            .collect();
        let server = |name: &str, version: &str| json!({"name": name, "version": version});
        let listing = json!({
            "surface": self.surface,
            "server": self.conn.client.server.as_ref().map(|seen| server(&seen.name, &seen.version)),
            "mapped_server": self.mapping.server.as_ref().map(|seen| server(&seen.name, &seen.version)),
            "program_digest": self.conn.program_digest.as_ref().map(digest_text),
            "tools": tools,
            "gone": gone,
        });
        Values::new().with("listing", canonical(&listing))
    }
}

/// Holds the entry file of a server started through a launcher to what it
/// must be before every start (decision 0371): it and every folder on the
/// way to it closed to other users, as the provider checks a file the
/// engine wrote, and its bytes the ones `pinned` names. It is run where it
/// lies, so that the files it loads beside it load; those are not pinned.
async fn checked_entry(entry: &str, pinned: Digest) -> Result<(), StepFailure> {
    use a2m_provider::{ProgramRefused, ProgramRole, ProgramTrust, check_program};
    let path = std::path::PathBuf::from(entry);
    let verdict = tokio::task::spawn_blocking(move || {
        check_program(&path, &ProgramTrust::default(), ProgramRole::Script)?;
        let bytes = std::fs::read(&path).map_err(|_| ProgramRefused::Missing)?;
        Ok::<Digest, ProgramRefused>(Digest::of(&bytes))
    })
    .await
    .unwrap_or(Err(ProgramRefused::Missing));
    match verdict {
        Ok(found) if found == pinned => Ok(()),
        Ok(_) => Err(unsent(codes::entry_digest_changed(entry, "as it lies"))),
        Err(why) => Err(unsent(codes::file_refused(
            &why,
            entry,
            "entry file of the local server",
        ))),
    }
}

/// The names a local server program is given from the engine's own
/// environment: those its surface lists, and on Windows the system's root
/// folder, without which a program there cannot load the system's own
/// libraries. The supervisor gives a child nothing else of the engine's
/// environment, and never one of the engine's own variables or one that
/// makes a program load other code.
fn passed(listed: &[String]) -> Vec<String> {
    let pass = listed.to_vec();
    #[cfg(windows)]
    let pass = {
        let mut pass = pass;
        if !pass
            .iter()
            .any(|name| name.eq_ignore_ascii_case("SystemRoot"))
        {
            pass.push("SystemRoot".to_owned());
        }
        pass
    };
    pass
}

/// The `_meta` key under which a call names its run (decision 0538).
pub(crate) const META_RUN: &str = "anything2mcp/run_id";
/// The `_meta` key under which a call names who the run acts for.
pub(crate) const META_CHAIN: &str = "anything2mcp/principal_chain";

/// What a call tells the server of who it is made for, in its `_meta`
/// (decision 0538): the run, and the chain from the person through each
/// agent and the client to the tool. Labels for the server to show; they
/// authorize nothing. The client's label is the run's own record of it,
/// passed through the redactor again.
fn attribution(
    run: a2m_core::RunId,
    chain: Option<&a2m_provider::PrincipalChain>,
    redact: &dyn Redact,
) -> Json {
    let mut meta = serde_json::Map::new();
    meta.insert(META_RUN.to_owned(), Json::String(run.to_string()));
    if let Some(chain) = chain {
        let mut links = vec![json!({"kind": "person", "id": chain.person.to_string()})];
        links.extend(
            chain
                .agents
                .iter()
                .map(|agent| json!({"kind": "agent", "id": agent.to_string()})),
        );
        links.push(json!({"kind": "client", "label": redact.redact(&chain.client)}));
        links.push(json!({"kind": "tool", "name": chain.tool.as_str()}));
        meta.insert(META_CHAIN.to_owned(), Json::Array(links));
    }
    Json::Object(meta)
}

/// The earlier of the step's own timeout and the run's deadline.
fn step_deadline(step: &Step, input: &StepInput<'_>) -> Deadline {
    let own = Deadline::after(Duration::from_millis(u64::from(step.timeout_ms)));
    own.min(input.deadline)
}

/// The arguments of a call: each named value of the step, and the record's
/// stamp in the argument the mapping names for it. A value that is nothing
/// is left out.
fn arguments(entry: &ToolEntry, tool: &str, input: &StepInput<'_>) -> Result<Json, StepFailure> {
    let mut arguments = serde_json::Map::new();
    for (name, value) in input.args.iter() {
        if value.is_null() {
            continue;
        }
        let json = to_json(value).ok_or_else(|| {
            unsent(codes::arguments_invalid(
                tool,
                "a moment or a length of time has no form a tool takes without a rule",
            ))
        })?;
        arguments.insert(name.to_owned(), json);
    }
    if let (Some(argument), Some(stamp)) = (entry.stamp.as_deref(), input.stamp) {
        arguments.insert(argument.to_owned(), Json::String(stamp.to_owned()));
    }
    // The record's key, in the arguments the mapping names for it, where
    // the step gave none of its own.
    if let Some(key) = input.key {
        for (argument, part) in entry.key_args.iter().zip(key.parts()) {
            if !arguments.contains_key(argument)
                && let Some(json) = to_json(part)
            {
                arguments.insert(argument.clone(), json);
            }
        }
    }
    Ok(Json::Object(arguments))
}

/// The members of a structured result that are passed on: the ones the
/// mapping lists. A member is listed when the entry names it, under `key`,
/// `records`, or `untrusted_fields`, or when the pinned output schema
/// declares it as something that cannot hold free text: a number, a truth
/// value, nothing, or a value from a closed list. Any other member is left
/// out, so text the server wrote reaches a caller only through a member a
/// person listed.
///
/// `None` when the result does not hold what the mapping names: the member
/// under `records` is not a list of records, or a member has no exact form.
fn listed_members(
    entry: &ToolEntry,
    schema: Option<&Json>,
    members: &serde_json::Map<String, Json>,
) -> Option<Values> {
    if let Some(list) = entry.records.as_deref() {
        let records = members.get(list)?.as_array()?;
        if !records.iter().all(Json::is_object) {
            return None;
        }
    }
    let properties = schema
        .and_then(|schema| schema.get("properties"))
        .and_then(Json::as_object);
    let mut values = Values::new();
    for (name, member) in members {
        let named = entry.key.contains(name)
            || entry.records.as_deref() == Some(name.as_str())
            || entry.untrusted_fields.contains(name);
        let closed = properties
            .and_then(|properties| properties.get(name))
            .is_some_and(cannot_hold_free_text);
        if named || closed {
            values.insert(name.clone(), from_json(member)?);
        }
    }
    Some(values)
}

/// The members of a result whose text items are JSON (`result: json_text`,
/// decision 0365). An item whose text is empty, or only spaces, holds
/// nothing. With `records` named, every item is a row, and an item that is
/// a JSON list gives each of its elements as a row: the rows are listed
/// under that name, and no item at all is an empty list, so "none" is told
/// apart from an answer. Without `records`, the result is the one item that
/// is an object, or nothing when there is no item.
///
/// `None` when an item is not JSON, or, without `records`, when the items
/// are not one object.
fn json_text(entry: &ToolEntry, texts: &[String]) -> Option<Json> {
    let mut items = Vec::new();
    for text in texts {
        if text.trim().is_empty() {
            continue;
        }
        items.push(serde_json::from_str::<Json>(text).ok()?);
    }
    match entry.records.as_deref() {
        Some(list) => {
            let mut rows = Vec::new();
            for item in items {
                match item {
                    Json::Array(inner) => rows.extend(inner),
                    one => rows.push(one),
                }
            }
            let mut members = serde_json::Map::new();
            members.insert(list.to_owned(), Json::Array(rows));
            Some(Json::Object(members))
        }
        None => match items.len() {
            0 => Some(Json::Object(serde_json::Map::new())),
            1 if items[0].is_object() => items.pop(),
            _ => None,
        },
    }
}

/// The failure for a tool's own error result: the class the surface's
/// mapping sorts its code into, or `rejected` (decision 0537). The code is
/// read from the result's structured content, or, for a tool whose result
/// is JSON as text, from its first text item that is a JSON object.
fn error_failure(
    tool: &str,
    entry: &ToolEntry,
    errors: Option<&ErrorClasses>,
    result: &ToolResult,
) -> a2m_core::Failure {
    let from_text = || {
        (entry.result == RESULT_JSON_TEXT)
            .then(|| {
                result
                    .texts
                    .iter()
                    .find(|text| !text.trim().is_empty())
                    .and_then(|text| serde_json::from_str::<Json>(text).ok())
            })
            .flatten()
    };
    let content = result.structured.clone().or_else(from_text);
    match (errors, content) {
        (Some(errors), Some(content)) => match errors.sort(&content) {
            Some((code, class)) => codes::sorted(tool, code, class),
            None => codes::rejected(tool),
        },
        _ => codes::rejected(tool),
    }
}

impl McpDriver {
    /// What a tool said in an error result: its own text, carried apart
    /// from the product's sentence, redacted, cleaned, and redacted again.
    fn said(&self, result: &ToolResult) -> String {
        let said = self.redact.redact(&result.texts.join("\n"));
        let clean: String = said.chars().filter(|c| !c.is_control()).collect();
        self.redact.redact(&clean)
    }

    /// Reads a screen through its model's read tool and checks that the
    /// element the next step acts through is there once (decision 0539).
    /// The tree is read here and kept nowhere: only its fingerprint, which
    /// the pack computes, and the count of the locator's matches are
    /// recorded. An element its locator does not name exactly once stops
    /// the step as `screen_changed`, before anything acts on the screen; a
    /// screen whose structure changed elsewhere is recorded as changed and
    /// passes.
    async fn check(
        &self,
        state: &mut State,
        step: &Step,
        input: &StepInput<'_>,
    ) -> Result<StepOutcome, StepFailure> {
        let check: CheckPayload = step.payload.decode().map_err(unsent)?;
        let deadline = step_deadline(step, input);
        let missing = || {
            unsent(codes::compiled_target_unreadable(
                "the screen or element a step checks is not in the compiled target",
            ))
        };
        let screen = state
            .screens
            .screens
            .get(&check.at.screen)
            .filter(|screen| screen.surface == check.surface)
            .cloned()
            .ok_or_else(missing)?;
        let locator = screen
            .elements
            .get(&check.at.element)
            .cloned()
            .ok_or_else(missing)?;
        let tool = screen.read.tool.clone();
        let (entry, definition) = self
            .ready(state, &check.surface, &tool, false, deadline)
            .await?;
        if entry.locator.is_some() {
            return Err(unsent(codes::not_granted(format!(
                "The screen read tool `{}` was not called: its mapping says it takes a locator, so it acts.",
                codes::shown(&tool)
            ))));
        }
        let arguments = arguments(&entry, &tool, input)?;
        fits(&definition.input_schema, &arguments)
            .map_err(|why| unsent(codes::arguments_invalid(&tool, why)))?;
        let result = state
            .conn
            .client
            .call_tool(
                &tool,
                arguments,
                Some(attribution(state.run, input.chain, self.redact.as_ref())),
                deadline,
            )
            .await?;
        if result.is_error {
            return Err(StepFailure::answered(error_failure(
                &tool,
                &entry,
                state.mapping.errors.as_ref(),
                &result,
            ))
            .with_said(self.said(&result)));
        }
        let mismatch = || StepFailure::answered(codes::schema_mismatch(&tool));
        let content = if entry.result == RESULT_JSON_TEXT {
            result
                .texts
                .iter()
                .find(|text| !text.trim().is_empty())
                .and_then(|text| serde_json::from_str::<Json>(text).ok())
        } else {
            result.structured.clone()
        }
        .ok_or_else(mismatch)?;
        if let Some(schema) = &definition.output_schema
            && entry.result != RESULT_JSON_TEXT
        {
            fits(schema, &content).map_err(|_| mismatch())?;
        }
        let mut root = &content;
        for member in &screen.read.tree {
            root = root
                .as_object()
                .and_then(|object| object.get(member))
                .ok_or_else(mismatch)?;
        }
        let nodes = screens::read_tree(root).ok_or_else(mismatch)?;
        let found = digest_text(&screens::fingerprint(&nodes));
        let matches = screens::count(&nodes, &locator);
        if !locator.holds(matches) {
            return Err(StepFailure::answered(codes::screen_changed(
                &check.at.screen,
                &check.at.element,
                &codes::shown(&canonical(&locator.to_json())),
                matches,
                &found,
            )));
        }
        // Whether the screen changed where the step does not act: the
        // warning of a run that goes on.
        let elsewhere = match &screen.fingerprint {
            None => "unpinned",
            Some(pinned) if *pinned == found => "unchanged",
            Some(_) => "changed",
        };
        let acting = Acting {
            means: vec![
                Detail::new("step", "check_screen"),
                Detail::new("screen", &check.at.screen),
                Detail::new("element", &check.at.element),
                Detail::new("tool", &tool),
            ],
            measured: vec![
                Detail::new("screen_fingerprint", &found),
                Detail::new("screen_elsewhere", elsewhere),
                Detail::new("matches", matches.to_string()),
            ],
        };
        Ok(StepOutcome::Done(Observed {
            captures: vec![Capture::acting(&acting)],
            ..Observed::default()
        }))
    }

    /// Turns a tool's result into what the step observed.
    fn observe(
        &self,
        step: &Step,
        tool: &str,
        entry: &ToolEntry,
        errors: Option<&ErrorClasses>,
        definition: &ToolDefinition,
        result: &ToolResult,
    ) -> Result<StepOutcome, StepFailure> {
        // A result that cannot be trusted says nothing certain about a
        // write that was sent: its fate is unknown.
        let doubt = |failure| {
            if step.commits {
                StepFailure::unknown(failure)
            } else {
                StepFailure::answered(failure)
            }
        };
        let capture = Capture {
            name: "result".to_owned(),
            media_type: "application/json".to_owned(),
            bytes: self.redact.redact(&canonical(&result.raw)).into_bytes(),
        };
        // How the call was done: which tool, and whether it answered with
        // an error result. The size of the answer is measured, not meant.
        let acting = Capture::acting(&Acting {
            means: vec![
                Detail::new("tool", tool),
                Detail::new("is_error", result.is_error.to_string()),
            ],
            measured: vec![Detail::new("result_bytes", capture.bytes.len().to_string())],
        });
        let observed = |values: Values, assigned_key: Option<RecordKey>| Observed {
            values: self.redact.redact_values(&values),
            assigned_key,
            for_reconcile: Values::new(),
            captures: vec![acting.clone(), capture.clone()],
            coverage: Coverage::Unknown,
        };
        if result.is_error {
            let absent = step.lookup
                && entry.absent_error.as_deref().is_some_and(|prefix| {
                    result
                        .texts
                        .first()
                        .is_some_and(|text| text.starts_with(prefix))
                });
            return if absent {
                Ok(StepOutcome::Absent(observed(Values::new(), None)))
            } else {
                Err(
                    StepFailure::answered(error_failure(tool, entry, errors, result))
                        .with_said(self.said(result)),
                )
            };
        }
        let mut values = if entry.result == RESULT_TEXT {
            // The tool's own words, under one name. They are untrusted text
            // and the operation's field type says so. Nothing else of the
            // result is passed on.
            Values::new().with("text", result.texts.join("\n"))
        } else if entry.result == RESULT_JSON_TEXT {
            // The tool's text items are JSON, as the mapping declares: read
            // as members, and passed on as a structured result's are. Text
            // that is not JSON is a result the mapping did not foresee.
            let read = json_text(entry, &result.texts)
                .ok_or_else(|| doubt(codes::schema_mismatch(tool)))?;
            let none = serde_json::Map::new();
            let members = read.as_object().unwrap_or(&none);
            listed_members(entry, definition.output_schema.as_ref(), members)
                .ok_or_else(|| doubt(codes::schema_mismatch(tool)))?
        } else {
            let structured = match (&definition.output_schema, &result.structured) {
                (Some(schema), Some(structured)) if fits(schema, structured).is_ok() => {
                    Some(structured)
                }
                (Some(_), _) => return Err(doubt(codes::schema_mismatch(tool))),
                // No schema is pinned, so the mapping alone says what the
                // result holds.
                (None, structured) => structured.as_ref(),
            };
            let none = serde_json::Map::new();
            let members = match structured {
                None => &none,
                Some(Json::Object(members)) => members,
                Some(_) => return Err(doubt(codes::schema_mismatch(tool))),
            };
            listed_members(entry, definition.output_schema.as_ref(), members)
                .ok_or_else(|| doubt(codes::schema_mismatch(tool)))?
        };
        // A lookup through a tool that lists records takes the one record
        // in the list.
        if step.lookup
            && let Some(list) = entry.records.as_deref()
        {
            let Some(Value::List(records)) = values.get(list) else {
                return Err(doubt(codes::schema_mismatch(tool)));
            };
            match records.as_slice() {
                [] => return Ok(StepOutcome::Absent(observed(Values::new(), None))),
                [Value::Record(record)] => values = record.clone(),
                [_] => return Err(doubt(codes::schema_mismatch(tool))),
                more => return Err(StepFailure::answered(codes::ambiguous(tool, more.len()))),
            }
        }
        // The key the mapping says the result holds must be there, each
        // part text or a whole number.
        let assigned_key = if entry.key.is_empty() {
            None
        } else {
            let key = entry
                .key
                .iter()
                .map(|part| {
                    values
                        .get(part)
                        .filter(|value| matches!(value, Value::Text(_) | Value::Int(_)))
                        .cloned()
                })
                .collect::<Option<Vec<Value>>>()
                .and_then(|parts| RecordKey::new(parts).ok())
                .ok_or_else(|| doubt(codes::schema_mismatch(tool)))?;
            Some(key)
        };
        Ok(StepOutcome::Done(observed(values, assigned_key)))
    }

    /// The mapped tool `tool` of the step's surface, checked as every call
    /// is before it is sent: named by the mapping for calls, a write only
    /// from a step that commits, never one that runs free text, and pinned
    /// to the definition the server lists now, read again where the step
    /// needs a fresher list. Nothing is sent to the tool here.
    async fn ready(
        &self,
        state: &mut State,
        surface: &str,
        tool: &str,
        commits: bool,
        deadline: Deadline,
    ) -> Result<(ToolEntry, ToolDefinition), StepFailure> {
        let refused = |why: &str| {
            unsent(codes::not_granted(format!(
                "The call to the upstream tool `{}` was refused before it was sent: {why}.",
                codes::shown(tool)
            )))
        };
        // Only what the mapping names is reachable.
        if surface != state.surface {
            return Err(refused("the step belongs to another surface"));
        }
        let Some(entry) = state.mapping.tools.get(tool).cloned() else {
            return Err(refused("the surface's mapping does not name the tool"));
        };
        if state.mapping.purpose == "discovery" {
            return Err(refused(
                "the surface's mapping is for discovery, and its tools are never called",
            ));
        }
        if entry.writes() && !commits {
            return Err(refused(
                "the tool is mapped as a write and the step is not one that commits",
            ));
        }
        // A tool the mapping says runs free text is never called, whatever
        // its input looks like.
        if entry.free_text == Some(true) {
            return Err(refused(
                "its mapping entry says, under `free_text`, that the server runs the text it is given",
            ));
        }
        // How fresh the list must be. A write is compared with a list read
        // for it, on every connection. A read is compared with the list
        // held: read again on the server's notice where the connection
        // gives notice, and when it is older than the setting allows where
        // it gives none. A notice heard on a connection that gives none
        // whenever it is sent, such as one on the event stream of an HTTP
        // answer, reads the list again too (pull request 58).
        let notice = state.conn.client.take_list_changed();
        let again = commits
            || notice
            || (!state.conn.client.gives_notice()
                && state.listing.read_at.elapsed() >= self.limits.list_max_age);
        if again {
            // Listing is a read. Whatever became of it, the call itself
            // has not been sent.
            let listed = state
                .conn
                .client
                .list_tools(deadline)
                .await
                .map_err(|failure| unsent(failure.failure))?;
            state.listing = Listing::of(listed);
        }
        match state.pin(tool) {
            Some(Pin::Matches) => {}
            Some(Pin::Changed) => {
                return Err(unsent(codes::tool_changed(
                    tool,
                    "has another definition than the one its mapping pins",
                )));
            }
            Some(Pin::Gone) => {
                return Err(unsent(codes::tool_changed(
                    tool,
                    "is no longer on the server's list",
                )));
            }
            Some(Pin::Unpinned) | None => {
                return Err(refused("its mapping entry pins no digest"));
            }
        }
        let Some(definition) = state.listing.tools.get(tool).cloned() else {
            return Err(unsent(codes::tool_changed(
                tool,
                "is no longer on the server's list",
            )));
        };
        if definition.takes_free_text() && entry.free_text != Some(false) {
            return Err(refused(
                "its whole input is one string, and its mapping entry does not say, with `free_text: false`, that a person found the server does not run it",
            ));
        }
        Ok((entry, definition))
    }

    async fn call(
        &self,
        state: &mut State,
        step: &Step,
        input: &StepInput<'_>,
    ) -> Result<StepOutcome, StepFailure> {
        let call: CallPayload = step.payload.decode().map_err(unsent)?;
        let deadline = step_deadline(step, input);
        let refused = |why: &str| {
            unsent(codes::not_granted(format!(
                "The call to the upstream tool `{}` was refused before it was sent: {why}.",
                codes::shown(&call.tool)
            )))
        };
        let (entry, definition) = self
            .ready(state, &call.surface, &call.tool, step.commits, deadline)
            .await?;
        let mut arguments = arguments(&entry, &call.tool, input)?;
        // The element's locator, from the screen model and nowhere else,
        // in the one argument the mapping names for it (decision 0539).
        match (entry.locator.as_deref(), &call.screen) {
            (None, None) => {}
            (Some(argument), Some(at)) => {
                let locator = state
                    .screens
                    .screens
                    .get(&at.screen)
                    .and_then(|screen| screen.elements.get(&at.element))
                    .ok_or_else(|| {
                        refused("the screen element it acts through is not in the compiled target")
                    })?;
                let Json::Object(members) = &mut arguments else {
                    return Err(refused("its arguments are not an object"));
                };
                if members.contains_key(argument) {
                    return Err(refused(
                        "the step states the argument that takes the element's locator",
                    ));
                }
                members.insert(argument.to_owned(), locator.to_json());
            }
            (Some(_), None) => {
                return Err(refused(
                    "the tool takes a locator, and the step acts through no screen's element",
                ));
            }
            (None, Some(_)) => {
                return Err(refused(
                    "the step acts through a screen's element, and the tool's mapping names no argument for its locator",
                ));
            }
        }
        fits(&definition.input_schema, &arguments)
            .map_err(|why| unsent(codes::arguments_invalid(&call.tool, why)))?;
        let result = state
            .conn
            .client
            .call_tool(
                &call.tool,
                arguments,
                Some(attribution(state.run, input.chain, self.redact.as_ref())),
                deadline,
            )
            .await?;
        self.observe(
            step,
            &call.tool,
            &entry,
            state.mapping.errors.as_ref(),
            &definition,
            &result,
        )
    }
}

impl Driver for McpDriver {
    fn prepare<'a>(
        &'a self,
        cx: &'a PrepareContext<'a>,
        lease: Option<&'a SessionLease>,
    ) -> BoxFuture<'a, Result<Prepared, StepFailure>> {
        Box::pin(async move {
            let surface = &cx.surface.surface;
            if surface.kind != names::SURFACE_KIND {
                return Err(unsent(codes::compiled_target_unreadable(
                    "the surface is not of the kind `mcp`",
                )));
            }
            let fields = SurfaceFields::of(surface).map_err(unsent)?;
            // Checked for every run, before any connection is taken: what
            // the surface names now, and whether this run may reach it.
            let far_end = match FarEnd::of(cx, &fields)? {
                // Read and proven at every pass, whether or not a connection
                // to the address is open: a port that moved opens another,
                // and another program at the address is refused before any
                // MCP request (decision 0534).
                FarEnd::Service { file, key } => FarEnd::Http {
                    address: crate::service::resolve(&file, &key, cx.deadline).await?,
                },
                far_end => far_end,
            };
            // A credential never crosses an unencrypted link to another
            // machine unless the surface accepts it (decision 0188). Checked
            // here for every pass, whether or not a connection is open, and
            // again by the link as each request is sent.
            if let FarEnd::Http { address } = &far_end
                && lease.is_some()
                && crate::mapping::plain_to_another_machine(address)
                && !fields.accepts_unencrypted()
            {
                return Err(unsent(codes::link_not_encrypted()));
            }
            let mapping = Section::of(cx.compiled_target)
                .map_err(unsent)?
                .surfaces
                .remove(surface.name.as_str())
                .unwrap_or_default();
            let screens = ScreenSection::of(cx.compiled_target).map_err(unsent)?;
            let key = ConnKey {
                target: cx.surface.target.as_str().to_owned(),
                environment: cx.surface.environment.as_str().to_owned(),
                surface: surface.name.as_str().to_owned(),
                session: lease.map(|lease| (lease.session().to_string(), lease.epoch())),
                far_end,
                revision: Revision::of(fields.revision.as_deref()).as_str(),
            };
            let conn = self.connection(&key, cx, lease, &fields).await?;
            // The list is read at every prepare, so a change the server
            // gave no notice of is found before the next call.
            let listing = Listing::of(conn.client.list_tools(cx.deadline).await?);
            conn.client.take_list_changed();
            Ok(Prepared::new(State {
                run: cx.run,
                key,
                conn,
                surface: surface.name.as_str().to_owned(),
                mapping,
                screens,
                listing,
            }))
        })
    }

    fn act<'a>(
        &'a self,
        prepared: &'a mut Prepared,
        step: &'a Step,
        input: &'a StepInput<'a>,
    ) -> BoxFuture<'a, Result<StepOutcome, StepFailure>> {
        Box::pin(async move {
            let Some(state) = prepared.state::<State>() else {
                return Err(unsent(codes::compiled_target_unreadable(
                    "the step was given what another driver prepared",
                )));
            };
            if step.kind == names::LIST_TOOLS {
                state.listing = Listing::of(
                    state
                        .conn
                        .client
                        .list_tools(step_deadline(step, input))
                        .await?,
                );
                state.conn.client.take_list_changed();
                let acting = Acting {
                    means: vec![Detail::new("step", "list_tools")],
                    measured: vec![Detail::new("tools", state.listing.tools.len().to_string())],
                };
                return Ok(StepOutcome::Done(Observed {
                    values: state.listing_values(),
                    captures: vec![Capture::acting(&acting)],
                    ..Observed::default()
                }));
            }
            if step.kind == names::CHECK_SCREEN {
                return self.check(state, step, input).await;
            }
            self.call(state, step, input).await
        })
    }

    fn health(&self, surface: &SurfaceRef) -> DriverHealth {
        if !a2m_auth::tls::enabled() && surface.surface.address.starts_with("https://") {
            DriverHealth::Unavailable(codes::TLS_NOT_ENABLED)
        } else {
            DriverHealth::Ready
        }
    }

    fn release<'a>(&'a self, prepared: Prepared, poisoned: bool) -> BoxFuture<'a, Cleanup> {
        Box::pin(async move {
            let Ok(state) = prepared.into_state::<State>() else {
                return Cleanup::complete();
            };
            if !poisoned && !state.conn.client.lost() {
                // The connection stays open for the identity's next run.
                return Cleanup::complete();
            }
            let mut open = self.conns.open.lock().await;
            if open
                .get(&state.key)
                .is_some_and(|held| Arc::ptr_eq(held, &state.conn))
            {
                open.remove(&state.key);
            }
            drop(open);
            state.conn.client.close().await
        })
    }
}
