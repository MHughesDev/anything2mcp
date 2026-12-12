//! The provider contract for Anything2MCP: the one doorway between the
//! kernel and everything that knows a kind of system.
//!
//! It holds the manifest and its checks ([`Manifest`]), the registry that
//! packs fill ([`RegistryBuilder`], [`Registry`]), the extension points a
//! pack implements ([`Pack`], [`Driver`], [`Discoverer`], [`Describer`],
//! [`ProviderAction`], and, from the crates below, `AuthProvider`,
//! `SourceReader`, and the compiler's registration traits), the handle
//! through which alone the engine reaches a driver ([`DriverHandle`]), file
//! access for packs ([`Roots`], [`CheckedPath`]), and the supervisor that
//! starts and stops every outside process ([`Supervisor`],
//! [`ScopedSupervisor`]), and the closed shape of a body that packs read and
//! check ([`shape`]). It knows no kind of system itself.
//!
//! Every async method of every trait here returns a [`BoxFuture`], so that
//! each trait can be used as a trait object; an implementation writes
//! `Box::pin(async move { ... })`.
//!
//! Not built yet: the plug-in host and protocol, the framed link with its
//! launch handshake, ownership records in the store, and the check of a
//! plug-in's signature. A plug-in is listed as present and not enabled.
//!
//! The crates this one may depend on are set by the layering table in
//! `docs/reference/technical-reference.md`: layers 1 to 4.

mod action;
mod capture;
pub mod codes;
mod compare;
pub mod decompiler;
mod discover;
mod driver;
mod entry_point;
mod manifest;
mod name;
mod pack;
mod path;
mod place;
mod reach;
mod registry;
mod repair;
mod replay;
pub mod shape;
mod supervisor;

/// The boxed future every async trait method of this crate returns. It is
/// the same type as `a2m-auth`'s and the vault's.
pub use a2m_auth::BoxFuture;

pub use action::{ActionContext, ProviderAction};
pub use capture::{
    CAPTURE_PLACEHOLDER, CaptureHandle, CaptureSource, CapturedRequest, CapturedTraffic, Capturing,
    FIELD_KINDS, LONGEST_CAPTURED_WORD, LONGEST_HEX_RUN, MOST_CAPTURED_DIGITS, TrafficCapture,
    is_captured_word, kept_by_structure, take_capture,
};
pub use compare::{Compared, Comparison, ComparisonKey, KeyRule, KeySegment, compare_findings};
pub use discover::{
    CAPTURE_END_GRACE, CaptureEnd, CaptureStop, DescribeForm, Describer, Description, Discoverer,
    DiscovererHandle, DiscoveryReport, DiscoveryScope, FindingSink, SandboxPort,
    SurfaceDescription,
};
pub use driver::{
    Authority, Capture, ChoiceReason, ConfirmedReads, Deadline, Destinations, Driver, DriverHandle,
    DriverHealth, Observed, OtherRecords, Posture, PrepareContext, Prepared, PrincipalChain,
    ProviderChoice, ReadOnlyPort, RecordedElsewhere, Sent, StepFailure, StepInput, StepOutcome,
    SurfaceRef, recorded_digest,
};
pub use entry_point::{ENTRY_POINT_GROUP, EntryPointSearch, PythonProvider, find_python_providers};
pub use manifest::{
    ActionDecl, Bounds, CONTRACT, DiscovererDecl, DraftingRuleDecl, DrivenBy, Effects,
    EvidenceDecl, Exclusive, FailureCodeDecl, FileKindDecl, FindingKindDecl, KindOf, LintRuleDecl,
    MANIFEST_FILE_NAME, MANIFEST_FORMAT, Manifest, ModeDecl, ModeDefaults, NetworkEffect,
    PREPARE_CEILING, Points, ProgramDecl, ProviderKind, ProviderSection, ReadDecl, Requirement,
    RunSection, SettingDecl, SettingScope, SettingType, SurfaceKindDecl,
};
pub use name::{ActionName, DiscovererName, ProviderName, RootName, SubsystemKind};
pub use pack::{CompilerRegistrations, Pack, PackContext, Registrar};
pub use path::{
    Access, CheckedPath, CheckedPaths, EntryKind, FileIdentity, FolderHandle, Removal, Roots,
    Temporary, resolved_path,
};
pub use place::{MachineState, NetworkPlace, Placed};
pub use reach::{GatewayName, PlacedInReach, Reach, ReachEntry};
pub use registry::{
    ComponentState, FoundManifest, HostServices, ProviderListing, ProviderSettings,
    RefusedProvider, Registry, RegistryBuilder, RegistryProblem, SurfaceKindEntry, component_state,
    current_platform,
};
pub use repair::{RepairAsk, RepairFile, RepairProposal, RepairProposer};
pub use replay::{Recorded, RecordedAnswer, Replay, answer_name, answers_to};
pub use supervisor::{
    Cleanup, ConnFailure, EnvAllowlist, Exit, Finished, ForeignLink, ForeignPipe,
    InterpreterRefused, LaunchSpec, Leftover, LinkKind, OneShot, OwnCode, OwnCodeForm, OwnCodeKind,
    PROCESS_MARK_VARIABLE, ProgramRef, ProgramRefused, ProgramRole, ProgramTrust, Ran,
    ScopedSupervisor, SubsystemId, SubsystemListing, Supervisor, SupervisorLimits, check_program,
    interpreter_form, is_engine_variable, is_shell_or_interpreter, reads_its_line_as_code,
    redirects_loading, runs_its_own_code,
};
