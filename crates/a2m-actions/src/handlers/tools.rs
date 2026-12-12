//! Using tools: finding them, calling one, and following its run.

use std::time::Duration;

use a2m_core::{
    EffectClass, Environment, Failure, FieldHasher, Identity, OperationName, RunId, RunState,
    ToolRuns, Values,
};
use a2m_engine::encode_values;
use a2m_ledger::{
    BlobKind, CallerKey, Durability, NewBlob, NewRun, RetentionClass, RunQuery, RunRow, ToolKind,
};
use a2m_policy::{Context, ModuleName, PrincipalKind, Question, Resource, ToolRef};
use a2m_provider::{Access, EntryKind, RootName, Roots};
use a2m_sched::{
    Admitted, CancelOutcome, Enqueue, HealthState as SchedHealth, JobKind, JobRequirements,
    Priority, ResourceKey, Scheduler, SessionLimits, Submission,
};
use a2m_vault::OwnerRef;
use serde_json::{Value as Json, json};

use super::handler;
use crate::codes;
use crate::dispatch::{Call, ExitClass, Next, Output};
use crate::health::HealthState;
use crate::kernel::Kernel;
use crate::person::{ApprovalAsk, SignInAsk};
use crate::runner::{CallerFacts, KeptSource, SourceKind, keep_run_call, keep_run_source};
use crate::signals::KeptLink;
use crate::tools::FoundTool;

/// How many tools `tool.search` lists when the call names no limit.
const SHORT_PAGE: i64 = 50;
/// The same, when each tool is listed in full.
const FULL_PAGE: i64 = 20;

/// How long a call waits for its run to rest or end, when it does not say.
const DEFAULT_WAIT_SECONDS: i64 = 60;

handler!(
    /// `tool.search`: the published tools, by words or module.
    tool_search,
    |kernel, call| {
        let query = call.text("query").unwrap_or("").to_lowercase();
        let full = call.flag("full").unwrap_or(false);
        let (compiled_targets, unreadable) = kernel.current_compiled_targets().await?;
        let mut tools = Vec::new();
        for (target, compiled_target_hash, compiled_target) in &compiled_targets {
            if call
                .text("target")
                .is_some_and(|wanted| wanted != target.as_str())
            {
                continue;
            }
            // A tool a drift stopped stays in the list, marked (decision
            // 0396).
            let unavailable = kernel.unavailable_tools(target, compiled_target).await?;
            for tool in &compiled_target.tools {
                if call
                    .text("module")
                    .is_some_and(|wanted| tool.module.as_deref() != Some(wanted))
                {
                    continue;
                }
                let hay =
                    format!("{} {} {}", tool.name, tool.title, tool.description).to_lowercase();
                if !query.split_whitespace().all(|word| hay.contains(word)) {
                    continue;
                }
                let (effect, kind) = match tool.runs {
                    ToolRuns::Operation(index) => (
                        compiled_target
                            .operation(index)
                            .map(|operation| operation.effect),
                        "operation",
                    ),
                    ToolRuns::Pipeline(index) => (
                        compiled_target
                            .pipeline(index)
                            .map(|pipeline| pipeline.effect),
                        "pipeline",
                    ),
                };
                if call.text("kind").is_some_and(|wanted| wanted != kind) {
                    continue;
                }
                let mut listed = json!({
                    "name": tool.name.as_str(),
                    "target": target.as_str(),
                    "version": compiled_target.header.version.to_string(),
                    "kind": kind,
                    "effect": effect.map_or_else(|| "unknown".to_owned(), |effect| effect.to_string()),
                    "description": tool.description,
                });
                mark(&mut listed, unavailable.get(&tool.name));
                // In full, each tool is what `tool.describe` gives for it,
                // so that a tool list costs one decided step and not one
                // for each tool.
                if full && let Json::Object(map) = &mut listed {
                    let found = FoundTool {
                        target: target.clone(),
                        compiled_target_hash: *compiled_target_hash,
                        compiled_target: std::sync::Arc::clone(compiled_target),
                        tool: tool.clone(),
                    };
                    if let Json::Object(described) = described(&found) {
                        map.extend(described);
                    }
                }
                tools.push(listed);
            }
        }
        let total = tools.len();
        let offset = usize::try_from(call.int("offset").unwrap_or(0)).unwrap_or(0);
        // A tool in full is some thousands of bytes, so a page of them is
        // shorter by default, to stay under the result size cap.
        let page_size = if full { FULL_PAGE } else { SHORT_PAGE };
        let limit = usize::try_from(call.int("limit").unwrap_or(page_size)).unwrap_or(50);
        let page: Vec<Json> = tools.into_iter().skip(offset).take(limit).collect();
        // A target whose pack a setting switched off is left out on
        // purpose, and the list of what is on is still complete.
        let switched_off =
            |failure: &a2m_core::Failure| *failure.code() == crate::codes::PACK_DISABLED;
        let complete = unreadable.iter().all(|(_, failure)| switched_off(failure))
            && offset + page.len() >= total;
        let mut output = Output::ok(json!({"tools": page, "total": total, "complete": complete}));
        for (target, failure) in unreadable {
            output = output.warn(if switched_off(&failure) {
                format!("{} {}", failure.message(), failure.next_step())
            } else {
                format!(
                    "The compiled target of the target `{target}` cannot be read, so its tools are not listed. Publish it again from its sources."
                )
            });
        }
        Ok(output.then(Next::new(
            "tool.describe",
            json!({"tool": "<name>"}),
            "to read one tool's schema",
        )))
    }
);

handler!(
    /// `tool.describe`: one published tool in full.
    tool_describe,
    |kernel, call| {
        let name = OperationName::new(call.required("tool")?)?;
        let found = kernel.find_tool(&name).await?;
        let unavailable = kernel
            .unavailable_tools(&found.target, &found.compiled_target)
            .await?;
        let mut out = described(&found);
        mark(&mut out, unavailable.get(&found.tool.name));
        // The call is shown with every required input, each a placeholder
        // an agent puts its own value in (package 5.6c).
        let input = example_input(&out["input_schema"]);
        let when = if holds_placeholder(&input) {
            "to call it, with a value of yours in place of each `<...>`"
        } else {
            "to call it"
        };
        Ok(Output::ok(out).then(Next::new(
            "tool.call",
            json!({"tool": found.tool.name.as_str(), "input": input}),
            when,
        )))
    }
);

/// An input that holds every input a tool's input schema requires, each as
/// the placeholder `<name>`, in place of a value only the caller knows. A
/// schema that requires nothing gives an empty input.
pub(crate) fn example_input(schema: &Json) -> Json {
    let required = schema["required"].as_array().into_iter().flatten();
    Json::Object(
        required
            .filter_map(Json::as_str)
            .map(|name| (name.to_owned(), json!(format!("<{name}>"))))
            .collect(),
    )
}

/// Whether an input [`example_input`] made holds a placeholder.
pub(crate) fn holds_placeholder(input: &Json) -> bool {
    input.as_object().is_some_and(|map| {
        map.iter()
            .any(|(name, value)| value.as_str() == Some(format!("<{name}>").as_str()))
    })
}

/// The most bytes of rows a call may carry inline. A larger input is a
/// file.
const INLINE_ROWS_BYTES: usize = 256 * 1024;

/// The reader inline rows are read by: they are handed on as a JSON
/// document.
const ROWS_READER: &str = "json";

/// The source a call hands to a tool: its bytes, read and not yet stored.
struct GivenSource {
    kind: SourceKind,
    name: String,
    bytes: Vec<u8>,
}

/// Takes the source of a call. A file is named by its path inside the
/// project folder and read here, through a checked path, once; the engine
/// is handed bytes and never a path (spec section 210). Rows given inline
/// are the bytes of a JSON document.
///
/// # Errors
///
/// `input`/`schema_invalid` when the tool reads a source and the call gives
/// none, gives both forms, or gives one to a tool that reads none, and for
/// rows given to a source that another reader reads;
/// `input`/`path_not_allowed` and `input`/`file_unavailable` for the file.
async fn given_source(
    kernel: &Kernel,
    call: &Call,
    found: &FoundTool,
) -> Result<Option<GivenSource>, Failure> {
    let reads = match found.tool.runs {
        ToolRuns::Pipeline(index) => found
            .compiled_target
            .pipeline(index)
            .and_then(|pipeline| pipeline.source.as_ref()),
        ToolRuns::Operation(_) => None,
    };
    let tool = &found.tool.name;
    let invalid = |message: String, fix: &str| codes::input(codes::SCHEMA_INVALID, message, fix);
    match (
        reads,
        call.text("source_file"),
        call.input.get("source_rows"),
    ) {
        (None, None, None) => Ok(None),
        (None, _, _) => Err(invalid(
            format!("`{tool}` reads no source, and the call gives one."),
            "Leave `source_file` and `source_rows` out.",
        )),
        (Some(_), None, None) => Err(invalid(
            format!("`{tool}` reads a source, and the call gives none."),
            "Give `source_file`, the file's path inside the project folder, or `source_rows` for a small input.",
        )),
        (Some(_), Some(_), Some(_)) => Err(invalid(
            format!("The call gives `{tool}` both a source file and rows."),
            "Give `source_file` or `source_rows`, not both.",
        )),
        (Some(_), Some(path), None) => {
            let folder = call.project_folder()?.to_path_buf();
            let most = most_handed_bytes(kernel);
            let wanted = path.to_owned();
            // Looking at the disk and reading a file wait: off the async
            // threads.
            let bytes = tokio::task::spawn_blocking(move || {
                source_file(&folder, &wanted, "The source file of this call")?.read(most)
            })
            .await
            .map_err(|_| {
                codes::input(
                    a2m_provider::codes::FILE_UNAVAILABLE,
                    "The source file could not be read.",
                    "Try again.",
                )
            })??;
            Ok(Some(GivenSource {
                kind: SourceKind::File,
                name: codes::shown(path),
                bytes,
            }))
        }
        (Some(source), None, Some(rows)) => {
            if source.reader != ROWS_READER {
                return Err(invalid(
                    format!(
                        "The source of `{tool}` is read by the `{}` reader, which takes a file; rows given inline are read as a JSON document.",
                        source.reader
                    ),
                    "Give `source_file`, the file's path inside the project folder.",
                ));
            }
            let bytes = serde_json::to_vec(rows).map_err(|_| {
                invalid(
                    "The rows could not be written as a JSON document.".to_owned(),
                    "Give `source_rows` as a list of records.",
                )
            })?;
            if bytes.len() > INLINE_ROWS_BYTES {
                return Err(invalid(
                    format!(
                        "The rows are {} bytes, and at most {INLINE_ROWS_BYTES} may be given inline.",
                        bytes.len()
                    ),
                    "Write the rows to a file in the project and give `source_file`.",
                ));
            }
            Ok(Some(GivenSource {
                kind: SourceKind::Rows,
                name: String::new(),
                bytes,
            }))
        }
    }
}

/// The most bytes a file a caller names may have: the smaller of what a
/// caller may hand in (`files.max_upload_bytes`) and what a source may be
/// at all.
fn most_handed_bytes(kernel: &Kernel) -> u64 {
    let most = a2m_engine::EngineSettings::default().source_limits.bytes;
    kernel
        .settings()
        .int("files.max_upload_bytes")
        .and_then(|bytes| u64::try_from(bytes).ok())
        .map_or(most, |allowed| allowed.min(most))
}

/// A file of the project's `inputs` folder that a call names, by its path
/// from the project folder as the call wrote it, checked for reading: a
/// source file of `tool.call`, or a file handed to a discovery. `what`
/// begins each refusal's sentence. Blocking: it looks at the disk.
///
/// A file is taken from the project's `inputs` folder and from nowhere
/// else in the project: not its target files, not its project file, not a
/// hidden file. The checked path follows a link only while it stays
/// inside the project, and what stands at the name must be a regular file:
/// a link, a folder, a device, or a pipe is not taken.
///
/// # Errors
///
/// `input`/`path_not_allowed` for a path outside `inputs/`, with a hidden
/// part, absolute, with `..`, through a link out of the project, or at
/// which no regular file stands; `input`/`file_unavailable` when nothing
/// stands there.
fn source_file(
    folder: &std::path::Path,
    path: &str,
    what: &str,
) -> Result<a2m_provider::CheckedPath, Failure> {
    crate::project::source_path(path).map_err(|why| {
        codes::input(
            codes::PATH_NOT_ALLOWED,
            format!("{what} is not read: {why}."),
            format!(
                "Put the file in the project's `{}` folder and give its path from the project folder, such as `{}/items.csv`.",
                crate::project::INPUTS_FOLDER,
                crate::project::INPUTS_FOLDER
            ),
        )
    })?;
    let root = RootName::new("project")?;
    let mut roots = Roots::none();
    roots.add(root.clone(), folder, Access::Read)?;
    let file = roots.folder(&root, Access::Read)?.join(path)?;
    match file.entry_kind()? {
        EntryKind::File => Ok(file),
        EntryKind::Absent => Err(codes::input(
            a2m_provider::codes::FILE_UNAVAILABLE,
            format!("{what} is not there."),
            "Check the path, from the project folder.",
        )),
        _ => Err(codes::input(
            codes::PATH_NOT_ALLOWED,
            format!("{what} is not read: what stands at its name is not a file."),
            "Give the path of a file; a link, a folder, or a device is not read.",
        )),
    }
}

/// The files a call names for a discovery (`files` of `discover.run` and
/// `scout.run`; decision 0263): each name to its path, as the call wrote
/// it. Each path is checked here, when asked, by the code that checks a
/// source file of `tool.call`, and must be at most the bytes a caller may
/// hand in; nothing is read. Empty when the call names none. The engine
/// checks each path again, under a root of the `inputs` folder alone,
/// before any discoverer runs.
///
/// # Errors
///
/// `input`/`schema_invalid` for a path that is not text;
/// `input`/`path_not_allowed` and `input`/`file_unavailable` as
/// [`source_file`], and the latter for a file larger than allowed.
pub(crate) async fn discovery_files(
    kernel: &Kernel,
    call: &Call,
    named: Option<&Json>,
) -> Result<std::collections::BTreeMap<String, String>, Failure> {
    let mut files = std::collections::BTreeMap::new();
    let Some(named) = named.and_then(Json::as_object) else {
        return Ok(files);
    };
    if named.is_empty() {
        return Ok(files);
    }
    for (name, path) in named {
        let Some(path) = path.as_str() else {
            return Err(codes::input(
                codes::SCHEMA_INVALID,
                format!(
                    "The file named `{}` is not given as a path.",
                    codes::shown(name)
                ),
                "Give each file as its path from the project folder, such as `inputs/example-openapi.json`.",
            ));
        };
        files.insert(name.clone(), path.to_owned());
    }
    let folder = call.project_folder()?.to_path_buf();
    let most = most_handed_bytes(kernel);
    let checking = files.clone();
    tokio::task::spawn_blocking(move || {
        for (name, path) in &checking {
            let what = format!(
                "The file `{}` named `{}`",
                codes::shown(path),
                codes::shown(name)
            );
            let file = source_file(&folder, path, &what)?;
            if file.size()? > most {
                return Err(codes::input(
                    a2m_provider::codes::FILE_UNAVAILABLE,
                    format!("{what} is larger than the {most} bytes a file handed in may be."),
                    "Hand a smaller file, or ask a person to raise `files.max_upload_bytes`.",
                ));
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| {
        codes::input(
            a2m_provider::codes::FILE_UNAVAILABLE,
            "The files named for the discovery could not be looked at.",
            "Try again.",
        )
    })??;
    Ok(files)
}

/// What the discovery of a surface of a compiled target is about, as the
/// registry asks which discoverers suit it: the surface's kind and access kind,
/// and its address in the compiled target's default environment. `None` when
/// no enabled provider serves its kind.
pub(crate) fn surface_described(
    kernel: &Kernel,
    compiled_target: &a2m_core::CompiledTarget,
    position: usize,
) -> Option<a2m_provider::SurfaceDescription> {
    let surface = compiled_target.surfaces.get(position)?;
    let entry = kernel.providers().surface_kind(&surface.kind)?;
    let address = compiled_target
        .default_environment()
        .and_then(|environment| {
            environment
                .addresses
                .iter()
                .find(|over| over.surface.get() == position)
        })
        .map_or_else(|| surface.address.clone(), |over| over.address.clone());
    Some(a2m_provider::SurfaceDescription {
        kind: surface.kind.clone(),
        access_kind: entry.access_kind,
        address,
        facts: Values::new(),
    })
}

/// The files each observed surface's discovery is handed: of the files a
/// call names, those under a name a discoverer suiting the surface reads
/// (`Registry::files_taken`), so that no discovery is handed a file none
/// of its discoverers reads. One map per surface, in the order given.
///
/// # Errors
///
/// `input`/`discovery_file_not_taken` when a name is read by no
/// discoverer of any of the surfaces; the fix lists the names that are.
pub(crate) fn files_by_surface(
    kernel: &Kernel,
    compiled_target: &a2m_core::CompiledTarget,
    surfaces: &[a2m_core::SurfaceName],
    files: &std::collections::BTreeMap<String, String>,
    resumed: bool,
) -> Result<Vec<std::collections::BTreeMap<String, String>>, Failure> {
    let registry = kernel.providers();
    let taken: Vec<std::collections::BTreeSet<String>> = surfaces
        .iter()
        .map(|name| {
            compiled_target
                .surfaces
                .iter()
                .position(|surface| &surface.name == name)
                .and_then(|position| surface_described(kernel, compiled_target, position))
                .map(|described| registry.files_taken(&described))
                .unwrap_or_default()
        })
        .collect();
    let every: std::collections::BTreeSet<&str> =
        taken.iter().flatten().map(String::as_str).collect();
    if let Some(name) = files.keys().find(|name| !every.contains(name.as_str())) {
        let names: Vec<&str> = every.iter().copied().collect();
        let listed = if names.is_empty() {
            "No discoverer of the surfaces observed reads a file".to_owned()
        } else {
            format!("The names read are: {}", names.join(", "))
        };
        return Err(codes::input(
            codes::DISCOVERY_FILE_NOT_TAKEN,
            format!(
                "No discoverer suiting the surfaces observed reads a file named `{}`.",
                codes::shown(name)
            ),
            if resumed {
                format!(
                    "{listed}. The unfinished scout was started with this file; start a new one with `fresh` and the files it should be handed."
                )
            } else {
                format!("{listed}. Name each file under one of them, or leave it out.")
            },
        ));
    }
    Ok(taken
        .iter()
        .map(|taken| {
            files
                .iter()
                .filter(|(name, _)| taken.contains(name.as_str()))
                .map(|(name, path)| (name.clone(), path.clone()))
                .collect()
        })
        .collect())
}

/// One published tool in full, as `tool.describe` returns it and as
/// `tool.search` lists it when asked for everything.
/// Marks a listed or described tool `available`, and, when a drift stopped
/// it, why it is not (decision 0396).
fn mark(tool: &mut Json, unavailable: Option<&crate::drift::Unavailable>) {
    if let Json::Object(map) = tool {
        map.insert("available".to_owned(), json!(unavailable.is_none()));
        if let Some(why) = unavailable {
            map.insert("unavailable".to_owned(), why.json());
        }
    }
}

fn described(found: &FoundTool) -> Json {
    let (effect, hazard) = found.effect();
    // A schema is a map. A compiled target that carries none for a tool says
    // only that the value is an object.
    let schema =
        |text: &a2m_core::CanonicalJson| match serde_json::from_slice::<Json>(text.as_bytes()) {
            Ok(Json::Object(map)) => Json::Object(map),
            _ => json!({"type": "object"}),
        };
    json!({
        "name": found.tool.name.as_str(),
        "target": found.target.as_str(),
        "version": found.compiled_target.header.version.to_string(),
        "compiled_target_hash": found.compiled_target_hash.to_string(),
        // What the tool is, exactly, so that a client can pin it and see
        // that it changed (decision 0439, point 1).
        "digest": a2m_files::tool_digest(&found.tool).map(|digest| digest.to_string()),
        "kind": found.kind(),
        "effect": effect.to_string(),
        "hazard": hazard.to_string(),
        "title": found.tool.title,
        "description": found.tool.description,
        "description_by": found.tool.description_by.as_str(),
        "input_schema": schema(&found.tool.input_schema),
        "output_schema": schema(&found.tool.output_schema),
        "annotations": {
            "read_only": found.tool.annotations.read_only,
            "destructive": found.tool.annotations.destructive,
            "idempotent": found.tool.annotations.idempotent,
            "open_world": found.tool.annotations.open_world,
        },
    })
}

pub(crate) fn sched_health(kernel: &Kernel) -> SchedHealth {
    let health = kernel.health();
    let cause = || {
        health
            .reasons
            .first()
            .map_or(codes::ENGINE_DEGRADED, |reason| {
                reason.failure.code().clone()
            })
    };
    match health.state {
        HealthState::Ok => SchedHealth::Ready,
        HealthState::Degraded => SchedHealth::Degraded { cause: cause() },
        HealthState::Stopped => SchedHealth::Stopped { cause: cause() },
    }
}

/// What a caller is told when the scheduler will not take work because a
/// kill switch covers it.
///
/// A kill switch is the policy engine's (spec section 212): it is checked
/// first on every decision about work on a system, and its refusal is
/// `policy`, `kill_switch_on`. The scheduler's hold is the same switch seen
/// from the queue, so its `busy`, `scheduler_paused` is not passed on. The question
/// is put to the policy engine, which records its refusal, and that refusal
/// is the answer: a caller sees one code for a kill switch, wherever it
/// was met.
async fn held(kernel: &Kernel, call: &Call, work: &HeldWork<'_>, refused: Failure) -> Failure {
    if refused.code() != &a2m_sched::codes::SCHEDULER_PAUSED {
        return refused;
    }
    let switched = || {
        codes::policy(
            a2m_policy::KILL_SWITCH_ON,
            "A kill switch covers this work, so it was not started.",
            "Ask an administrator to release it with `killswitch.set`, then call again.",
        )
    };
    let (Some(policy), Ok(module)) = (
        kernel.policy().cloned(),
        ModuleName::new(work.module.unwrap_or("main")),
    ) else {
        return switched();
    };
    let caller = &call.caller;
    let mut context = Context::plain(caller.principal.workspace, work.environment.clone());
    context.effect = work.effect;
    context.toolset = kernel.toolset_for_decision(caller.toolset.as_ref()).await;
    context.caller_is_agent = caller.is_agent;
    context.acting_for = caller.principal.acting_for.clone();
    let decision = policy
        .decide_alone(a2m_policy::Request {
            principal: caller.principal.principal.clone(),
            question: Question::UseTool,
            resource: Resource::Tool(ToolRef {
                target: work.target.clone(),
                module,
                tool: work.tool.clone(),
            }),
            context,
            run: work.run,
            diff_hash: None,
        })
        .await;
    match decision.refusal {
        Some(refusal) if refusal.code() == &a2m_policy::KILL_SWITCH_ON => refusal,
        _ => switched(),
    }
}

/// The work a kill switch was met on.
struct HeldWork<'a> {
    target: &'a a2m_core::TargetName,
    module: Option<&'a str>,
    tool: &'a OperationName,
    environment: &'a Environment,
    effect: EffectClass,
    run: Option<RunId>,
}

fn requirements(run: &RunRow, kind: JobKind, exclusive: Vec<ResourceKey>) -> JobRequirements {
    JobRequirements {
        kind,
        target: run.target.clone(),
        environment: run.environment.clone(),
        modes: Vec::new(),
        os: None,
        acts_as: Some(run.principal),
        session: None,
        session_limits: SessionLimits {
            reads: 4,
            writes: 1,
        },
        exclusive,
        max_step: Duration::from_secs(30),
        writes: run.effect != EffectClass::Read,
        verify_after_loss: false,
    }
}

/// A tool no published version has, when a publish of its target waits
/// for its person: the answer says so, and where, so that the wait is not
/// taken for a missing tool (decision 0485, point 2). Any other failure is
/// given back as it is.
fn waits_for_its_person(
    kernel: &Kernel,
    call: &Call,
    name: &OperationName,
    failure: Failure,
) -> Failure {
    if failure.code().as_str() != codes::NOT_FOUND.as_str() {
        return failure;
    }
    let Some(person) = call.caller.principal.person() else {
        return failure;
    };
    let waiting = kernel
        .publishes_waiting(person)
        .into_iter()
        .find_map(|target| {
            let named = a2m_core::TargetName::new(&target).ok()?;
            if !name.belongs_to(&named) {
                return None;
            }
            kernel
                .waiting_publish(person, &target)
                .map(|waiting| (target, waiting))
        });
    let Some((target, waiting)) = waiting else {
        return failure;
    };
    let page = waiting.link.map_or_else(
        || "on its page".to_owned(),
        |link| format!("on the page at {link}"),
    );
    Failure::new(
        failure.class(),
        failure.code().clone(),
        format!(
            "No published tool is named `{name}` yet: a publish of `{target}` waits for its person, {page}."
        ),
        "Once the person has carried out the publish on that page, call the tool again; until then there is nothing to do.",
    )
}

handler!(
    /// `tool.call`: submits a run of one published tool and returns its
    /// outcome, or the state it rests in.
    tool_call,
    |kernel, call| {
        let name = OperationName::new(call.required("tool")?)?;
        let found = match kernel.find_tool(&name).await {
            Ok(found) => found,
            Err(failure) => return Err(waits_for_its_person(kernel, &call, &name, failure)),
        };
        let (effect, hazard) = found.effect();
        // The decision about this call, and the health check before it,
        // were made for the tool as it stood then. A version published in
        // between may have made a read a write: the call is then not the
        // one that was decided, and it is refused.
        if call.decided != Some((effect, hazard)) {
            return Err(codes::busy(
                codes::TOOL_CHANGED,
                format!(
                    "`{name}` was published again while this call was being decided, with another effect."
                ),
                "Call the tool again.",
            ));
        }
        let input: Values = match call.input.get("input") {
            Some(given) => serde_json::from_value(given.clone()).map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "The tool's input holds a value that cannot be taken.",
                    "Use text, whole numbers, true or false, lists, and maps; write an exact number as text.",
                )
            })?,
            None => Values::new(),
        };
        let environment = match call.text("environment") {
            Some(given) => Environment::new(given)?,
            None => found
                .compiled_target
                .default_environment()
                .map(|environment| environment.name.clone())
                .ok_or_else(|| {
                    codes::input(
                        codes::NOT_FOUND,
                        "The tool's target declares no environment.",
                        "Declare an environment in the target's files and publish again.",
                    )
                })?,
        };
        if found
            .compiled_target
            .environment_named(&environment)
            .is_none()
        {
            return Err(codes::input(
                codes::NOT_FOUND,
                format!(
                    "The target `{}` has no environment named `{environment}`.",
                    found.target
                ),
                "Leave `environment` out to use the target's default.",
            ));
        }
        let given = given_source(kernel, &call, &found).await?;
        let store = kernel.store()?;
        let principal = &call.caller.principal;
        // What the run holds alone, named before anything is kept: an input
        // that names a device and has no value that can be read is refused
        // here, and no run is ever handed out without what it names.
        let exclusive = kernel
            .held_alone(
                principal.workspace,
                &found.compiled_target,
                &name,
                &environment,
                (effect != EffectClass::Read, &input),
            )
            .await?;
        let identity = (principal.principal.kind == PrincipalKind::Person)
            .then_some(Identity::Person(principal.principal.id));
        // The source is stored before the run is admitted, under a name
        // that is a keyed digest of its bytes. That name is part of what
        // makes a run the same run, so the same call with another file is
        // another run, and a resumed run reads the bytes it was given.
        let source = match given {
            Some(given) => {
                let size = given.bytes.len() as u64;
                let blob = store
                    .blobs()
                    .put(NewBlob {
                        workspace: principal.workspace,
                        owner: OwnerRef::of(&Identity::Person(principal.principal.id)),
                        kind: BlobKind::Input,
                        class: RetentionClass::Long,
                        plain: given.bytes,
                    })
                    .await?;
                Some(KeptSource {
                    blob,
                    kind: given.kind,
                    name: given.name,
                    size,
                })
            }
            None => None,
        };
        let input_hash = match &source {
            None => input.digest(),
            Some(source) => {
                let mut hasher = FieldHasher::new();
                hasher.field("purpose", b"anything2mcp call with source 1");
                hasher.field("input", input.digest().to_string().as_bytes());
                hasher.field("source", source.blob.to_string().as_bytes());
                hasher.finish()
            }
        };
        // A call with an idempotency key is the same call as the first
        // one made with it: its run is given back, unfinished or finished,
        // and no other is started (decision 0160). Two calls with one key
        // are one at a time from the look at the key to the binding of
        // the run, so the second finds what the first bound.
        let keyed = match call.idempotency_key.as_deref() {
            Some(text) => Some(Keyed {
                key: CallerKey::new(text)?,
                request: request_digest(&name, &environment, &input_hash),
            }),
            None => None,
        };
        let _one_at_a_time = match &keyed {
            Some(keyed) => Some(
                kernel
                    .inner
                    .key_locks
                    .of(keyed.lock_name(principal))
                    .lock_owned()
                    .await,
            ),
            None => None,
        };
        if let Some(keyed) = &keyed {
            let looked =
                looked_up(kernel, principal, keyed, (&name, &environment, &input_hash)).await?;
            match looked {
                Looked::Free | Looked::Held => {}
                Looked::Reused => {
                    return Err(codes::input(
                        codes::IDEMPOTENCY_KEY_REUSED,
                        "This idempotency key was given before with another call: another tool, environment, input, or source. Nothing was started.",
                        "Use a new key for a new call. To get the run of the call the key was first given with, make that call again with the key, or call `run.list` with `idempotency_key`.",
                    ));
                }
                Looked::Bound(run) => {
                    drop(_one_at_a_time);
                    let row = kernel.wait_for_rest(run, wait_of(&call)).await?;
                    return repeated(run_output(kernel, &call, row, Tell::Person).await?);
                }
            }
        }
        let stored = store
            .blobs()
            .put(NewBlob {
                workspace: principal.workspace,
                owner: OwnerRef::of(&Identity::Person(principal.principal.id)),
                kind: BlobKind::Input,
                class: RetentionClass::Long,
                plain: encode_values(&input)?,
            })
            .await?;
        let run = NewRun {
            workspace: principal.workspace,
            principal: principal.principal.id,
            client_label: codes::shown(&call.caller.client),
            tool_name: name.clone(),
            tool_kind: match found.tool.runs {
                ToolRuns::Operation(_) => ToolKind::Operation,
                ToolRuns::Pipeline(_) => ToolKind::Pipeline,
            },
            target: found.target.clone(),
            target_version: found.compiled_target_hash,
            environment: environment.clone(),
            identity,
            effect,
            input_hash,
            input: Some(stored),
            retention: RetentionClass::Long,
        };
        let facts = CallerFacts::of(&call.caller, call.decision).with_project(call.project.clone());
        let kept = run.clone();
        let to_hold = keyed.clone();
        // The call of a tool that only reads is kept as its run is, without
        // a disk sync of its own (spec section 208, Reads); a caller's key
        // is held synced whatever the tool does (decision 0160).
        let durability = if effect == EffectClass::Read && to_hold.is_none() {
            Durability::Relaxed
        } else {
            Durability::Synced
        };
        store
            .write(durability, move |tx| {
                keep_run_call(tx, &kept, stored, &facts)?;
                if let Some(held) = &to_hold {
                    // Held before the run is admitted: a call stopped in
                    // between leaves the key held, and the next call with
                    // it looks for the run before it starts another.
                    tx.ledger().hold_caller_key(
                        &kept.workspace,
                        &kept.principal,
                        &held.key,
                        &held.request,
                    )?;
                }
                match &source {
                    Some(source) => keep_run_source(tx, &kept, source),
                    None => Ok(()),
                }
            })
            .await?;
        let work_target = run.target.clone();
        let work_environment = environment.clone();
        let admitted = kernel
            .sched()?
            .submit(Submission {
                job: JobRequirements {
                    kind: JobKind::Execute,
                    target: run.target.clone(),
                    environment,
                    modes: Vec::new(),
                    os: None,
                    acts_as: Some(run.principal),
                    session: None,
                    session_limits: SessionLimits {
                        reads: 4,
                        writes: 1,
                    },
                    exclusive,
                    max_step: Duration::from_secs(30),
                    writes: effect != EffectClass::Read,
                    verify_after_loss: false,
                },
                run,
                priority: Priority::Interactive,
                health: sched_health(kernel),
                queue_wait: None,
                budgets: Vec::new(),
            })
            .await;
        let admitted = match admitted {
            Ok(admitted) => admitted,
            Err(refused) => {
                // Nothing was admitted, so the key is let go: the same call
                // may be made again with it.
                if let Some(keyed) = &keyed {
                    let (workspace, person, key) = (
                        principal.workspace,
                        principal.principal.id,
                        keyed.key.clone(),
                    );
                    let _ = store
                        .write(Durability::Synced, move |tx| {
                            tx.ledger().release_caller_key(&workspace, &person, &key)
                        })
                        .await;
                }
                let work = HeldWork {
                    target: &work_target,
                    module: found.tool.module.as_deref(),
                    tool: &name,
                    environment: &work_environment,
                    effect,
                    run: None,
                };
                return Err(held(kernel, &call, &work, refused).await);
            }
        };
        // Rule 6: a run of this caller, tool version, and input that is
        // unfinished, running, resting for a person, or stopped and able
        // to be resumed, is given back instead of starting another. Only
        // a final run, completed, failed, rejected, cancelled, or expired,
        // lets the same call start a new one (spec section 208).
        let (run, earlier) = match admitted {
            Admitted::New { run, .. } => (run, false),
            Admitted::Existing { run } => (run, true),
        };
        if let Some(keyed) = &keyed {
            let (workspace, person, key) = (
                principal.workspace,
                principal.principal.id,
                keyed.key.clone(),
            );
            store
                .write(Durability::Synced, move |tx| {
                    tx.ledger().bind_caller_key(&workspace, &person, &key, run)
                })
                .await?;
        }
        drop(_one_at_a_time);
        let row = kernel.wait_for_rest(run, wait_of(&call)).await?;
        let output = run_output(kernel, &call, row, Tell::Person).await?;
        if earlier {
            return given_back(output);
        }
        Ok(output)
    }
);

/// Marks a run that rule 6 gave back to a call: an earlier, unfinished run
/// of the same caller, tool version, and input.
fn given_back(mut output: Output) -> Result<Output, Failure> {
    let status = output.result["status"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    if let Json::Object(map) = &mut output.result {
        map.insert("earlier_run".to_owned(), json!(true));
    }
    Ok(output.warn(format!(
        "A run of this tool with the same input was started before and is not finished (`{status}`): this is that run, and no other was started. Resume it, or cancel it to start a new one."
    )))
}

/// A call's idempotency key, and the digest of what the call asks for.
#[derive(Clone)]
struct Keyed {
    key: CallerKey,
    request: a2m_core::Digest,
}

impl Keyed {
    /// The name of the lock for this key of this caller, in memory only.
    fn lock_name(&self, principal: &crate::dispatch::Principal) -> String {
        let mut hasher = FieldHasher::new();
        hasher.field("purpose", b"anything2mcp caller key lock 1");
        hasher.field("workspace", principal.workspace.to_string().as_bytes());
        hasher.field("principal", principal.principal.id.to_string().as_bytes());
        hasher.field("key", self.key.as_str().as_bytes());
        hasher.finish().to_string()
    }
}

/// What a call asks for, as a key is held to it: the tool, the
/// environment, and the input with its source. The version of the tool is
/// not part of it: the same call made after a publish is still the same
/// call, and its key still gives back its run.
fn request_digest(
    name: &OperationName,
    environment: &Environment,
    input_hash: &a2m_core::Digest,
) -> a2m_core::Digest {
    let mut hasher = FieldHasher::new();
    hasher.field("purpose", b"anything2mcp keyed call 1");
    hasher.field("tool", name.as_str().as_bytes());
    hasher.field("environment", environment.as_str().as_bytes());
    hasher.field("input", input_hash.to_string().as_bytes());
    hasher.finish()
}

/// What the store holds for a call's key.
enum Looked {
    /// Nothing: the call is the first with this key.
    Free,
    /// Held by an earlier call with the same request that admitted no run.
    Held,
    /// Given before with another request.
    Reused,
    /// Bound to this run.
    Bound(RunId),
}

/// Looks a call's key up, and binds a held key to the run its earlier call
/// was admitted as when that call stopped before it could.
async fn looked_up(
    kernel: &Kernel,
    principal: &crate::dispatch::Principal,
    keyed: &Keyed,
    call: (&OperationName, &Environment, &a2m_core::Digest),
) -> Result<Looked, Failure> {
    let (workspace, person) = (principal.workspace, principal.principal.id);
    let (key, request) = (keyed.key.clone(), keyed.request);
    let (tool, environment, input_hash) = (call.0.clone(), call.1.clone(), *call.2);
    kernel
        .store()?
        .write(Durability::Synced, move |tx| {
            let mut ledger = tx.ledger();
            let Some(row) = ledger.caller_key(&workspace, &person, &key)? else {
                return Ok(Looked::Free);
            };
            if row.request != request {
                return Ok(Looked::Reused);
            }
            if let Some(run) = row.run {
                return Ok(Looked::Bound(run));
            }
            match ledger.run_called_since(
                &workspace,
                &person,
                (&tool, &environment, &input_hash),
                row.held_at,
            )? {
                Some(run) => {
                    ledger.bind_caller_key(&workspace, &person, &key, run)?;
                    Ok(Looked::Bound(run))
                }
                None => Ok(Looked::Held),
            }
        })
        .await
}

/// The output of a call that was made before with the same key: the run
/// it started, marked as given back.
fn repeated(mut output: Output) -> Result<Output, Failure> {
    if let Json::Object(map) = &mut output.result {
        map.insert("repeated".to_owned(), json!(true));
    }
    Ok(output.warn(
        "This call was made before with the same idempotency key: this is the run it started, and no other was started.",
    ))
}

/// The most runs `run.list` returns when the call names no limit.
const LIST_PAGE: u32 = 20;

handler!(
    /// `run.list`: the caller's own runs, newest first, with what a caller
    /// needs to decide what to do next with each.
    run_list,
    |kernel, call| {
        let principal = &call.caller.principal;
        // A run is its person's alone; a caller that is no person, and
        // acts for none, has no runs. No role lists another person's runs:
        // an auditor reads them through `trace.show` and the audit log.
        let Some(person) = principal.person() else {
            return Ok(Output::ok(json!({"runs": [], "complete": true})));
        };
        let invalid = |message: &str, fix: &str| codes::input(codes::SCHEMA_INVALID, message, fix);
        let states = match call.input.get("state") {
            Some(Json::Array(items)) => items
                .iter()
                .map(|item| {
                    item.as_str()
                        .and_then(|text| text.parse::<RunState>().ok())
                        .ok_or_else(|| {
                            invalid(
                                "A state to list by is not a run's state.",
                                "Use states such as `queued`, `running`, `needs_approval`, `stopped`, `completed`, or `failed`.",
                            )
                        })
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => Vec::new(),
        };
        let after = call
            .text("after")
            .map(|text| {
                text.parse::<RunId>().map_err(|_| {
                    invalid(
                        "`after` is not a run's identifier.",
                        "Pass the `after` the previous page gave.",
                    )
                })
            })
            .transpose()?;
        let limit = call
            .int("limit")
            .and_then(|limit| u32::try_from(limit).ok())
            .unwrap_or(LIST_PAGE)
            .clamp(1, 100);
        let query = RunQuery {
            workspace: principal.workspace,
            principal: person,
            states,
            tool: call.text("tool").map(OperationName::new).transpose()?,
            target: call
                .text("target")
                .map(a2m_core::TargetName::new)
                .transpose()?,
            since: call.int("since").map(a2m_core::Timestamp::from_unix_millis),
            caller_key: call
                .text("idempotency_key")
                .map(CallerKey::new)
                .transpose()?,
            after,
            // One more than is shown, to know whether the list goes on.
            limit: limit + 1,
        };
        let listed = kernel
            .store()?
            .read(move |tx| {
                let rows = tx.ledger().runs(&query)?;
                // Whether a record is in doubt is read from the ledger, and
                // is yes when it cannot be read.
                let doubts = rows
                    .iter()
                    .map(|row| {
                        tx.ledger()
                            .in_doubt(row.id)
                            .map_or(true, |found| !found.is_empty())
                    })
                    .collect::<Vec<bool>>();
                Ok((rows, doubts))
            })
            .await
            .map_err(|failure| {
                if failure.code() == &codes::NOT_FOUND {
                    no_such_run()
                } else {
                    failure
                }
            })?;
        let (mut rows, doubts) = listed;
        let complete = rows.len() <= limit as usize;
        rows.truncate(limit as usize);
        let runs: Vec<Json> = rows
            .iter()
            .zip(doubts)
            .map(|(row, in_doubt)| listed_run(kernel, row, in_doubt))
            .collect();
        let mut out = json!({"runs": runs, "complete": complete});
        let mut output = Output::ok(Json::Null);
        if !complete && let Some(last) = rows.last() {
            out["after"] = json!(last.id.to_string());
            let mut args = call.input.clone();
            args.insert("after".to_owned(), json!(last.id.to_string()));
            output = output.then(Next::new(
                "run.list",
                Json::Object(args),
                "for the next page",
            ));
        }
        output.result = out;
        Ok(output)
    }
);

/// One run as `run.list` shows it.
fn listed_run(kernel: &Kernel, row: &RunRow, in_doubt: bool) -> Json {
    let approved = row.state == RunState::NeedsApproval
        && row
            .diff_hash
            .is_some_and(|diff| kernel.inner.signals.approved(row.id, &diff));
    let waits = matches!(
        row.state,
        RunState::NeedsApproval | RunState::NeedsLogin | RunState::NeedsInput
    ) && !approved;
    let again = json!({"run_id": row.id.to_string()});
    let next = match row.state {
        RunState::Queued | RunState::Validating | RunState::Running => {
            Next::new("run.get", again, "in a few seconds")
        }
        RunState::NeedsApproval if approved => Next::new("run.resume", again, "now"),
        RunState::NeedsApproval => Next::new("run.resume", again, "after the person approves"),
        RunState::NeedsLogin => Next::new("run.resume", again, "after the person signs in"),
        RunState::NeedsInput => Next::new("run.resume", again, "after the person answers"),
        RunState::Stopped => Next::new(
            "run.resume",
            again,
            "to continue the run; every record in doubt is read first",
        ),
        RunState::Completed => Next::new("run.get", again, "to read its result"),
        RunState::Expired => Next::new(
            "tool.call",
            json!({"tool": row.tool_name.as_str()}),
            "with the same input, if the write is still wanted",
        ),
        _ => Next::new("trace.show", again, "to see what happened"),
    };
    let mut entry = json!({
        "run_id": row.id.to_string(),
        "tool": row.tool_name.as_str(),
        "target": row.target.as_str(),
        "status": row.state.as_str(),
        "created_at": row.created_at.as_unix_millis(),
        "in_doubt": in_doubt,
        "waits_for_person": waits,
        "next": {"action": next.action, "args": next.args, "when": next.when},
    });
    if let Some(started) = row.started_at {
        entry["started_at"] = json!(started.as_unix_millis());
    }
    if let Some(ended) = row.finished_at {
        entry["ended_at"] = json!(ended.as_unix_millis());
    }
    if let Some((class, code)) = &row.failure {
        entry["failure"] = json!({"class": class.to_string(), "code": code.to_string()});
    }
    entry
}

pub(crate) fn wait_of(call: &Call) -> Duration {
    let seconds = call.int("wait_seconds").unwrap_or(DEFAULT_WAIT_SECONDS);
    Duration::from_secs(u64::try_from(seconds).unwrap_or(0))
}

fn no_such_run() -> Failure {
    codes::input(
        codes::NOT_FOUND,
        "There is no such run.",
        "Call `run.list` to see your runs.",
    )
}

pub(super) fn run_id(call: &Call) -> Result<RunId, Failure> {
    call.required("run_id")?.parse::<RunId>().map_err(|_| {
        codes::input(
            codes::SCHEMA_INVALID,
            "That is not a run's identifier.",
            "Pass the `run_id` an earlier result gave.",
        )
    })
}

impl Kernel {
    /// The run, when it is the caller's own: in the caller's workspace, and
    /// started by the person the caller is or was proved to act for. A run
    /// is read, resumed, and cancelled by that person and by nobody else,
    /// whatever role they hold: a run acts under its person's session, and
    /// a session is its person's alone. Another person's run is answered
    /// as no run at all.
    pub(super) async fn own_run(&self, call: &Call, run: RunId) -> Result<RunRow, Failure> {
        let row = self.run_in_workspace(call, run).await?;
        if call.caller.principal.person() == Some(row.principal) {
            Ok(row)
        } else {
            Err(no_such_run())
        }
    }

    /// The run, when it belongs to the caller's workspace, whoever started
    /// it. Only for `trace.show`: reading a run's evidence is what the
    /// auditor's role is for, and the dispatcher's decision was that the
    /// caller holds the role the action needs. It shows what happened and
    /// can neither resume nor change the run.
    pub(super) async fn run_in_workspace(
        &self,
        call: &Call,
        run: RunId,
    ) -> Result<RunRow, Failure> {
        let row = self.store()?.read(move |tx| tx.ledger().run(run)).await?;
        if row.workspace == call.caller.principal.workspace {
            Ok(row)
        } else {
            Err(no_such_run())
        }
    }

    /// Asks the policy engine whether whoever resumes a run may use its
    /// tool, and records the answer (spec section 212, step 9). The run's
    /// own caller, kept when it was made, is asked about again at guard.
    async fn may_resume(&self, call: &Call, row: &RunRow) -> Result<(), Failure> {
        let policy = self.policy().cloned().ok_or_else(|| {
            codes::busy(
                codes::ENGINE_DEGRADED,
                "No policy set is loaded, so nothing can be decided.",
                "Call `doctor.run` for the fix.",
            )
        })?;
        let tool = self
            .compiled_target_by_hash(&row.target, &row.target_version)
            .await
            .ok()
            .and_then(|compiled_target| {
                let tool = compiled_target.tool(&row.tool_name)?.clone();
                let hazard = match tool.runs {
                    ToolRuns::Operation(index) => {
                        compiled_target.operation(index).map(|found| found.hazard)
                    }
                    ToolRuns::Pipeline(index) => {
                        compiled_target.pipeline(index).map(|found| found.hazard)
                    }
                };
                Some((tool.module, hazard?))
            });
        let (module, hazard) = tool.unwrap_or((None, a2m_core::Hazard::None));
        let caller = &call.caller;
        let mut context = Context::plain(caller.principal.workspace, row.environment.clone());
        context.effect = row.effect;
        context.hazard = hazard;
        context.toolset = self.toolset_for_decision(caller.toolset.as_ref()).await;
        context.caller_is_agent = caller.is_agent;
        context.acting_for = caller.principal.acting_for.clone();
        let decision = policy
            .decide_alone(a2m_policy::Request {
                principal: caller.principal.principal.clone(),
                question: Question::UseTool,
                resource: Resource::Tool(ToolRef {
                    target: row.target.clone(),
                    module: ModuleName::new(module.as_deref().unwrap_or("main"))?,
                    tool: row.tool_name.clone(),
                }),
                context,
                run: Some(row.id),
                diff_hash: None,
            })
            .await;
        match decision.refusal {
            Some(refusal) => Err(refusal),
            None if decision.allowed() => Ok(()),
            None => Err(codes::policy(
                a2m_policy::NOT_GRANTED,
                "Policy did not allow this caller to use the run's tool.",
                "Ask an administrator for a grant on this tool.",
            )),
        }
    }

    /// The run, and whether the scheduler holds a job for it that is
    /// waiting or leased, read in one transaction. A job a runner has
    /// claimed is leased from the transaction of its claim to the one that
    /// records how it ended, so nothing the runner does between the two is
    /// taken for rest.
    async fn run_and_work(&self, run: RunId) -> Result<(RunRow, bool), Failure> {
        self.store()?
            .read(move |tx| {
                let row = tx.ledger().run(run)?;
                let working = Scheduler::unfinished_job(tx, run)?.is_some();
                Ok((row, working))
            })
            .await
    }

    /// Waits until the run has ended, or rests or has stopped with no job
    /// waiting or in hand for it, or until `wait` has passed, and gives the
    /// run as it then stands. It waits on the notice that a run changed,
    /// never on a timer alone.
    ///
    /// When the wait gives up, or the notices end, the run is read once
    /// more and that row is given: the row read before the wait can be as
    /// old as the whole wait, and a run that ended in the instant of giving
    /// up would otherwise be shown still running beside the events and the
    /// result read after it (decision 0553).
    pub(crate) async fn wait_for_rest(
        &self,
        run: RunId,
        wait: Duration,
    ) -> Result<RunRow, Failure> {
        let mut changed = self.run_watch();
        let give_up = tokio::time::sleep(wait);
        tokio::pin!(give_up);
        loop {
            // The notice is marked seen before the look, so that a change
            // between the look and the wait is not missed.
            changed.borrow_and_update();
            let (row, working) = self.run_and_work(run).await?;
            let active = matches!(
                row.state,
                RunState::Queued | RunState::Validating | RunState::Running
            );
            if row.state.is_final() || !(active || working) {
                return Ok(row);
            }
            tokio::select! {
                alive = changed.changed() => {
                    if alive.is_err() {
                        return Ok(self.run_and_work(run).await?.0);
                    }
                }
                () = &mut give_up => return Ok(self.run_and_work(run).await?.0),
            }
        }
    }
}

/// Whether an action may tell the run's person that the run waits for
/// them. The actions that start or continue a run may; reading a run asks
/// nobody anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tell {
    /// `tool.call` and `run.resume`.
    Person,
    /// `run.get`.
    Nobody,
}

/// What the system itself said, as a failure carries it, in a field of its
/// own and marked as the system's words: never joined into the sentence or
/// the next step, and never an instruction (decision 0162, point 4).
///
/// The failure holds the text whole, as the redactor saw it. Only here, for
/// display, is it cut to [`a2m_core::SAID_LONGEST`] characters, never inside
/// a redaction mark, and `cut` says so (decision 0185). Its line breaks are
/// carried as JSON escapes them.
pub(crate) fn said_json(failure: &Failure) -> Option<Json> {
    failure.said().map(|said| {
        let (text, cut) = a2m_core::said_cut(said, a2m_core::SAID_LONGEST);
        if cut {
            json!({"by": SAID_BY, "text": text, "cut": true})
        } else {
            json!({"by": SAID_BY, "text": text})
        }
    })
}

/// An event's detail with every `said`, what the system itself said, made
/// neutral for the door (`a2m_core::said_neutral`, decision 0193): nothing
/// in it can reorder, hide, or restyle what a reader is later shown.
fn neutral_said(value: Json) -> Json {
    match value {
        Json::Object(map) => Json::Object(
            map.into_iter()
                .map(|(key, value)| match (key.as_str(), value) {
                    ("said", Json::String(text)) => {
                        let shown = a2m_core::said_neutral(&text).into_owned();
                        (key, Json::String(shown))
                    }
                    (_, value) => (key, neutral_said(value)),
                })
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.into_iter().map(neutral_said).collect()),
        other => other,
    }
}

/// Who `said` is the words of.
pub(crate) const SAID_BY: &str = "system";

/// The run as `tool.call`, `run.get`, and `run.resume` return it, with the
/// next step for the state it is in.
pub(crate) async fn run_output(
    kernel: &Kernel,
    call: &Call,
    row: RunRow,
    tell: Tell,
) -> Result<Output, Failure> {
    let store = kernel.store()?;
    let run = row.id;
    let events = store
        .read(move |tx| tx.ledger().events(run, 0, 10_000))
        .await?;
    let mode = events.iter().rev().find_map(|event| {
        let payload: Json = serde_json::from_str(&event.payload).ok()?;
        payload
            .get("provider")
            .and(payload.get("mode"))
            .and_then(Json::as_str)
            .map(str::to_owned)
    });
    // The failure that ended or rested the run, whole, as the ledger kept
    // it: its sentence, its next step, and what the system said, apart
    // (decision 0172). How its records ended, counted.
    let (stored, tally) = store
        .read(move |tx| {
            let mut ledger = tx.ledger();
            Ok((ledger.run_failure(run)?, ledger.tally(run)?))
        })
        .await?;
    let failure = row.failure.as_ref().map(|(class, code)| {
        stored.unwrap_or_else(|| {
            Failure::new(
                *class,
                code.clone(),
                format!("The run ended as `{}`.", row.state),
                "Call `trace.show` with the run's identifier to see what happened.",
            )
        })
    });

    let mut out = serde_json::Map::new();
    out.insert("run_id".to_owned(), json!(row.id.to_string()));
    out.insert("tool".to_owned(), json!(row.tool_name.as_str()));
    out.insert("status".to_owned(), json!(row.state.as_str()));
    out.insert("events".to_owned(), json!(events.len()));
    if let Some(mode) = mode {
        out.insert("mode".to_owned(), json!(mode));
    }
    if let Some(result) = kernel.stored_values(row.result).await? {
        // A caller is shown the values themselves: an exact number as its
        // exact decimal text, not as the engine keeps it.
        out.insert("result".to_owned(), crate::render::plain_values(&result));
    }
    if let Some(diff) = row.diff_hash {
        out.insert(
            "diff".to_owned(),
            json!({
                "hash": diff.to_string(),
                "detail": row.diff.map(|blob| format!("blob:{blob}")),
            }),
        );
    }
    if let Some(trace) = row.trace {
        out.insert("trace".to_owned(), json!(format!("blob:{trace}")));
    }
    if tally.acknowledged > 0 {
        // Accepted by the system and never read back: never counted as
        // verified (decision 0172).
        out.insert("not_read_back".to_owned(), json!(tally.acknowledged));
    }
    if let Some(failure) = &failure {
        let mut shown = json!({
            "class": failure.class().to_string(),
            "code": failure.code().to_string(),
            "message": failure.message(),
            "fix": failure.next_step(),
        });
        if let Some(said) = said_json(failure) {
            shown["said"] = said;
        }
        out.insert("failure".to_owned(), shown);
    }

    let again = json!({"run_id": row.id.to_string()});
    let (summary, exit, next): (String, ExitClass, Option<Next>) = match row.state {
        RunState::Completed => ("The run completed.".to_owned(), ExitClass::Succeeded, None),
        RunState::Queued | RunState::Validating | RunState::Running => (
            format!("The run is `{}`.", row.state),
            ExitClass::Succeeded,
            Some(Next::new("run.get", again, "in a few seconds")),
        ),
        RunState::NeedsApproval => {
            let signals = &kernel.inner.signals;
            if row
                .diff_hash
                .is_some_and(|diff| signals.approved(row.id, &diff))
            {
                // A person approved this diff at the desk and the run was
                // not resumed yet. Nobody is asked again; the next step is
                // the caller's own.
                out.insert("approved".to_owned(), json!(true));
                out.insert(
                    "person".to_owned(),
                    json!("A person approved this write. It waits to be resumed."),
                );
                (
                    "A person approved the write. Nothing was written yet: resume the run to carry it out."
                        .to_owned(),
                    ExitClass::Succeeded,
                    Some(Next::new("run.resume", again, "now")),
                )
            } else {
                // The run's person is told, on a surface the caller cannot
                // reach, by the call that rested the run and by no other.
                // The link may be given to an agent: following it is never
                // an approval by itself.
                // A person is told once of one diff of one run: a call that
                // finds the run still resting gives the link it was given.
                let kept = signals.link(row.id, row.state, row.diff_hash.as_ref());
                let link = match (tell, row.diff_hash, kept) {
                    (_, _, Some(kept)) => Some(kept),
                    (Tell::Person, Some(diff_hash), None) => {
                        let asked = kernel
                            .person()
                            .ask_approval(ApprovalAsk {
                                run: row.id,
                                workspace: row.workspace,
                                started_by: row.principal,
                                tool: row.tool_name.to_string(),
                                diff_hash,
                                summary: format!(
                                    "`{}` would write to `{}`.",
                                    row.tool_name, row.target
                                ),
                                effect: row.effect,
                            })
                            .await
                            .ok();
                        if let Some(link) = &asked {
                            signals.keep_link(
                                row.id,
                                KeptLink {
                                    state: row.state,
                                    diff: Some(diff_hash),
                                    link: link.clone(),
                                },
                            );
                        }
                        asked
                    }
                    _ => None,
                };
                if let Some(link) = link {
                    if let Some(url) = link.url {
                        out.insert("link".to_owned(), json!(url));
                    }
                    out.insert("person".to_owned(), json!(link.text));
                }
                (
                    "The write waits for a person's approval. Nothing was written.".to_owned(),
                    ExitClass::PersonNeeded,
                    Some(Next::new("run.resume", again, "after the person approves")),
                )
            }
        }
        RunState::NeedsLogin => {
            let signals = &kernel.inner.signals;
            let link = match tell {
                Tell::Person => {
                    let asked = kernel
                        .person()
                        .ask_sign_in(SignInAsk {
                            session: None,
                            workspace: row.workspace,
                            target: row.target.clone(),
                            environment: row.environment.clone(),
                            identity: Identity::Person(row.principal),
                            reason: a2m_auth::PersonReason::SignIn,
                        })
                        .await
                        .ok();
                    if let Some(link) = &asked {
                        signals.keep_link(
                            row.id,
                            KeptLink {
                                state: row.state,
                                diff: None,
                                link: link.clone(),
                            },
                        );
                    }
                    asked
                }
                Tell::Nobody => signals.link(row.id, row.state, None),
            };
            if let Some(link) = link {
                if let Some(url) = link.url {
                    out.insert("link".to_owned(), json!(url));
                }
                out.insert("person".to_owned(), json!(link.text));
            }
            (
                "The run waits for a person to sign in.".to_owned(),
                ExitClass::PersonNeeded,
                Some(Next::new("run.resume", again, "after the person signs in")),
            )
        }
        RunState::NeedsInput => (
            "The run waits for an answer from a person.".to_owned(),
            ExitClass::PersonNeeded,
            Some(Next::new("run.resume", again, "after the person answers")),
        ),
        RunState::Stopped => (
            "The run stopped and can be resumed. Resuming reconciles every doubtful record first."
                .to_owned(),
            ExitClass::Failed,
            Some(Next::new("run.resume", again, "to continue the run")),
        ),
        // A person declined the write, or the approval window ended. The
        // run is final: the same call again is a new run with a new diff.
        RunState::Expired => {
            // What the run's person did, in the words the desk recorded.
            if let Some(failure) = &failure {
                out.insert("person".to_owned(), json!(failure.message()));
            }
            (
                "The write was not approved. Nothing was written.".to_owned(),
                ExitClass::Failed,
                Some(Next::new(
                    "tool.call",
                    json!({"tool": row.tool_name.as_str()}),
                    "with the same input, if the write is still wanted",
                )),
            )
        }
        // The level a person set for the call is `dry-run`: the write was
        // planned and previewed, and nothing was sent. The run is finished
        // as that preview, not as an error (spec section 227).
        RunState::Failed
            if failure
                .as_ref()
                .is_some_and(|failure| *failure.code() == a2m_policy::AUTONOMY_DRY_RUN) =>
        {
            out.insert("status".to_owned(), json!("previewed"));
            out.remove("failure");
            (
                "The autonomy level for this call is `dry-run`: the write was planned and previewed, and nothing was sent."
                    .to_owned(),
                ExitClass::Succeeded,
                Some(Next::new("autonomy.status", json!({"tool": row.tool_name.as_str()}), "to see the level in force and the grant that set it")),
            )
        }
        other => (
            format!("The run ended as `{other}`."),
            ExitClass::Failed,
            Some(Next::new("trace.show", again, "to see what happened")),
        ),
    };
    out.insert("summary".to_owned(), json!(summary));
    let _ = call;
    let mut output = Output::ok(Json::Object(out)).exit(exit);
    output.next = next;
    // A run that rests on a person has not done its part (decision 0458).
    output.run_rests = exit == ExitClass::PersonNeeded;
    if exit == ExitClass::Failed {
        let failure = failure.unwrap_or_else(|| {
            Failure::new(
                a2m_core::FailureClass::Rejected,
                codes::RUN_NOT_COMPLETED,
                format!("The run ended as `{}`.", row.state),
                "Call `trace.show` with the run's identifier to see what happened.",
            )
        });
        output = output.failed(failure);
    }
    Ok(output)
}

handler!(
    /// `run.get`: where one run stands.
    run_get,
    |kernel, call| {
        let row = kernel.own_run(&call, run_id(&call)?).await?;
        run_output(kernel, &call, row, Tell::Nobody).await
    }
);

handler!(
    /// `run.resume`: queues the job that continues a run that rests or
    /// stopped, and returns where the run then stands. The engine
    /// reconciles before it writes; an approval is checked, and used, by
    /// the engine through the policy engine, never here.
    run_resume,
    |kernel, call| {
        let run = run_id(&call)?;
        let row = kernel.own_run(&call, run).await?;
        if !matches!(
            row.state,
            RunState::NeedsApproval
                | RunState::NeedsLogin
                | RunState::NeedsInput
                | RunState::Stopped
        ) {
            return run_output(kernel, &call, row, Tell::Nobody).await;
        }
        // Whoever resumes must be allowed the run's tool now; a kill
        // switch that covers the work answers here as well. The facts of
        // the caller that started the run are left as they were kept: a
        // resume never changes whose run it is, or what its caller was.
        kernel.may_resume(&call, &row).await?;
        // What the run's tool holds alone, as when the run was made. A run
        // whose compiled target cannot be read is not queued: its job would
        // be handed out without what it must hold.
        let compiled_target = kernel
            .compiled_target_by_hash(&row.target, &row.target_version)
            .await?;
        let input = kernel.run_input(&row).await?;
        let exclusive = kernel
            .held_alone(
                row.workspace,
                &compiled_target,
                &row.tool_name,
                &row.environment,
                (row.effect != EffectClass::Read, &input),
            )
            .await?;
        let give_up = tokio::time::Instant::now() + wait_of(&call);
        let mut row = row;
        // Twice at most: a job for the run may be waiting or leased already,
        // such as the reconcile the scheduler queued after a lost lease. A
        // reconcile settles what was in doubt and leaves the run stopped;
        // going on from there is this call's own job, queued once the
        // other has ended.
        // The scheduler's `resume` says which: this call's own job queued,
        // or the run's reconcile found, which it hands out now, or at the
        // end of a quarantine, and never loses (decision 0201).
        let mut reconciling: Option<a2m_sched::Reconciling> = None;
        for last in [false, true] {
            let queued = kernel
                .sched()?
                .resume(Enqueue {
                    run,
                    job: requirements(&row, JobKind::Execute, exclusive.clone()),
                    priority: Priority::Interactive,
                    health: sched_health(kernel),
                    queue_wait: None,
                })
                .await;
            let own = match queued {
                Ok(a2m_sched::Resumed::Queued(_)) => {
                    reconciling = None;
                    true
                }
                Ok(a2m_sched::Resumed::Reconciling(found)) => {
                    reconciling = Some(found);
                    false
                }
                Err(failure) if failure.code() == &codes::SCHEMA_INVALID => false,
                Err(failure) => {
                    let module = kernel
                        .compiled_target_by_hash(&row.target, &row.target_version)
                        .await
                        .ok()
                        .and_then(|compiled_target| {
                            compiled_target.tool(&row.tool_name)?.module.clone()
                        });
                    let work = HeldWork {
                        target: &row.target,
                        module: module.as_deref(),
                        tool: &row.tool_name,
                        environment: &row.environment,
                        effect: row.effect,
                        run: Some(run),
                    };
                    return Err(held(kernel, &call, &work, failure).await);
                }
            };
            kernel.run_changed();
            let left = give_up.saturating_duration_since(tokio::time::Instant::now());
            // The job, this call's own or the one that was there first, is
            // unfinished in the scheduler's table from before this wait
            // begins until its work has ended, so the wait cannot return in
            // between.
            row = kernel.wait_for_rest(run, left).await?;
            if own || last || row.state != RunState::Stopped || left.is_zero() {
                break;
            }
        }
        let still = row.state == RunState::Stopped;
        let output = run_output(kernel, &call, row, Tell::Person).await?;
        // The run's reconcile still holds it: the person is told what the
        // scheduler said, a quarantine's time left among it.
        Ok(match reconciling.filter(|_| still) {
            Some(found) => output.warn(found.failure().message()),
            None => output,
        })
    }
);

handler!(
    /// `run.cancel`: stops a running or waiting run.
    run_cancel,
    |kernel, call| {
        let run = run_id(&call)?;
        kernel.own_run(&call, run).await?;
        let outcome = kernel.sched()?.cancel(run).await?;
        kernel.run_changed();
        let said = match outcome {
            CancelOutcome::Cancelled => "The run is cancelled. No runner held it.".to_owned(),
            CancelOutcome::Requested => "A runner holds the run. It finishes the commit point in hand and then cancels the run.".to_owned(),
            CancelOutcome::AlreadyFinal(state) => format!("The run had already ended as `{state}`."),
        };
        Ok(
            Output::ok(json!({"run_id": run.to_string(), "summary": said})).then(Next::new(
                "run.get",
                json!({"run_id": run.to_string()}),
                "to see what was completed before it stopped",
            )),
        )
    }
);

/// A run's events, in order, as `trace.show` and `trace.export` show them.
pub(super) async fn shown_events(kernel: &Kernel, run: RunId) -> Result<Vec<Json>, Failure> {
    let events = kernel
        .store()?
        .read(move |tx| tx.ledger().events(run, 0, 10_000))
        .await?;
    Ok(events
        .iter()
        .map(|event| {
            json!({
                "seq": event.seq,
                "lease": event.epoch.get(),
                "kind": event.kind.as_str(),
                "detail": neutral_said(
                    serde_json::from_str::<Json>(&event.payload).unwrap_or(Json::Null)
                ),
                "evidence": event.evidence.map(|blob| format!("blob:{blob}")),
            })
        })
        .collect())
}

handler!(
    /// `trace.show`: one run's events, in order, and its trace reference.
    trace_show,
    |kernel, call| {
        let run = run_id(&call)?;
        let row = kernel.run_in_workspace(&call, run).await?;
        let shown = shown_events(kernel, run).await?;
        let mut out = json!({"run_id": run.to_string(), "events": shown});
        if let (Some(trace), Json::Object(map)) = (row.trace, &mut out) {
            map.insert("trace".to_owned(), json!(format!("blob:{trace}")));
            // The trace signature is the last line of the stored trace. A
            // trace that cannot be opened or read is shown by its reference
            // alone.
            // The lines are checked against their own chain first: a trace
            // with a line missing, added, or moved is shown as broken, and
            // its signature is not passed on as if it stood.
            if let Ok(opened) = kernel.store()?.blobs().get(&trace).await
                && let Ok(lines) = a2m_logs::read_trace(opened.expose())
            {
                let check = a2m_logs::check_trace(&lines);
                map.insert("trace_check".to_owned(), json!(check.as_str()));
                if check != a2m_logs::TraceCheck::Broken
                    && let Some(a2m_logs::TraceLine::End(end)) = lines.last()
                {
                    map.insert("signature".to_owned(), json!(end.signature.to_string()));
                    map.insert("records".to_owned(), json!(end.records));
                }
            }
        }
        Ok(Output::ok(out))
    }
);

handler!(
    /// `target.show`: a published compiled target as text.
    target_show,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let (compiled_targets, _) = kernel.current_compiled_targets().await?;
        let Some((_, hash, compiled_target)) = compiled_targets
            .into_iter()
            .find(|(name, _, _)| name == &target)
        else {
            return Err(codes::input(
                codes::NOT_FOUND,
                format!("The target `{target}` has no published version."),
                "Publish it with `version.publish`, or lint its drafts with `draft.lint`.",
            ));
        };
        Ok(Output::ok(json!({
            "target": target.as_str(),
            "version": compiled_target.header.version.to_string(),
            "compiled_target_hash": hash.to_string(),
            "text": compiled_target.show()?,
        })))
    }
);

handler!(
    /// `version.diff`: what changed in each tool between two published
    /// versions of a target, each change classified by the closed list of
    /// decision 0439. The breaking tools come first, then the compatible,
    /// then the unchanged; within a tool, the breaking changes first.
    version_diff,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let parsed = |field: &str| -> Result<a2m_core::Version, Failure> {
            call.required(field)?.parse::<a2m_core::Version>().map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    format!("`{field}` is not three numbers joined by dots."),
                    "Write a version as, for example, `2.0.0`; `target.status` lists the published ones.",
                )
            })
        };
        let (from, to) = (parsed("from")?, parsed("to")?);
        let workspace = kernel.installation()?.workspace;
        let listed = target.clone();
        let versions = kernel
            .store()?
            .read(move |tx| tx.versions().list(&workspace, &listed))
            .await?;
        let hash_of = |version: a2m_core::Version| {
            versions
                .iter()
                .find(|row| row.version == version)
                .map(|row| row.compiled_target_hash)
                .ok_or_else(|| {
                    codes::input(
                        codes::NOT_FOUND,
                        format!("The target `{target}` has no published version `{version}`."),
                        "Name two published versions; `target.status` lists them.",
                    )
                })
        };
        let (before_hash, after_hash) = (hash_of(from)?, hash_of(to)?);
        let before = kernel
            .compiled_target_by_hash(&target, &before_hash)
            .await?;
        let after = kernel.compiled_target_by_hash(&target, &after_hash).await?;
        let changes = a2m_files::changes_between(&before, &after);
        let breaking = changes.breaking().count();
        let mut output = Output::ok(json!({
            "target": target.as_str(),
            "from": from.to_string(),
            "to": to.to_string(),
            "breaking": breaking,
            "tools": serde_json::to_value(&changes.tools).map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "The comparison could not be written as JSON.",
                    "Report this as a fault of the engine.",
                )
            })?,
        }));
        if breaking > 0 {
            output = output.warn(format!(
                "{breaking} of the tools of `{from}` break from `{from}` to `{to}` for an agent that calls them as they were; each names why."
            ));
        }
        Ok(output)
    }
);

/// What a trial's answer says it is (decision 0306): fixed words, not the
/// builder's.
const TRIAL_NOTE: &str =
    "This is a trial in the sandbox. A published tool is called with `tool.call`.";

handler!(
    /// `draft.try`: runs one drafted read in the engine's sandbox, as a `Try`
    /// job of its own run, and returns its outcome as `tool.call` would. The
    /// drafts are compiled as a draft; the compiled target is kept in memory
    /// for the run and never becomes a version, so no caller can reach it
    /// through `tool.call`. A drafted write is not tried: a trial that writes
    /// a declared test record needs the publish gates' test records, which
    /// are not built.
    draft_try,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let name = OperationName::new(call.required("tool")?)?;
        let project_folder = call.project_folder()?.to_path_buf();
        let compiled = match super::build::compile_in(
            kernel,
            project_folder,
            &target,
            a2m_files::CompileMode::Draft,
            a2m_files::DRAFT_VERSION,
        )
        .await?
        {
            Ok(compiled) => compiled,
            Err(problems) => {
                // A name only a held draft defines may be why (decision 0298).
                let held = super::build::held_drafts(&call, &target).await?;
                return Err(super::build::noting_held(Failure::from(problems), &held));
            }
        };
        // The asserted reads of the drafts their person confirmed, which
        // the trial may let a page send (decision 0475).
        let confirmed = kernel
            .confirmed_reads_of(
                &target,
                &compiled.compiled_target,
                &compiled.review.asserted,
            )
            .await;
        let compiled_target = std::sync::Arc::new(compiled.compiled_target);
        let Some(tool) = compiled_target.tool(&name).cloned() else {
            // A tool whose draft is held is refused by name, with its
            // question as the next step.
            let held = super::build::held_drafts(&call, &target).await?;
            if let Some(refused) = super::build::held_tool_refusal(&held, name.as_str()) {
                return Err(refused);
            }
            return Err(codes::input(
                codes::NOT_FOUND,
                format!("The drafts of `{target}` hold no tool named `{name}`."),
                "Call `draft.lint` to list the drafted tools.",
            ));
        };
        let found = FoundTool {
            target: target.clone(),
            compiled_target_hash: compiled.encoded.hash,
            compiled_target: std::sync::Arc::clone(&compiled_target),
            tool,
        };
        let (effect, _) = found.effect();
        if effect != EffectClass::Read {
            return Err(codes::input(
                codes::ACTION_NOT_BUILT,
                format!("`{name}` is a drafted {effect}, and only a drafted read is tried today."),
                "Try the tool's reads; a write is proven by the publish gates on a declared test record.",
            ));
        }
        let input: Values = match call.input.get("input") {
            Some(given) => serde_json::from_value(given.clone()).map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "The tool's input holds a value that cannot be taken.",
                    "Use text, whole numbers, true or false, lists, and maps; write an exact number as text.",
                )
            })?,
            None => Values::new(),
        };
        let environment = compiled_target
            .default_environment()
            .map(|environment| environment.name.clone())
            .ok_or_else(|| {
                codes::input(
                    codes::NOT_FOUND,
                    "The drafted target declares no environment.",
                    "Declare an environment in the target's files.",
                )
            })?;
        let file_modes = {
            let (kernel, folder, target, name) = (
                kernel.clone(),
                call.project_folder()?.to_path_buf(),
                target.clone(),
                name.clone(),
            );
            super::build::off_thread(move || {
                Ok(super::build::target_folder(&folder, &target)
                    .ok()
                    .and_then(|folder| {
                        crate::places::file_modes_in(&kernel, folder.as_path(), name.as_str())
                    }))
            })
            .await?
        };
        let binding = named_binding(&compiled_target, &found.tool, &call, file_modes.as_deref())?;
        let surface = binding_surface(&compiled_target, &found.tool, binding.as_ref());
        kernel.keep_draft(
            &target,
            compiled.encoded.hash,
            std::sync::Arc::clone(&compiled_target),
            confirmed,
        );
        let asked_at = kernel.inner.clock.now();
        let run = submit_trial(kernel, &call, &found, &input, environment, binding).await?;
        let mut row = kernel.wait_for_rest(run, wait_of(&call)).await?;
        // The same trial made again is the run that was made first (ledger
        // rule 6). One that was made before this call and rests waiting for
        // a sign-in is taken up again, once, so that a trial made again
        // after the person signed in reads through the session.
        if row.state == RunState::NeedsLogin && row.created_at < asked_at {
            let exclusive = crate::runner::named_by_inputs(
                row.workspace,
                &compiled_target,
                &row.tool_name,
                &row.environment,
                &input,
            )?;
            let queued = kernel
                .sched()?
                .resume(Enqueue {
                    run,
                    job: requirements(&row, JobKind::Try, exclusive),
                    priority: Priority::Interactive,
                    health: sched_health(kernel),
                    queue_wait: None,
                })
                .await;
            if queued.is_ok() {
                kernel.run_changed();
                row = kernel.wait_for_rest(run, wait_of(&call)).await?;
            }
        }
        let waits = row.state == RunState::NeedsLogin;
        let output = run_output(kernel, &call, row, Tell::Person).await?;
        let mut output = output;
        // A trial that waits for a sign-in names the one action that signs
        // in, as the scout's report does (decision 0303). A trial is never
        // resumed: the same trial is made again once the person is signed
        // in.
        if waits && let Some(surface) = &surface {
            output.next = Some(sign_in_next(&target, surface));
        }
        if let Json::Object(answer) = &mut output.result {
            answer.insert("sandbox".to_owned(), json!(true));
            answer.insert("published".to_owned(), json!(false));
            answer.insert("note".to_owned(), json!(TRIAL_NOTE));
        }
        Ok(output.warn("This was a trial of a draft in the sandbox; nothing was published."))
    }
);

/// The surface the binding a trial runs acts on: the one named, or the one
/// the engine chooses by default.
pub(crate) fn binding_surface(
    compiled_target: &a2m_core::CompiledTarget,
    tool: &a2m_core::CompiledTool,
    binding: Option<&a2m_engine::BindingPin>,
) -> Option<a2m_core::SurfaceName> {
    let ToolRuns::Operation(index) = tool.runs else {
        return None;
    };
    let operation = compiled_target.operations.get(index.get())?;
    let position = match binding {
        Some(pin) => pin.position,
        None => a2m_engine::default_binding(operation)?,
    };
    let acted = operation.bindings.get(position)?;
    compiled_target
        .surface(acted.surface)
        .map(|surface| surface.name.clone())
}

/// The one action that signs in to `surface` of `target`, for a read that
/// waits for a sign-in (decision 0303).
pub(crate) fn sign_in_next(target: &a2m_core::TargetName, surface: &a2m_core::SurfaceName) -> Next {
    Next::new(
        "session.login",
        json!({"target": target.as_str(), "surface": surface.as_str()}),
        "then make the same trial again",
    )
}

/// Keeps the call of a trial of one drafted read and submits it as a `Try`
/// job of a run of its own; the compiled target must be kept in memory
/// already (`Kernel::keep_draft`). Gives the run.
pub(crate) async fn submit_trial(
    kernel: &Kernel,
    call: &Call,
    found: &FoundTool,
    input: &Values,
    environment: Environment,
    binding: Option<a2m_engine::BindingPin>,
) -> Result<RunId, Failure> {
    // A trial is another run than a call of the same input, and a trial of
    // one binding another than a trial of another.
    let mut hasher = FieldHasher::new();
    hasher.field("purpose", b"anything2mcp draft try 2");
    hasher.field("input", input.digest().to_string().as_bytes());
    if let Some(binding) = &binding {
        hasher.field("binding", binding.to_json().to_string().as_bytes());
    }
    submit_trial_as(
        kernel,
        call,
        found,
        input,
        environment,
        hasher.finish(),
        binding,
    )
    .await
}

/// The binding of an operation a trial or a recording runs (audit finding
/// AC-6): the one the call names by `mode`, and by `position` (from 1, as
/// the operation's file lists its bindings, `file_modes` being their modes
/// in that order) where two share the mode; with neither, the one that would act if the
/// operation were called live, the first `verified`, else the first not
/// retired. A retired binding is refused. `None` for a pipeline, whose
/// operations are chosen for as live.
pub(crate) fn named_binding(
    compiled_target: &a2m_core::CompiledTarget,
    tool: &a2m_core::CompiledTool,
    call: &Call,
    file_modes: Option<&[String]>,
) -> Result<Option<a2m_engine::BindingPin>, Failure> {
    let ToolRuns::Operation(index) = tool.runs else {
        return Ok(None);
    };
    let Some(operation) = compiled_target.operation(index) else {
        return Ok(None);
    };
    let mode = call.text("mode");
    // The call counts bindings as the operation's file lists them; the
    // compiled target holds them in the order the compiler gave them (package
    // 4.6). A place that cannot be turned into the compiled target's names no
    // binding: `usize::MAX`.
    let position = call
        .int("position")
        .and_then(|position| usize::try_from(position).ok())
        .and_then(|position| position.checked_sub(1))
        .map(|given| {
            let compiled_modes: Vec<&str> = operation
                .bindings
                .iter()
                .map(|binding| binding.mode.as_str())
                .collect();
            match file_modes {
                Some(file_modes) => {
                    crate::places::compiled_place(&compiled_modes, file_modes, given)
                        .unwrap_or(usize::MAX)
                }
                None => given,
            }
        });
    let unnamed = || {
        codes::input(
            codes::NOT_FOUND,
            format!(
                "The operation `{}` has no binding{}{} that may run.",
                operation.name,
                mode.map(|mode| format!(" of the mode `{}`", codes::shown(mode)))
                    .unwrap_or_default(),
                position
                    .map(|at| format!(" at position {}", at + 1))
                    .unwrap_or_default()
            ),
            "Name the binding by `mode`, and by `position` counted from 1 where two share the mode; a retired binding never runs.",
        )
    };
    let chosen = if mode.is_none() && position.is_none() {
        a2m_engine::default_binding(operation).ok_or_else(unnamed)?
    } else {
        let matching: Vec<usize> = operation
            .bindings
            .iter()
            .enumerate()
            .filter(|(at, binding)| {
                mode.is_none_or(|mode| binding.mode.as_str() == mode)
                    && position.is_none_or(|position| position == *at)
                    && binding.status != a2m_core::BindingStatus::Retired
            })
            .map(|(at, _)| at)
            .collect();
        match matching.as_slice() {
            [one] => *one,
            [] => return Err(unnamed()),
            _ => {
                return Err(codes::input(
                    codes::SCHEMA_INVALID,
                    format!(
                        "The operation `{}` has more than one binding of that mode, and the call does not say which.",
                        operation.name
                    ),
                    "Give `position`, counted from 1 among the operation's bindings.",
                ));
            }
        }
    };
    a2m_engine::BindingPin::of(compiled_target, operation, chosen)
        .map(Some)
        .ok_or_else(unnamed)
}

/// The same, with the digest that makes the trial the run it is (ledger
/// rule 6): the scout's trials name their scout and their place in it, so
/// that each is submitted once and found again by it.
pub(crate) async fn submit_trial_as(
    kernel: &Kernel,
    call: &Call,
    found: &FoundTool,
    input: &Values,
    environment: Environment,
    input_hash: a2m_core::Digest,
    binding: Option<a2m_engine::BindingPin>,
) -> Result<RunId, Failure> {
    submit_trial_kept(
        kernel,
        call,
        found,
        input,
        environment,
        (input_hash, binding),
        RetentionClass::Long,
    )
    .await
}

/// As [`submit_trial_as`], with the class its stored input and run are
/// kept for: a recording's trial keeps them short (audit finding FX-6).
pub(crate) async fn submit_trial_kept(
    kernel: &Kernel,
    call: &Call,
    found: &FoundTool,
    input: &Values,
    environment: Environment,
    (input_hash, binding): (a2m_core::Digest, Option<a2m_engine::BindingPin>),
    retention: RetentionClass,
) -> Result<RunId, Failure> {
    let (name, target, effect) = (
        found.tool.name.clone(),
        found.target.clone(),
        found.effect().0,
    );
    let store = kernel.store()?;
    let principal = &call.caller.principal;
    // A trial of a read on a device holds the device as a run of the
    // published read would (decision 0540).
    let exclusive = crate::runner::named_by_inputs(
        principal.workspace,
        &found.compiled_target,
        &name,
        &environment,
        input,
    )?;
    let stored = store
        .blobs()
        .put(NewBlob {
            workspace: principal.workspace,
            owner: OwnerRef::of(&Identity::Person(principal.principal.id)),
            kind: BlobKind::Input,
            class: retention,
            plain: encode_values(input)?,
        })
        .await?;
    let run = NewRun {
        workspace: principal.workspace,
        principal: principal.principal.id,
        client_label: codes::shown(&call.caller.client),
        tool_name: name.clone(),
        tool_kind: match found.tool.runs {
            ToolRuns::Operation(_) => ToolKind::Operation,
            ToolRuns::Pipeline(_) => ToolKind::Pipeline,
        },
        target: target.clone(),
        target_version: found.compiled_target_hash,
        environment: environment.clone(),
        identity: (principal.principal.kind == PrincipalKind::Person)
            .then_some(Identity::Person(principal.principal.id)),
        effect,
        input_hash,
        input: Some(stored),
        retention,
    };
    let facts = CallerFacts::of(&call.caller, call.decision)
        .with_project(call.project.clone())
        .with_binding(binding.as_ref());
    let kept = run.clone();
    store
        .write(Durability::Synced, move |tx| {
            keep_run_call(tx, &kept, stored, &facts)
        })
        .await?;
    let admitted = kernel
        .sched()?
        .submit(Submission {
            job: JobRequirements {
                kind: JobKind::Try,
                target: run.target.clone(),
                environment,
                modes: Vec::new(),
                os: None,
                acts_as: Some(run.principal),
                session: None,
                session_limits: SessionLimits {
                    reads: 4,
                    writes: 0,
                },
                exclusive,
                max_step: Duration::from_secs(30),
                writes: false,
                verify_after_loss: false,
            },
            run,
            priority: Priority::Interactive,
            health: sched_health(kernel),
            queue_wait: None,
            budgets: Vec::new(),
        })
        .await?;
    let run = match admitted {
        Admitted::New { run, .. } | Admitted::Existing { run } => run,
    };
    Ok(run)
}

/// The compiled target a target's discovery or trial works on: its drafts,
/// compiled as a draft and kept in memory, when the call is made in a project
/// that holds the target; its current published version otherwise.
pub(crate) async fn compiled_target_to_observe(
    kernel: &Kernel,
    call: &Call,
    target: &a2m_core::TargetName,
) -> Result<(a2m_core::Digest, std::sync::Arc<a2m_core::CompiledTarget>), Failure> {
    compiled_target_in(
        kernel,
        call.project_folder().ok().map(std::path::Path::to_path_buf),
        target,
    )
    .await
}

/// As [`compiled_target_to_observe`], for a project folder already checked, or none.
pub(crate) async fn compiled_target_in(
    kernel: &Kernel,
    folder: Option<std::path::PathBuf>,
    target: &a2m_core::TargetName,
) -> Result<(a2m_core::Digest, std::sync::Arc<a2m_core::CompiledTarget>), Failure> {
    if let Some(folder) = folder {
        let named = target.clone();
        let kernel_for = kernel.clone();
        let compiled = super::build::off_thread(move || {
            let target_folder = super::build::target_folder(&folder, &named)?;
            if !target_folder.is_dir() {
                return Ok(None);
            }
            // A draft that holds an open question waits in the holding
            // folder, which is not read (decision 0298).
            super::build::compile_what_can(&kernel_for, target_folder.as_path(), &[])
                .map(|(compiled, _)| Some(compiled))
                .map_err(Failure::from)
        })
        .await?;
        if let Some(compiled) = compiled {
            let compiled_target = std::sync::Arc::new(compiled.compiled_target);
            // A discovery's compiled target lets no asserted read through
            // (decision 0475).
            kernel.keep_draft(
                target,
                compiled.encoded.hash,
                std::sync::Arc::clone(&compiled_target),
                a2m_provider::ConfirmedReads::none(),
            );
            return Ok((compiled.encoded.hash, compiled_target));
        }
    }
    let (compiled_targets, _) = kernel.current_compiled_targets().await?;
    compiled_targets
        .into_iter()
        .find(|(name, _, _)| name == target)
        .map(|(_, hash, compiled_target)| (hash, compiled_target))
        .ok_or_else(|| {
            codes::input(
                codes::NOT_FOUND,
                format!("No target named `{target}` is in the project or published."),
                "Add it with `target.add`, or call `target.list`.",
            )
        })
}

/// The name a discovery run's stored call is kept under.
pub(crate) const DISCOVER_TOOL: &str = "a2m_discover";

/// Keeps the call of a discovery of one surface and submits it as a
/// `Discover` job of a run of its own, in the engine's sandbox. Gives the
/// run. A discovery of the same surface of the same compiled target by the
/// same caller that has not ended is given back, not started again. The
/// focus is handed to the discoverers as data, by the names they read
/// (decision 0492); the kernel reads none of it.
#[allow(
    clippy::too_many_arguments,
    reason = "each is one fact of the stored call, and none belongs with another"
)]
pub(crate) async fn submit_discovery(
    kernel: &Kernel,
    call: &Call,
    target: &a2m_core::TargetName,
    compiled_target_hash: a2m_core::Digest,
    environment: &Environment,
    surface: &a2m_core::SurfaceName,
    files: &std::collections::BTreeMap<String, String>,
    focus: &Values,
) -> Result<RunId, Failure> {
    let store = kernel.store()?;
    let principal = &call.caller.principal;
    let tool = OperationName::new(DISCOVER_TOOL)?;
    let mut input = Values::new()
        .with(
            crate::runner::DISCOVERY_SURFACE,
            a2m_core::Value::Text(surface.to_string()),
        )
        .with(
            crate::runner::DISCOVERY_FOCUS,
            a2m_core::Value::Record(focus.clone()),
        );
    // The files the call hands the discovery are part of its stored call,
    // and so of its input hash: a discovery handed other files is another
    // call (decision 0263). A discovery handed none stores none, as before.
    if !files.is_empty() {
        let mut named = Values::new();
        for (name, path) in files {
            named.insert(name.clone(), a2m_core::Value::Text(path.clone()));
        }
        input.insert(
            crate::runner::DISCOVERY_FILES,
            a2m_core::Value::Record(named),
        );
    }
    let stored = store
        .blobs()
        .put(NewBlob {
            workspace: principal.workspace,
            owner: OwnerRef::of(&Identity::Person(principal.principal.id)),
            kind: BlobKind::Input,
            class: RetentionClass::Long,
            plain: encode_values(&input)?,
        })
        .await?;
    let run = NewRun {
        workspace: principal.workspace,
        principal: principal.principal.id,
        client_label: codes::shown(&call.caller.client),
        tool_name: tool,
        tool_kind: ToolKind::Operation,
        target: target.clone(),
        target_version: compiled_target_hash,
        environment: environment.clone(),
        identity: (principal.principal.kind == PrincipalKind::Person)
            .then_some(Identity::Person(principal.principal.id)),
        effect: EffectClass::Read,
        input_hash: input.digest(),
        input: Some(stored),
        retention: RetentionClass::Long,
    };
    let facts = CallerFacts::of(&call.caller, call.decision).with_project(call.project.clone());
    let kept = run.clone();
    store
        .write(Durability::Synced, move |tx| {
            keep_run_call(tx, &kept, stored, &facts)
        })
        .await?;
    let admitted = kernel
        .sched()?
        .submit(Submission {
            job: JobRequirements {
                kind: JobKind::Discover,
                target: run.target.clone(),
                environment: environment.clone(),
                modes: Vec::new(),
                os: None,
                acts_as: Some(run.principal),
                session: None,
                session_limits: SessionLimits {
                    reads: 4,
                    writes: 0,
                },
                exclusive: Vec::new(),
                max_step: Duration::from_secs(30),
                writes: false,
                verify_after_loss: false,
            },
            run,
            priority: Priority::Interactive,
            health: sched_health(kernel),
            queue_wait: None,
            budgets: Vec::new(),
        })
        .await?;
    let run = match admitted {
        Admitted::New { run, .. } | Admitted::Existing { run } => run,
    };
    // Every caller waits for the discovery before it answers: the door
    // that asked is told of it, to say what it does meanwhile (decision
    // 0549).
    if let Some(tap) = &call.runs {
        tap.tell(run);
    }
    Ok(run)
}

handler!(
    /// `discover.run`: one `Discover` job of its own run for each surface
    /// of the target, or the one named, in the engine's sandbox, where a
    /// discoverer is given only a read-only port and no intent token
    /// exists. What the discoverers find is stored by the run's control as
    /// it is sent; the result counts it by kind.
    discover_run,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        // Each file the call names is checked before anything else, and a
        // file refused starts nothing.
        let files = discovery_files(kernel, &call, call.input.get("files")).await?;
        let (compiled_target_hash, compiled_target) =
            compiled_target_to_observe(kernel, &call, &target).await?;
        let surfaces: Vec<a2m_core::SurfaceName> = compiled_target
            .surfaces
            .iter()
            .map(|surface| surface.name.clone())
            .filter(|name| {
                call.text("surface")
                    .is_none_or(|wanted| name.as_str() == wanted)
            })
            .collect();
        if surfaces.is_empty() {
            return Err(codes::input(
                codes::NOT_FOUND,
                format!("The target `{target}` declares no such surface."),
                "Name a surface the target's files declare, or leave `surface` out.",
            ));
        }
        let environment = compiled_target
            .default_environment()
            .map(|environment| environment.name.clone())
            .ok_or_else(|| {
                codes::input(
                    codes::NOT_FOUND,
                    "The target declares no environment.",
                    "Declare an environment in the target's files.",
                )
            })?;
        let handed = files_by_surface(kernel, &compiled_target, &surfaces, &files, false)?;
        let focus: Values = match call.input.get("focus") {
            Some(given) => serde_json::from_value(given.clone()).map_err(|_| {
                codes::input(
                    codes::SCHEMA_INVALID,
                    "The focus holds a value that cannot be taken.",
                    "Give the focus as a map of the names the surface's discoverers read, such as `paths` with a list of paths for a web surface.",
                )
            })?,
            None => Values::new(),
        };
        let mut runs = Vec::new();
        for (surface, files) in surfaces.iter().zip(&handed) {
            let run = submit_discovery(
                kernel,
                &call,
                &target,
                compiled_target_hash,
                &environment,
                surface,
                files,
                &focus,
            )
            .await?;
            runs.push((surface.clone(), run));
        }
        // Each discovery is waited for to its end, as the scout waits for
        // one (decision 0543): the answer counts what it found.
        let waits = super::scout::discovery_waits(kernel, &compiled_target);
        let mut shown = Vec::new();
        let mut all_ended = true;
        for (surface, run) in runs {
            let wait = waits.get(&surface).copied().unwrap_or(Duration::ZERO);
            let row = kernel.wait_for_rest(run, wait).await?;
            all_ended &= row.state.is_final();
            let mut entry = serde_json::Map::new();
            entry.insert("surface".to_owned(), json!(surface.as_str()));
            entry.insert("run_id".to_owned(), json!(run.to_string()));
            entry.insert("status".to_owned(), json!(row.state.as_str()));
            if let Some((class, code)) = row.failure.as_ref() {
                entry.insert(
                    "failure".to_owned(),
                    json!({"class": class.to_string(), "code": code.to_string()}),
                );
            }
            shown.push(Json::Object(entry));
        }
        let workspace = call.caller.principal.workspace;
        let listed = target.clone();
        let findings = kernel
            .store()?
            .read(move |tx| tx.findings().list(&workspace, &listed))
            .await?;
        let mut by_kind = std::collections::BTreeMap::<String, u64>::new();
        for finding in &findings {
            *by_kind.entry(finding.kind().to_string()).or_default() += 1;
        }
        let output = Output::ok(json!({
            "target": target.as_str(),
            "compiled_target_hash": compiled_target_hash.to_string(),
            "surfaces": shown,
            "findings": findings.len(),
            "by_kind": by_kind,
            "complete": all_ended,
        }))
        .then(Next::new(
            "finding.list",
            json!({"target": target.as_str()}),
            "to read what was found",
        ));
        Ok(output)
    }
);

handler!(
    /// `finding.list`: the stored findings about a target, in the order
    /// they were observed, paged.
    finding_list,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let workspace = call.caller.principal.workspace;
        let listed = target.clone();
        let findings = kernel
            .store()?
            .read(move |tx| tx.findings().list(&workspace, &listed))
            .await?;
        let kind = call.text("kind");
        let chosen: Vec<&a2m_core::Finding> = findings
            .iter()
            .filter(|finding| kind.is_none_or(|kind| finding.kind().as_str() == kind))
            .collect();
        let offset = usize::try_from(call.int("offset").unwrap_or(0)).unwrap_or(0);
        let limit = usize::try_from(call.int("limit").unwrap_or(50)).unwrap_or(50);
        let page: Vec<Json> = chosen
            .iter()
            .skip(offset)
            .take(limit)
            .map(|finding| {
                json!({
                    "id": finding.id().to_string(),
                    "kind": finding.kind().as_str(),
                    "level": finding.level().as_str(),
                    "source": finding.source().as_str(),
                })
            })
            .collect();
        let complete = offset + page.len() >= chosen.len();
        Ok(Output::ok(json!({
            "target": target.as_str(),
            "findings": page,
            "total": chosen.len(),
            "complete": complete,
        })))
    }
);

handler!(
    /// `finding.describe`: one stored finding in full.
    finding_describe,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let id: a2m_core::Digest = call.required("finding")?.parse().map_err(|_| {
            codes::input(
                codes::SCHEMA_INVALID,
                "A finding's identifier is the hexadecimal digest `finding.list` gives.",
                "Pass an identifier from `finding.list`.",
            )
        })?;
        let workspace = call.caller.principal.workspace;
        let named = target.clone();
        let found = kernel
            .store()?
            .read(move |tx| tx.findings().get(&workspace, &named, &id))
            .await?
            .ok_or_else(|| {
                codes::input(
                    codes::NOT_FOUND,
                    format!("The target `{target}` has no finding with that identifier."),
                    "Call `finding.list` for the identifiers.",
                )
            })?;
        let whole = serde_json::to_value(&found).map_err(|_| {
            codes::input(
                codes::SCHEMA_INVALID,
                "The finding could not be written as JSON.",
                "Report this; it is a fault in the engine.",
            )
        })?;
        Ok(Output::ok(
            json!({"target": target.as_str(), "finding": whole}),
        ))
    }
);

handler!(
    /// `unknown.list`: the open questions about a target, as the unknowns
    /// ledger holds them.
    unknown_list,
    |kernel, call| {
        let target = a2m_core::TargetName::new(call.required("target")?)?;
        let workspace = call.caller.principal.workspace;
        let named = target.clone();
        let rows = kernel
            .store()?
            .read(move |tx| tx.findings().unknowns(&workspace, &named))
            .await?;
        let listed: Vec<Json> = rows
            .iter()
            .map(|row| {
                json!({
                    "id": row.id.to_string(),
                    // A question a pack drafted may quote the system's own
                    // words. Stored with the two apart, the pack's sentence
                    // is shown as the product's and only the quoted words
                    // under the mark; stored whole, all of it is the
                    // system's (decisions 0171, 0180, 0193).
                    "question": match a2m_files::StoredQuestion::read(&row.question) {
                        a2m_files::StoredQuestion::Quoting { sentence, words } => {
                            json!({"text": sentence, "quoting": {"untrusted": words}})
                        }
                        a2m_files::StoredQuestion::Whole(text) => json!({"untrusted": text}),
                    },
                    "scope": row.scope,
                    "why_it_matters": row.why_it_matters,
                    "settled_by_what": row.settled_by_what,
                    "status": row.status.to_string(),
                    "opened_at": row.opened_at.as_unix_millis(),
                })
            })
            .collect();
        Ok(Output::ok(
            json!({"target": target.as_str(), "unknowns": listed}),
        ))
    }
);
