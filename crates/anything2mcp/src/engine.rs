//! The engine in this process: the settings, the kernel, the provider
//! registry with every first-party pack of this build, and the in-process
//! runner loop.
//!
//! This is the library facade for a host that embeds the engine, what a
//! one-shot command opens, and what the local engine serves. The order is
//! fixed: settings, the store and
//! the vault ([`Kernel::prepare`]), the provider registry (built from the
//! redactor and logs and traces the first step made), the rest of the kernel
//! ([`Kernel::open`]), and the runner loop.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use a2m_actions::settings::InstallationKeeper;
use a2m_actions::{
    ActionRegistry, Caller, CallerCredential, CloseReason, FrontDoor, Kernel, KernelParts, Paths,
    PersonSurface, Principal, Request, Response, Settings, Sources, StorePlace,
};
use a2m_core::{Digest, Failure, FailureClass, NoSecrets, Secret};
use a2m_local::EngineLock;
use a2m_logs::{Clock, LogLevel, LogsAndTraces, SystemClock};
use a2m_provider::{
    Access, HostServices, ProviderSettings, RegistryBuilder, RootName, Roots, Supervisor,
    SupervisorLimits,
};
use a2m_vault::{
    Binding, BoxFuture as VaultFuture, HostKey, HostKeyEntry, HostKeyRoute, HostKeyStore,
    InstallationName, KeyMaterial, KeyStore, OsKeyStore, OsRandom, PassphraseKeyStore,
    PassphraseRoute, PassphraseSalt, RandomSource, StoreDescription, StoreHealth, StoreStrength,
    Wrapped,
};

use crate::packs;

/// The environment variable that holds the vault's passphrase, when the
/// installation's settings choose the passphrase route. It is read once at
/// start and never shown.
pub const PASSPHRASE_VARIABLE: &str = a2m_actions::PASSPHRASE_VARIABLE;

/// The environment variable that holds the host application's key for the
/// vault, as 64 hexadecimal digits, when the installation's settings choose
/// the host-key route (decision 0536). Read once at start, never shown.
pub const HOST_KEY_VARIABLE: &str = a2m_actions::HOST_KEY_VARIABLE;

/// The warning a client gives when the engine that answers it was started
/// with other settings variables than its own (decision 0192).
pub const SETTINGS_DIFFER: &str = "settings_differ";

/// The settings variables of an environment, `A2M_<GROUP>__<KEY>`: what
/// an engine started with them loads, and what a later client's own are
/// compared with. The passphrase's and the host key's variables are none of
/// them.
#[must_use]
pub fn settings_variables(
    environment: &std::collections::BTreeMap<String, String>,
) -> std::collections::BTreeMap<String, String> {
    environment
        .iter()
        .filter(|(name, _)| {
            name.as_str() != PASSPHRASE_VARIABLE
                && name.as_str() != HOST_KEY_VARIABLE
                && name
                    .strip_prefix("A2M_")
                    .is_some_and(|rest| rest.contains("__"))
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// What a client is told when the engine that answered it was started
/// with other settings variables: each name, never a value; the engine
/// serves with its own, and is not restarted, since it may have runs in
/// hand. `None` when nothing differs, or the engine named none.
#[must_use]
pub fn settings_warning(differing: Option<Vec<String>>) -> Option<String> {
    let names = differing.filter(|names| !names.is_empty())?;
    let listed = names
        .iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "{SETTINGS_DIFFER}: The engine that answered was started with other settings variables than this client has ({listed}); it serves with its own, and this client's are not used. To use them, stop the engine with `anything2mcp engine stop` once no run is in hand, and run the command again."
    ))
}

/// The name of the file, in the data directory, that keeps the salt of the
/// passphrase route. The salt is not a secret.
const SALT_FILE: &str = "vault-salt";

/// The name of the installation's settings file, in the installation's
/// configuration directory.
const INSTALLATION_SETTINGS_FILE: &str = "settings.toml";

/// How many jobs the in-process runner loop holds at once.
const RUNNER_SLOTS: u32 = 4;

/// The roots the host names for the packs, and where each is.
const ROOT_PROJECT: &str = "project";
const ROOT_FILES: &str = "files";
const ROOT_COMMAND_RUNS: &str = "command_runs";
const ROOT_PROFILES: &str = "profiles";

/// What an engine is opened from. [`EngineOptions::of_machine`] fills it for
/// this machine; a test replaces the parts it wants to hold.
pub struct EngineOptions {
    /// The on-disk layout.
    pub paths: Paths,
    /// The project folder, when the command was run inside one.
    pub project: Option<PathBuf>,
    /// The process environment: `A2M_<GROUP>__<KEY>` variables are settings.
    pub environment: BTreeMap<String, String>,
    /// Settings given as flags, as key and written value.
    pub flags: Vec<(String, String)>,
    /// Where the store is kept.
    pub place: StorePlace,
    /// Where the vault's root key is kept. `None` is this machine's own:
    /// the operating system's key store, or the passphrase route when the
    /// installation's settings choose it.
    pub key_store: Option<Arc<dyn KeyStore>>,
    /// Where time comes from.
    pub clock: Arc<dyn Clock>,
    /// Where random bytes come from.
    pub random: Arc<dyn RandomSource>,
    /// The operating-system user the engine runs as.
    pub os_user: String,
    /// How a person is reached.
    pub person: Arc<dyn PersonSurface>,
    /// Who keeps the installation's settings file, when a test says so in
    /// place of the check of the file on disk. Private: only
    /// [`EngineOptions::with_installation_kept_by_an_administrator_for_tests`]
    /// sets it, which no product code calls (decision 0241).
    installation_keeper: Option<InstallationKeeper>,
}

impl std::fmt::Debug for EngineOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineOptions")
            .field("project", &self.project)
            .field("place", &self.place)
            .finish_non_exhaustive()
    }
}

impl EngineOptions {
    /// The options of this machine: the store on disk under `paths`, the
    /// machine's clock and randomness, and its own key store.
    #[must_use]
    pub fn of_machine(
        paths: Paths,
        environment: BTreeMap<String, String>,
        person: Arc<dyn PersonSurface>,
    ) -> Self {
        let os_user = os_user(&environment);
        Self {
            paths,
            project: None,
            environment,
            flags: Vec::new(),
            place: StorePlace::Disk,
            key_store: None,
            clock: Arc::new(SystemClock::new()),
            random: Arc::new(OsRandom),
            os_user,
            person,
            installation_keeper: None,
        }
    }

    /// The same options, with the installation's settings file taken as an
    /// administrator's, whoever may change it on disk: it may then loosen a
    /// protected setting. For a test of the product that stands for an
    /// installation an administrator set up, in a temporary folder the
    /// test's own account owns (decision 0241). The shipped program never
    /// calls it: no file, variable, or flag reaches it, and a test of the
    /// workspace holds that no product source names it but this one.
    #[must_use]
    pub fn with_installation_kept_by_an_administrator_for_tests(mut self) -> Self {
        self.installation_keeper = Some(InstallationKeeper::Administrator);
        self
    }
}

/// The name of the operating-system user, from the environment the process
/// was started with. In one process the caller is the process itself, so
/// the name only labels the one caller there is.
fn os_user(environment: &BTreeMap<String, String>) -> String {
    ["USER", "USERNAME", "LOGNAME"]
        .iter()
        .filter_map(|name| environment.get(*name))
        .find(|value| !value.is_empty())
        .cloned()
        .unwrap_or_else(|| "local".to_owned())
}

/// An open engine: the kernel, and the one caller a process on this
/// machine is.
pub struct Engine {
    kernel: Kernel,
    principal: Principal,
    project: Option<PathBuf>,
    /// Why the runner loop is not running, when it is not.
    runner_problem: Option<Failure>,
    /// The engine lock, held for as long as the kernel is open, when this
    /// engine took it. The local engine's channel holds its own.
    lock: Option<EngineLock>,
    /// The command tree of the kernel's action registry, made at the first
    /// command line run on this engine. The registry does not change while
    /// the kernel is open, so neither does the tree.
    commands: std::sync::OnceLock<crate::cli::Tree>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("kernel", &self.kernel)
            .finish_non_exhaustive()
    }
}

/// The settings sources of a process: the files the paths name, the
/// project's file, the environment, the flags, and the manifest of every
/// first-party pack of this build, whose settings are the schema of its
/// group.
fn sources(options: &EngineOptions) -> Result<Sources, Failure> {
    let mut sources = sources_of(
        &options.paths,
        options.project.as_deref(),
        &options.environment,
    )?;
    for (key, value) in &options.flags {
        sources = sources.with_flag(key, value);
    }
    if let Some(keeper) = &options.installation_keeper {
        sources = sources.with_installation_keeper_for_tests(keeper.clone());
    }
    Ok(sources)
}

/// The same with no flags: the files, the project's file, the
/// environment, and every first-party pack's manifest.
fn sources_of(
    paths: &Paths,
    project: Option<&Path>,
    environment: &BTreeMap<String, String>,
) -> Result<Sources, Failure> {
    let mut sources = Sources::read(paths, project, environment.clone())?;
    for pack in packs::first_party() {
        // A manifest that does not parse is reported by the registry
        // builder, as a named problem of that pack; the settings loader
        // then knows no group for it.
        if let Ok(manifest) = a2m_provider::Manifest::parse(pack.manifest) {
            sources = sources.with_pack(Arc::new(manifest));
        }
    }
    Ok(sources)
}

/// The settings an engine of these paths, this project, and this
/// environment would load: what a client reads before it starts one.
pub(crate) fn settings_of(
    paths: &Paths,
    project: Option<&Path>,
    environment: &BTreeMap<String, String>,
) -> Result<Settings, Failure> {
    load(&sources_of(paths, project, environment)?)
}

/// Loads the settings of a process from its sources.
pub(crate) fn load_settings(options: &EngineOptions) -> Result<Settings, Failure> {
    load(&sources(options)?)
}

/// Loads settings as start-up does, and refuses those that name a pack
/// this build was made without as `pack_not_built` (decision 0509), in
/// place of the unknown key the loader would call a setting of its group.
fn load(sources: &Sources) -> Result<Settings, Failure> {
    match Settings::load(sources) {
        Ok(settings) => {
            packs::check_settings(&settings)?;
            Ok(settings)
        }
        Err(failure) => {
            let (_, problems) = Settings::load_all(sources);
            Err(packs::group_not_built(&problems).unwrap_or(failure))
        }
    }
}

fn root(roots: &mut Roots, name: &str, folder: &Path, make: bool) {
    if make {
        if std::fs::create_dir_all(folder).is_err() {
            return;
        }
        // The engine's own folders are its user's alone. A run folder for
        // a kept script is refused when another account could change it
        // (decision 0250), so a folder made under a permissive default
        // mode is closed here, not left to the default.
        let _ = a2m_local::keep_folder_private(folder);
    }
    if let Ok(name) = RootName::new(name) {
        // A folder that does not exist is left out: a pack that needs the
        // root learns it when it checks a path, with a named failure.
        let _ = roots.add(name, folder, Access::Write);
    }
}

/// The named roots the packs may be given: the project folder of each
/// request, under the names `project` and `files`, and two folders of the
/// data directory the engine owns.
///
/// `project` and `files` stand for `<project>`, the default of
/// `files.allowed_roots`, and are bound to no folder: each run resolves
/// them in the checked project folder of the request that started it
/// (`Roots::add_project`, decision 0193). So an engine that serves every
/// project's requests (`serve`, and one started on demand) resolves a
/// request of project B in B, whichever project started it, and never in
/// the folder it was started in (sections 502 and 224, decisions 0192 and
/// 0194); an engine a command runs inside itself gives each request its
/// own project folder too. A run whose request came with no project folder
/// is refused `input`/`project_folder_missing`, unsent. The engine's own
/// folders are ordinary roots, bound once.
fn roots(paths: &Paths, place: StorePlace) -> Roots {
    let mut roots = Roots::none();
    for name in [ROOT_PROJECT, ROOT_FILES] {
        if let Ok(name) = RootName::new(name) {
            // The names are the host's own and distinct: nothing refuses.
            let _ = roots.add_project(name, Access::Write);
        }
    }
    // A store in memory leaves nothing behind, so the engine's own folders
    // are made only beside a store on disk or when they exist already.
    let make = place == StorePlace::Disk;
    root(
        &mut roots,
        ROOT_COMMAND_RUNS,
        &paths.data.join(ROOT_COMMAND_RUNS),
        make,
    );
    root(&mut roots, ROOT_PROFILES, &paths.profiles, make);
    roots
}

/// A key store that does not answer. The kernel opens degraded over it:
/// reads that need no secret go on, and nothing is sealed or written.
struct NoKeyStore {
    name: String,
    /// The strength of the route that could not be taken: a passphrase
    /// route that failed is not reported as a key store.
    strength: StoreStrength,
    why: Failure,
}

impl KeyStore for NoKeyStore {
    fn describe(&self) -> StoreDescription {
        StoreDescription {
            name: self.name.clone(),
            strength: self.strength,
        }
    }

    fn why_unreachable(&self) -> Option<Failure> {
        Some(self.why.clone())
    }

    fn wrap<'a>(
        &'a self,
        _key: &'a KeyMaterial,
        _bound_to: &'a Binding,
    ) -> VaultFuture<'a, Result<Wrapped, Failure>> {
        Box::pin(async { Err(self.why.clone()) })
    }

    fn unwrap<'a>(
        &'a self,
        _wrapped: &'a Wrapped,
        _bound_to: &'a Binding,
    ) -> VaultFuture<'a, Result<KeyMaterial, Failure>> {
        Box::pin(async { Err(self.why.clone()) })
    }

    fn health(&self) -> VaultFuture<'_, StoreHealth> {
        Box::pin(async { StoreHealth::Unreachable })
    }
}

fn no_key_store(name: &str, why: Failure) -> Arc<dyn KeyStore> {
    no_store_of(name, StoreStrength::OsStore, why)
}

fn no_store_of(name: &str, strength: StoreStrength, why: Failure) -> Arc<dyn KeyStore> {
    Arc::new(NoKeyStore {
        name: name.to_owned(),
        strength,
        why,
    })
}

/// This machine's key store, as the installation's settings choose it.
/// Never fails: a store that cannot be reached is one that does not
/// answer, and the kernel opens degraded and says why.
async fn machine_key_store(settings: &Settings, options: &EngineOptions) -> Arc<dyn KeyStore> {
    if HostKeyRoute::of_backend(settings.text("vault.backend")) == HostKeyRoute::Enabled {
        return host_key_store(settings, options).await;
    }
    // A host key given where the settings choose another route is refused
    // by name, never quietly set aside for a store the host did not mean.
    if options
        .environment
        .get(HOST_KEY_VARIABLE)
        .is_some_and(|value| !value.is_empty())
    {
        return no_store_of(
            "a key given by the host application",
            StoreStrength::HostKey,
            HostKeyStore::not_enabled(),
        );
    }
    // The route the setting chooses; where the build has no key store it
    // is the default (decision 0220).
    if PassphraseRoute::of_backend(settings.text("vault.backend")) == PassphraseRoute::Enabled {
        let name = "a passphrase given at start";
        let no_store = |why: Failure| no_store_of(name, StoreStrength::Passphrase, why);
        let Some(passphrase) = options
            .environment
            .get(PASSPHRASE_VARIABLE)
            .filter(|value| !value.is_empty())
        else {
            return no_store(PassphraseKeyStore::not_given(PASSPHRASE_VARIABLE));
        };
        // The vault makes the salt once, under a lock beside the file, so two
        // commands that start together on a new installation end with one
        // salt and one root (decision 0138).
        let salt = match PassphraseSalt::load_or_create(
            &options.paths.data.join(SALT_FILE),
            options.random.as_ref(),
        )
        .await
        {
            Ok(salt) => salt,
            Err(failure) => return no_store(failure),
        };
        return match PassphraseKeyStore::derive(
            PassphraseRoute::Enabled,
            &Secret::new(passphrase.clone()),
            &salt,
        )
        .await
        {
            Ok(store) => Arc::new(store),
            Err(failure) => no_store(failure),
        };
    }
    let name = "the operating system's key store";
    let installation = match InstallationName::new(installation_name(&options.paths)) {
        Ok(installation) => installation,
        Err(failure) => return no_key_store(name, failure),
    };
    match OsKeyStore::open(&installation).await {
        Ok(store) => Arc::new(store),
        // The failure keeps its class, code, and sentence, and gains the
        // way out a machine with no key store has: the passphrase route,
        // which only the installation's own settings file can choose.
        Err(failure) => no_key_store(
            name,
            Failure::new(
                failure.class(),
                failure.code().clone(),
                failure.message(),
                format!(
                    "Unlock or start the key store. On a machine that has none, write `backend = \"passphrase\"` under `[vault]` in `{}`, and start the engine with the passphrase in the environment variable `{PASSPHRASE_VARIABLE}`.",
                    options
                        .paths
                        .installation_config
                        .join(INSTALLATION_SETTINGS_FILE)
                        .display()
                ),
            ),
        ),
    }
}

/// The host-key route (decision 0536): the key from the keychain entry the
/// settings name, or else from the start pipe, which `serve` put in the
/// environment the engine is opened with. A route that cannot be taken is
/// a store that does not answer, and says why.
async fn host_key_store(settings: &Settings, options: &EngineOptions) -> Arc<dyn KeyStore> {
    let no_store = |why: Failure| {
        no_store_of(
            "a key given by the host application",
            StoreStrength::HostKey,
            why,
        )
    };
    let key = match settings
        .text("vault.host_key_entry")
        .filter(|entry| !entry.is_empty())
    {
        Some(entry) => match HostKeyEntry::parse(entry) {
            Ok(entry) => HostKey::from_keychain(&entry).await,
            Err(failure) => Err(failure),
        },
        None => match options
            .environment
            .get(HOST_KEY_VARIABLE)
            .filter(|value| !value.is_empty())
        {
            Some(digits) => HostKey::from_hex(&Secret::new(digits.as_str())),
            None => Err(HostKeyStore::not_given(HOST_KEY_VARIABLE)),
        },
    };
    match key.and_then(|key| HostKeyStore::derive(HostKeyRoute::Enabled, &key)) {
        Ok(store) => Arc::new(store),
        Err(failure) => no_store(failure),
    }
}

/// The name of this installation's entry in the operating system's key
/// store: one entry for each data directory, so that two installations on
/// one machine, such as a test's home and the person's own, never share a
/// root key, and one that replaces its root leaves the other's alone. The
/// name carries a digest of the data directory's path, as the pipe's name
/// does of the runtime directory's.
fn installation_name(paths: &Paths) -> String {
    let data = std::fs::canonicalize(&paths.data).unwrap_or_else(|_| paths.data.clone());
    let digest = Digest::of(data.to_string_lossy().as_bytes()).to_string();
    format!("local-{}", &digest[..16])
}

/// Takes the engine lock off the async threads, so that no second engine,
/// a `serve` or another command, opens the store while this one runs.
async fn take_lock(paths: &Paths) -> Result<EngineLock, Failure> {
    let paths = paths.clone();
    tokio::task::spawn_blocking(move || EngineLock::take(&paths))
        .await
        .map_err(|_| {
            Failure::new(
                FailureClass::Busy,
                a2m_local::codes::CHANNEL_UNAVAILABLE,
                "The engine lock could not be taken: the task that took it stopped.",
                "Run the command again.",
            )
        })?
}

impl Engine {
    /// Opens the engine in this process and starts its runner loop. With
    /// its store on disk it takes the engine lock first, and holds it until
    /// [`Engine::close`] has closed the kernel: two engines on one store
    /// never run.
    ///
    /// The kernel always opens: a store, a vault, or a pack that cannot be
    /// used is a named reason in `engine.status` and `doctor.run`, never a
    /// failure here.
    ///
    /// # Errors
    ///
    /// `input`/`settings_invalid`, `policy`/`setting_protected`, and
    /// `policy`/`setting_locked` when the settings do not load;
    /// `busy`/`engine_running` when another engine holds the lock of this
    /// data directory; `policy`/`caller_not_verified` when the kernel does
    /// not take this process's user as its caller.
    pub async fn open(options: EngineOptions) -> Result<Self, Failure> {
        let settings = load_settings(&options)?;
        let lock = match options.place {
            StorePlace::Disk => Some(take_lock(&options.paths).await?),
            // A store in memory is this process's alone.
            StorePlace::Memory => None,
        };
        Self::open_loaded(options, settings, lock).await
    }

    /// The same, with the engine lock taken already: a command takes it
    /// while it looks for an engine, so that nothing comes between.
    pub(crate) async fn open_holding(
        options: EngineOptions,
        lock: EngineLock,
    ) -> Result<Self, Failure> {
        let settings = load_settings(&options)?;
        Self::open_loaded(options, settings, Some(lock)).await
    }

    /// Opens the engine with settings that are loaded already. The local
    /// engine reads them first, because its person surface is made from
    /// them, and its channel holds the engine lock.
    pub(crate) async fn open_loaded(
        options: EngineOptions,
        settings: Settings,
        lock: Option<EngineLock>,
    ) -> Result<Self, Failure> {
        // What every HTTP client trusts is set before any pack registers
        // and before anything makes a client (decision 0166).
        crate::trust::install(&settings, options.project.as_deref())?;
        // The engine's own folders are this user's alone, as the runtime
        // folder is: what the store, the vault's salt, the traces, and the
        // profiles hold is sealed, and is not left in folders other
        // accounts may enter (decision 0241). A folder that cannot be
        // closed does not stop the engine; `doctor.run` names it.
        let own = [
            options.paths.data.clone(),
            options.paths.config.clone(),
            options.paths.cache.clone(),
        ];
        let _ = tokio::task::spawn_blocking(move || {
            for folder in &own {
                let _ = a2m_local::keep_folder_private(folder);
            }
        })
        .await;
        let key_store = match &options.key_store {
            Some(key_store) => Arc::clone(key_store),
            None => machine_key_store(&settings, &options).await,
        };
        let roots = roots(&options.paths, options.place);
        let prepared = Kernel::prepare(KernelParts {
            settings,
            paths: options.paths,
            place: options.place,
            key_store,
            clock: options.clock,
            random: options.random,
            os_user: options.os_user.clone(),
        })
        .await;
        let host = prepared.host_services(Supervisor::new(SupervisorLimits::default()), roots);
        let mut builder = RegistryBuilder::new(prepared.settings().provider_settings(), host);
        packs::fill(&mut builder);
        let (registry, problems) = builder.build();
        let kernel = Kernel::open(prepared, registry, problems, options.person).await;
        let principal = match kernel
            .verify_caller(CallerCredential::LocalUser(options.os_user))
            .await
        {
            Ok(principal) => principal,
            // Only a kernel whose store never opened names nobody: it
            // answers its own status, and nothing else, to nobody.
            Err(failure) if *failure.code() == a2m_actions::codes::ENGINE_DEGRADED => {
                kernel.status_only_caller()
            }
            Err(failure) => {
                kernel.close(CloseReason::Asked).await;
                return Err(failure);
            }
        };
        // A kernel that is stopped or degraded runs no job. The reason is
        // kept for the caller who asks, and is in `engine.status` already.
        let runner_problem = kernel.start_runner_loop(RUNNER_SLOTS).await.err();
        Ok(Self {
            kernel,
            principal,
            project: options.project,
            runner_problem,
            lock,
            commands: std::sync::OnceLock::new(),
        })
    }

    /// The command tree of the engine's actions, made once.
    pub(crate) fn command_tree(&self) -> &crate::cli::Tree {
        self.commands
            .get_or_init(|| crate::cli::Tree::of(self.kernel.actions()))
    }

    /// The kernel, for a host that needs more than `dispatch`.
    #[must_use]
    pub const fn kernel(&self) -> &Kernel {
        &self.kernel
    }

    /// The project folder the engine was opened in.
    #[must_use]
    pub fn project(&self) -> Option<&Path> {
        self.project.as_deref()
    }

    /// Why the runner loop is not running, when it is not.
    #[must_use]
    pub const fn runner_problem(&self) -> Option<&Failure> {
        self.runner_problem.as_ref()
    }

    /// The one caller a process on this machine is, through `door`. An
    /// agent says so; a person at a terminal does not.
    #[must_use]
    pub fn caller(&self, door: FrontDoor, is_agent: bool) -> Caller {
        Caller::new(self.principal.clone(), door, is_agent)
    }

    /// A request by this process's caller, in the engine's project folder.
    #[must_use]
    pub fn request(&self, action: &str, input: serde_json::Value, caller: Caller) -> Request {
        let request = Request::new(action, input, caller);
        match &self.project {
            Some(project) => request.in_project(project.clone()),
            None => request,
        }
    }

    /// Carries out one request. Never fails: a refusal is a response.
    pub async fn dispatch(&self, request: Request) -> Response {
        self.kernel.dispatch(request).await
    }

    /// Closes the engine: the runner loop stops, sessions are saved, the
    /// store is closed, and then the engine lock, if this engine took it,
    /// is let go.
    pub async fn close(self) {
        self.close_because(CloseReason::Asked).await;
    }

    /// The same, with the reason the audit log is to hold.
    pub(crate) async fn close_because(self, why: CloseReason) {
        self.kernel.close(why).await;
        // Only once the kernel has closed may another engine open the store.
        drop(self.lock);
    }
}

/// The action registry of this build, without opening a store: the
/// kernel's actions and those of every first-party pack. The command tree
/// is built from it before any engine is opened, so that help and a
/// malformed command cost nothing and touch nothing.
///
/// # Errors
///
/// `input`/`action_registry_invalid`, as [`ActionRegistry::build`] answers.
pub fn action_registry() -> Result<ActionRegistry, Failure> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::new());
    let host = HostServices {
        supervisor: Supervisor::new(SupervisorLimits::default()),
        roots: Roots::none(),
        redact: Arc::new(NoSecrets),
        logs_and_traces: LogsAndTraces::in_memory(LogLevel::Error, Arc::new(NoSecrets), clock),
    };
    let mut builder = RegistryBuilder::new(ProviderSettings::default(), host);
    packs::fill(&mut builder);
    let (registry, _problems) = builder.build();
    ActionRegistry::build(&registry)
}
