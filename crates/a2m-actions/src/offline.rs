//! A target's offline tests, run through the engine against a replay of
//! their fixtures' recorded answers (decisions 0177 and 0180).
//!
//! Each test names a tool of the draft compiled target, an input, a fixture
//! folder, and the result it must give. The tool runs through the engine with
//! every binding handed a [`Replay`] of the fixture in place of its
//! provider's driver, under a control plane of its own that holds nothing
//! beyond the test: no session is asked for, no person is asked, and nothing
//! of the test reaches the installation's store.
//!
//! A test of a read runs in the sandbox's posture, and its control plane
//! stores nothing at all. A test of a write runs as a run of a ledger of its
//! own: a store made by [`StoreConfig::throwaway`], in memory, gone when the
//! test ends, with the same ledger code and the same nine rules as the
//! installation's. Its intent is recorded before the save, its read-back is
//! compared, and its one clearance, [`WriteClearance::OfflineTest`], is one
//! that store alone takes. The control plane's rule allows exactly the
//! test's tool, and nothing else; the save and the read-back are answered
//! by the replay. What the engine sent to each committing step is compared
//! with the request the fixture recorded.
//!
//! What a test proves: the binding's steps, as the pack lowered them, turn
//! the recorded answers into the tool's result, and a write sends the
//! request the fixture recorded and verifies its read-back. What it cannot
//! prove: that the system still answers as recorded, or accepts the save.

use std::sync::{Arc, Mutex, PoisonError};

use a2m_auth::{ExpirySign, SessionLease};
use a2m_core::{
    CompiledTarget, CompiledTest, Digest, EffectClass, Epoch, Failure, FailureClass, Identity,
    PrincipalId, RunId, RunState, TestKind, ToolRuns, Value, Values, WorkspaceId,
};
use a2m_engine::{
    BindingPin, BoxFuture, Clearance, Conditions, ControlPort, Engine, EngineEvent, Evidence,
    GuardQuestion, JobKind, JobOutcome, JobSpec, LeaseClock, Parallelism, Preview, SessionWant,
    ToolRef,
};
use a2m_ledger::{
    Acted, ActedToken, BlobRef, Durability, EventKind, Fence, IntentToken, LockHeld, NewBlob,
    NewRun, Opened, ReadBack, Reconciled, RecordIntent, RecordRef, RetentionClass, Settled, Store,
    StoreConfig, ToolKind, WriteClearance,
};
use a2m_logs::CaptureLevel;
use a2m_provider::{CheckedPath, EntryKind, Recorded, RecordedAnswer, Replay};
use a2m_vault::{OwnerRef, Vault};
use serde_json::{Value as Json, json};

use crate::codes;

/// The largest file of a fixture that is read.
const FIXTURE_FILE_BYTES: u64 = 1024 * 1024;

/// The largest source file of a fixture that is read: a fixture's recorded
/// file is at most 16 MiB (`a2m-files`, `file_too_large`).
const FIXTURE_SOURCE_BYTES: u64 = 16 * 1024 * 1024;

/// The most files a fixture folder may hold; a folder with more is not
/// used (audit finding A-2).
const FIXTURE_FILES_MOST: usize = 256;

/// The most bytes all the files of one fixture folder may hold together.
const FIXTURE_BYTES_MOST: u64 = 64 * 1024 * 1024;

/// The suffix of a file that records what a committing step was sent.
pub(crate) const REQUEST_SUFFIX: &str = ".request.json";

/// The names `expect` may use for the run itself, where the result holds
/// no field of that name: its end state, how many records were verified or
/// found unchanged, the code of the failure it stopped with, and how many
/// saves were sent.
const RUN_FACTS: [&str; 4] = ["state", "records_verified", "failure", "sent"];

/// The fact a test of a write names to say that it expects nothing to be
/// sent: `expect: {sent: 0}`. Such a test proves the path on which the
/// record already holds the intended values; it passes when nothing was
/// sent, and by itself it does not satisfy the publish gate for the write
/// (decision 0196).
const SENT: &str = "sent";

/// What a passing test of a write proved: that its save was sent, as its
/// fixture recorded, or that nothing was sent, as it expects.
pub(crate) const PATH_SENDS: &str = "sends";
/// See [`PATH_SENDS`].
pub(crate) const PATH_NOTHING_SENT: &str = "nothing_sent";

/// Marks a value that came from a fixture, which may have been recorded
/// from a system, as data a reader must not take for the product's words
/// (audit finding A-5), as the scout's report marks the system's.
fn untrusted(value: impl Into<Json>) -> Json {
    json!({"untrusted": value.into()})
}

/// How one offline test ended.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TestOutcome {
    /// `passed`, `failed`, or `not_run`.
    pub(crate) state: &'static str,
    /// What the result shows of it.
    pub(crate) detail: Json,
}

impl Fixture {
    /// A fixture held in memory: recorded answers and the files a step or
    /// a source reads, as `fixture.record` makes one before it writes
    /// anything.
    pub(crate) fn recorded(answers: Vec<RecordedAnswer>) -> Self {
        Self {
            answers,
            requests: Vec::new(),
            files: Vec::new(),
            held: Vec::new(),
        }
    }
}

impl TestOutcome {
    fn failed(detail: Json) -> Self {
        Self {
            state: "failed",
            detail,
        }
    }
}

/// What an offline test of a write runs in: the installation's vault, to
/// seal the test's own evidence in its own store, and who asked.
#[derive(Clone)]
pub(crate) struct OfflineWorld {
    /// The workspace the test runs for.
    pub(crate) workspace: WorkspaceId,
    /// The caller, as the throwaway run's principal.
    pub(crate) principal: PrincipalId,
    /// The vault, joined to each throwaway store; `None` when it is not
    /// open, and then a write's test cannot run.
    pub(crate) vault: Option<Arc<Vault>>,
}

/// A fixture folder, read: its recorded answers, the requests its
/// committing steps must be sent, and the folder, for a source a test
/// names.
pub(crate) struct Fixture {
    answers: Vec<RecordedAnswer>,
    requests: Vec<(String, Json)>,
    /// Files of another kind: a file a step or a source reads.
    files: Vec<String>,
    /// Every file of the folder that was read, by name, with its bytes:
    /// read once, and what the test runs on. The gate holds each to the
    /// digest the compiled target names (audit finding AC-3), and a source a
    /// test names is taken from here, never read again.
    pub(crate) held: Vec<(String, Vec<u8>)>,
}

/// The ledger of one offline test of a write: a throwaway store and the run
/// it holds.
struct OfflineLedger {
    store: Store,
    fence: Fence,
    owner: OwnerRef,
}

/// The control plane of one offline test: the compiled target, the result,
/// and, for a write, the test's own ledger. Everything else that would store,
/// lease, or clear something is refused.
struct OfflineControl {
    compiled_target: Arc<CompiledTarget>,
    tool: a2m_core::OperationName,
    workspace: WorkspaceId,
    result: Mutex<Option<Values>>,
    ledger: Option<OfflineLedger>,
}

fn nothing_kept(what: &str) -> Failure {
    Failure::new(
        FailureClass::Policy,
        codes::OFFLINE_WRITES_NOTHING,
        format!("An offline test {what}: it holds no ledger but its own, and reaches no system."),
        "Nothing to do; an offline test runs only its own tool against its fixture.",
    )
}

impl OfflineControl {
    fn ledger(&self, what: &str) -> Result<&OfflineLedger, Failure> {
        self.ledger.as_ref().ok_or_else(|| nothing_kept(what))
    }
}

impl ControlPort for OfflineControl {
    fn compiled_target<'a>(
        &'a self,
        _hash: &'a Digest,
    ) -> BoxFuture<'a, Result<Arc<CompiledTarget>, Failure>> {
        Box::pin(async move { Ok(Arc::clone(&self.compiled_target)) })
    }

    fn decide<'a>(&'a self, question: &'a GuardQuestion) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            // The test's one rule: its own tool, and a write only where the
            // test holds a ledger of its own.
            if question.tool != self.tool {
                return Err(nothing_kept("may run only the tool it tests"));
            }
            if question.writes && self.ledger.is_none() {
                return Err(nothing_kept("may not write"));
            }
            Ok(())
        })
    }

    fn session_lease<'a>(
        &'a self,
        _want: &'a SessionWant,
    ) -> BoxFuture<'a, Result<SessionLease, Failure>> {
        Box::pin(async move { Err(nothing_kept("uses no session")) })
    }

    fn report_expiry<'a>(
        &'a self,
        _lease: &'a SessionLease,
        _sign: ExpirySign,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }

    fn rate<'a>(
        &'a self,
        _surface: &'a a2m_core::SurfaceName,
        want: u32,
    ) -> BoxFuture<'a, Result<u32, Failure>> {
        Box::pin(async move { Ok(want.max(1)) })
    }

    fn store_preview<'a>(&'a self, preview: &'a Preview) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("stores no preview")?;
            let (fence, preview) = (ledger.fence, preview.clone());
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    let mut ledger = tx.ledger();
                    ledger.plan_records(&fence, &preview.records)?;
                    ledger.store_diff(&fence, preview.diff, Some(preview.diff_blob))
                })
                .await
        })
    }

    fn approval<'a>(&'a self, _diff: &'a Digest) -> BoxFuture<'a, Result<Clearance, Failure>> {
        Box::pin(async move {
            let Some(ledger) = &self.ledger else {
                return Ok(Clearance::Waits);
            };
            // The test's own clearance, which only its throwaway store
            // takes: the save it clears is answered by the replay.
            let fence = ledger.fence;
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    tx.ledger()
                        .begin_writes(&fence, WriteClearance::OfflineTest)
                })
                .await?;
            Ok(Clearance::Cleared)
        })
    }

    fn lock<'a>(&'a self, record: RecordRef) -> BoxFuture<'a, Result<LockHeld, Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("locks no record")?;
            let fence = ledger.fence;
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    tx.ledger().take_lock(&fence, record)
                })
                .await
        })
    }

    fn intend<'a>(
        &'a self,
        intents: Vec<RecordIntent>,
    ) -> BoxFuture<'a, Result<Vec<IntentToken>, Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("records no intent")?;
            ledger.store.store_intents(&ledger.fence, intents).await
        })
    }

    fn acted<'a>(
        &'a self,
        token: IntentToken,
        acted: Acted,
    ) -> BoxFuture<'a, Result<ActedToken, Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("sends no write")?;
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    tx.ledger().mark_acted(token, acted)
                })
                .await
        })
    }

    fn verified<'a>(
        &'a self,
        token: &'a ActedToken,
        read_back: ReadBack,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("verifies no write")?;
            ledger.store.store_verified(token, read_back).await
        })
    }

    fn acknowledged<'a>(
        &'a self,
        token: &'a ActedToken,
        evidence: Option<BlobRef>,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("ends no record")?;
            let evidence = evidence.ok_or_else(|| {
                Failure::new(
                    FailureClass::Busy,
                    a2m_engine::codes::ACKNOWLEDGEMENT_NOT_KEPT,
                    "The recorded answer could not be kept, so the record cannot end on it.",
                    "Run the test again.",
                )
            })?;
            ledger.store.store_acknowledged(token, evidence).await
        })
    }

    fn failed<'a>(
        &'a self,
        record: RecordRef,
        why: &'a Failure,
        evidence: Option<BlobRef>,
    ) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            let Some(ledger) = &self.ledger else {
                return Ok(());
            };
            let (fence, why) = (ledger.fence, why.clone());
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    tx.ledger().mark_failed(&fence, record, &why, evidence)
                })
                .await
        })
    }

    fn settle<'a>(
        &'a self,
        record: RecordRef,
        seen: Reconciled,
    ) -> BoxFuture<'a, Result<Settled, Failure>> {
        Box::pin(async move {
            let ledger = self.ledger("settles no record")?;
            let fence = ledger.fence;
            ledger
                .store
                .write(Durability::Synced, move |tx| {
                    tx.ledger().settle(&fence, record, seen)
                })
                .await
        })
    }

    fn send<'a>(&'a self, event: EngineEvent) -> BoxFuture<'a, Result<(), Failure>> {
        Box::pin(async move {
            match event {
                EngineEvent::Result { values, .. } => {
                    *self.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(values);
                    Ok(())
                }
                EngineEvent::Moved(to) => {
                    let Some(ledger) = &self.ledger else {
                        return Ok(());
                    };
                    let fence = ledger.fence;
                    ledger
                        .store
                        .write(Durability::Synced, move |tx| {
                            let mut ledger = tx.ledger();
                            if ledger.run(fence.run)?.state == to {
                                return Ok(());
                            }
                            ledger.set_state(&fence, to, None)
                        })
                        .await
                }
                EngineEvent::BeforeCommit { record, outputs } => {
                    let ledger = self.ledger("keeps nothing for a save")?;
                    let fence = ledger.fence;
                    let payload = json!({
                        "before_commit": true,
                        "step": record.step_seq,
                        "record": record.record_seq,
                    });
                    ledger
                        .store
                        .write(Durability::Synced, move |tx| {
                            tx.ledger()
                                .append_event(&fence, EventKind::Need, &payload, Some(outputs))
                                .map(|_| ())
                        })
                        .await
                }
                _ => Ok(()),
            }
        })
    }

    fn evidence<'a>(&'a self, blob: Evidence) -> BoxFuture<'a, Result<BlobRef, Failure>> {
        Box::pin(async move {
            match &self.ledger {
                // Kept in the test's own store, which goes with the test.
                Some(ledger) => {
                    ledger
                        .store
                        .blobs()
                        .put(NewBlob {
                            workspace: self.workspace,
                            owner: ledger.owner.clone(),
                            kind: blob.kind,
                            class: blob.class,
                            plain: blob.bytes,
                        })
                        .await
                }
                // Named by its digest, and kept nowhere: a read's test's
                // evidence is what its result says.
                None => Ok(BlobRef::from_digest(Digest::of(&blob.bytes))),
            }
        })
    }
}

/// Reads one answer file's items: an object of values, `null`, or a list of
/// those.
fn answer_items(file: &str, json: Json) -> Result<Vec<Recorded>, Json> {
    let wrong = |why: &str| json!({"file": untrusted(file), "problem": why});
    let items = match json {
        Json::Array(items) => items,
        one => vec![one],
    };
    items
        .into_iter()
        .map(|item| match item {
            Json::Null => Ok(Recorded::Absent),
            Json::Object(_) => serde_json::from_value::<Values>(item)
                .map(Recorded::Done)
                .map_err(|_| {
                    wrong("an answer holds a value that cannot be taken: write an exact number as text")
                }),
            _ => Err(wrong("an answer is neither an object of values nor `null`")),
        })
        .collect()
}

/// The fixture of a folder, or what is wrong with it.
///
/// A fixture folder holds `fixture.yaml`, which says `scrubbed: true`, and
/// one file per step it answers, named after what the step refers to: the
/// entry of the pack's file, such as a call or an endpoint, or, for a step
/// that refers to none, its kind. The file is `<name>.json`: an object of
/// the values the step observed, or `null` for a record that is absent,
/// which answers every step of that name; or a list of those, given in
/// order to the steps of that name, each once. A committing
/// step also has `<name>.request.json`: the values it must be sent, an
/// object, or a list of objects in the order the steps are sent. Any other
/// file is one a step or a source reads.
pub(crate) fn read_fixture(folder: CheckedPath) -> Result<Fixture, Json> {
    let wrong = |file: &str, why: &str| json!({"file": untrusted(file), "problem": why});
    if !folder.is_dir() {
        return Err(wrong("", "the fixture folder is not there"));
    }
    let marker = folder
        .join("fixture.yaml")
        .and_then(|file| file.read(FIXTURE_FILE_BYTES))
        .map_err(|_| wrong("fixture.yaml", "the folder has no readable `fixture.yaml`"))?;
    let marker = String::from_utf8_lossy(&marker).into_owned();
    if !marker
        .lines()
        .any(|line| line.trim().replace(' ', "") == "scrubbed:true")
    {
        return Err(wrong(
            "fixture.yaml",
            "it does not say `scrubbed: true`, so the fixture is not used",
        ));
    }
    let (entries, _) = folder
        .list()
        .map_err(|_| wrong("", "the fixture folder cannot be listed"))?;
    if entries.len() > FIXTURE_FILES_MOST {
        return Err(wrong(
            "",
            &format!(
                "the fixture folder holds more than {FIXTURE_FILES_MOST} entries, so it is not used"
            ),
        ));
    }
    let mut fixture = Fixture {
        answers: Vec::new(),
        requests: Vec::new(),
        files: Vec::new(),
        held: vec![("fixture.yaml".to_owned(), marker.as_bytes().to_vec())],
    };
    let mut total = u64::try_from(marker.len()).unwrap_or(u64::MAX);
    for entry in entries {
        let file = entry
            .relative()
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_owned();
        // A name that starts with a dot is passed over, as the compiler's
        // loader passes over it: nothing it did not digest is used.
        if file == "fixture.yaml"
            || file.starts_with('.')
            || !matches!(entry.entry_kind(), Ok(EntryKind::File))
        {
            continue;
        }
        let Some(stem) = file.strip_suffix(".json").map(str::to_owned) else {
            // Another kind of recording: a file a step or a source reads,
            // not an answer a step gives. Read once here, and held.
            let bytes = entry
                .read(FIXTURE_SOURCE_BYTES)
                .map_err(|_| wrong(&file, "the file cannot be read"))?;
            total = total.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
            if total > FIXTURE_BYTES_MOST {
                return Err(wrong(
                    "",
                    "the fixture folder's files are larger than 64 MiB together, so it is not used",
                ));
            }
            fixture.held.push((file.clone(), bytes));
            fixture.files.push(file);
            continue;
        };
        let bytes = entry
            .read(FIXTURE_FILE_BYTES)
            .map_err(|_| wrong(&file, "the file cannot be read"))?;
        total = total.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        if total > FIXTURE_BYTES_MOST {
            return Err(wrong(
                "",
                "the fixture folder's files are larger than 64 MiB together, so it is not used",
            ));
        }
        fixture.held.push((file.clone(), bytes.clone()));
        let json: Json =
            serde_json::from_slice(&bytes).map_err(|_| wrong(&file, "the file is not JSON"))?;
        if let Some(name) = file.strip_suffix(REQUEST_SUFFIX) {
            let items = match json {
                Json::Array(items) => items,
                one => vec![one],
            };
            for item in items {
                if !item.is_object() {
                    return Err(wrong(
                        &file,
                        "a recorded request is not an object of values",
                    ));
                }
                fixture.requests.push((name.to_owned(), item));
            }
            continue;
        }
        // One value answers every step of its name; a list answers them in
        // order, each once.
        let repeats = !json.is_array();
        for answer in answer_items(&file, json)? {
            fixture.answers.push(RecordedAnswer {
                name: stem.clone(),
                args: None,
                answer,
                repeats,
            });
        }
    }
    Ok(fixture)
}

/// Whether a result value is the expected one: the same JSON, or the same
/// text, or the same exact number.
fn same(expected: &Json, got: &Json) -> bool {
    if expected == got {
        return true;
    }
    let text = |value: &Json| match value {
        Json::String(text) => Some(text.clone()),
        Json::Number(number) => Some(number.to_string()),
        Json::Bool(flag) => Some(flag.to_string()),
        _ => None,
    };
    match (text(expected), text(got)) {
        (Some(expected), Some(got)) if expected == got => true,
        (Some(expected), Some(got)) => {
            match (
                expected.parse::<a2m_core::Decimal>(),
                got.parse::<a2m_core::Decimal>(),
            ) {
                (Ok(expected), Ok(got)) => expected == got,
                _ => false,
            }
        }
        _ => false,
    }
}

/// Every difference between what a test expects and what it got: the
/// result's field of that name, or, where the result holds none, the run's
/// own fact of that name ([`RUN_FACTS`]).
fn differences(expected: &Json, got: &Json, facts: &Json) -> Vec<Json> {
    let Json::Object(wanted) = expected else {
        return vec![json!({"field": "", "expected": expected, "got": untrusted(got.clone())})];
    };
    wanted
        .iter()
        .filter_map(|(field, value)| {
            let found = got.get(field.as_str()).or_else(|| {
                RUN_FACTS
                    .contains(&field.as_str())
                    .then(|| facts.get(field.as_str()))
                    .flatten()
            });
            (!found.is_some_and(|found| same(value, found)))
                .then(|| json!({"field": field, "expected": value, "got": untrusted(found.cloned().unwrap_or(Json::Null))}))
        })
        .collect()
}

/// Every difference between the requests the fixture recorded and what the
/// engine sent, step by step in order: a request sent with no recorded
/// one, a recorded one never sent, and each field that differs.
fn request_differences(recorded: &[(String, Json)], sent: &[(String, Values)]) -> Vec<Json> {
    let mut found = Vec::new();
    let mut names: Vec<&str> = recorded
        .iter()
        .map(|(name, _)| name.as_str())
        .chain(sent.iter().map(|(name, _)| name.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    for name in names {
        let wanted: Vec<&Json> = recorded
            .iter()
            .filter(|(of, _)| of == name)
            .map(|(_, request)| request)
            .collect();
        let given: Vec<Json> = sent
            .iter()
            .filter(|(of, _)| of == name)
            .map(|(_, args)| crate::render::plain_values(args))
            .collect();
        for at in 0..wanted.len().max(given.len()) {
            match (wanted.get(at), given.get(at)) {
                (Some(wanted), Some(given)) => {
                    let mut fields: Vec<&String> = wanted
                        .as_object()
                        .into_iter()
                        .flat_map(|object| object.keys())
                        .chain(given.as_object().into_iter().flat_map(|object| object.keys()))
                        .collect();
                    fields.sort_unstable();
                    fields.dedup();
                    for field in fields {
                        let (expected, got) = (wanted.get(field), given.get(field));
                        let equal = match (expected, got) {
                            (Some(expected), Some(got)) => same(expected, got),
                            _ => false,
                        };
                        if !equal {
                            found.push(json!({
                                "step": name, "sent": at + 1, "field": field,
                                "expected": untrusted(expected.cloned().unwrap_or(Json::Null)),
                                "got": untrusted(got.cloned().unwrap_or(Json::Null)),
                            }));
                        }
                    }
                }
                (Some(wanted), None) => found.push(json!({
                    "step": name, "sent": at + 1, "expected": untrusted((*wanted).clone()), "got": null,
                    "problem": "the fixture records a request the engine never sent",
                })),
                (None, Some(given)) => found.push(json!({
                    "step": name, "sent": at + 1, "expected": null, "got": untrusted(given.clone()),
                    "problem": format!("the fixture records no request for this save: add `{name}{REQUEST_SUFFIX}`"),
                })),
                (None, None) => {}
            }
        }
    }
    found
}

/// Whether the tool a test runs writes.
fn writes(compiled_target: &CompiledTarget, test: &CompiledTest) -> bool {
    let Some(tool) = compiled_target.tools.get(test.tool.get()) else {
        return false;
    };
    let effect = match tool.runs {
        ToolRuns::Operation(index) => compiled_target.operation(index).map(|found| found.effect),
        ToolRuns::Pipeline(index) => compiled_target.pipeline(index).map(|found| found.effect),
    };
    effect.is_none_or(|effect| effect != EffectClass::Read)
}

/// The bytes of a pipeline's source, as a job carries them.
type SourceBytes = Arc<Vec<u8>>;

/// The source a test of a pipeline gives, read from its fixture folder, and
/// the inputs to call with. A pipeline with a source names the file as the
/// input `source`: a name inside the fixture folder, read through the
/// checked paths, so that no test reads a file outside its target.
fn source_of(
    compiled_target: &CompiledTarget,
    test: &CompiledTest,
    fixture: &Fixture,
) -> Result<(Values, Option<SourceBytes>), Json> {
    let pipeline_source = compiled_target
        .tools
        .get(test.tool.get())
        .and_then(|tool| match tool.runs {
            ToolRuns::Pipeline(index) => compiled_target.pipeline(index),
            ToolRuns::Operation(_) => None,
        })
        .is_some_and(|pipeline| pipeline.source.is_some());
    if !pipeline_source {
        return Ok((test.inputs.clone(), None));
    }
    // The input keeps the file's name, as a call's does; the bytes are the
    // job's source.
    let inputs = test.inputs.clone();
    let Some(Value::Text(name)) = test.inputs.get("source").cloned() else {
        return Err(json!({
            "problem": "The pipeline reads a source, and the test names none: give `source` in its inputs, the name of a file in its fixture folder."
        }));
    };
    let bytes = fixture
        .held
        .iter()
        .find(|(file, _)| *file == name && !file.ends_with(".json") && file != "fixture.yaml")
        .map(|(_, bytes)| bytes.clone())
        .ok_or_else(|| {
            json!({
                "file": untrusted(name.clone()),
                "problem": "the source is not a file of the fixture folder",
            })
        })?;
    Ok((inputs, Some(Arc::new(bytes))))
}

/// Opens the throwaway ledger of one test of a write, and the run it holds.
async fn open_ledger(
    compiled_target: &CompiledTarget,
    compiled_target_hash: Digest,
    test: &CompiledTest,
    tool: &a2m_core::CompiledTool,
    world: &OfflineWorld,
) -> Result<OfflineLedger, Failure> {
    let vault = world.vault.clone().ok_or_else(|| {
        codes::busy(
            codes::ENGINE_DEGRADED,
            "The vault is not open, so an offline test of a write cannot keep its own evidence.",
            "Call `doctor.run` for the fix.",
        )
    })?;
    let store = Store::open(StoreConfig::throwaway()).await?;
    store.attach(vault).await?;
    let environment = compiled_target
        .default_environment()
        .map(|environment| environment.name.clone())
        .ok_or_else(|| {
            codes::input(
                codes::SCHEMA_INVALID,
                "The compiled target's default environment is not in the compiled target.",
                "Declare a default environment in `target.yaml`.",
            )
        })?;
    let effect = match tool.runs {
        ToolRuns::Operation(index) => compiled_target.operation(index).map(|found| found.effect),
        ToolRuns::Pipeline(index) => compiled_target.pipeline(index).map(|found| found.effect),
    }
    .unwrap_or(EffectClass::Irreversible);
    let new = NewRun {
        workspace: world.workspace,
        principal: world.principal,
        client_label: "offline test".to_owned(),
        tool_name: tool.name.clone(),
        tool_kind: match tool.runs {
            ToolRuns::Operation(_) => ToolKind::Operation,
            ToolRuns::Pipeline(_) => ToolKind::Pipeline,
        },
        target: compiled_target.header.target.clone(),
        target_version: compiled_target_hash,
        environment,
        identity: None,
        effect,
        input_hash: test.inputs.digest(),
        input: None,
        retention: RetentionClass::Short,
    };
    let fence = store
        .write(Durability::Synced, move |tx| {
            let mut ledger = tx.ledger();
            let Opened::New(opened) = ledger.open_run(new)? else {
                return Err(nothing_kept("found a run in a store it had just opened"));
            };
            ledger.new_epoch(opened.run)
        })
        .await?;
    Ok(OfflineLedger {
        store,
        fence,
        owner: OwnerRef::of(&Identity::Person(world.principal)),
    })
}

/// What the run itself shows, for `expect` to name: its end state, its
/// records verified or found unchanged, and the code it stopped with.
async fn run_facts(outcome: &JobOutcome, ledger: Option<&OfflineLedger>, sent: usize) -> Json {
    let state = match outcome {
        JobOutcome::Settled { .. } | JobOutcome::Left(_) | JobOutcome::LeaseEnding => None,
        other => other.run_state(),
    };
    let mut facts = json!({
        "state": state.map(|state| state.to_string()),
        "failure": outcome.failure().map(|failure| failure.code().to_string()),
        "sent": sent,
    });
    if let Some(ledger) = ledger {
        let run = ledger.fence.run;
        if let Ok(tally) = ledger.store.read(move |tx| tx.ledger().tally(run)).await {
            facts["records_verified"] = json!(tally.verified + tally.unchanged);
            facts["records"] = json!({
                "verified": tally.verified,
                "unchanged": tally.unchanged,
                "acknowledged": tally.acknowledged,
                "open": tally.open,
            });
        }
    }
    facts
}

/// Runs one offline test of the draft compiled target through the engine,
/// with its fixture as [`read_fixture`] read it.
pub(crate) async fn run_test(
    engine: &Engine,
    compiled_target: &Arc<CompiledTarget>,
    compiled_target_hash: Digest,
    world: &OfflineWorld,
    tested: (&CompiledTest, Option<BindingPin>),
    fixture: Option<Result<Fixture, Json>>,
) -> TestOutcome {
    run_test_with_result(
        engine,
        compiled_target,
        compiled_target_hash,
        world,
        tested,
        fixture,
    )
    .await
    .0
}

/// As [`run_test`], with the tool's result against the fixture, as plain
/// JSON: what `fixture.record` writes as a recorded test's expectation.
pub(crate) async fn run_test_with_result(
    engine: &Engine,
    compiled_target: &Arc<CompiledTarget>,
    compiled_target_hash: Digest,
    world: &OfflineWorld,
    tested: (&CompiledTest, Option<BindingPin>),
    fixture: Option<Result<Fixture, Json>>,
) -> (TestOutcome, Json) {
    let outcome = run_one(
        engine,
        compiled_target,
        compiled_target_hash,
        world,
        tested,
        fixture,
    )
    .await;
    (outcome.0, outcome.1.unwrap_or(Json::Null))
}

async fn run_one(
    engine: &Engine,
    compiled_target: &Arc<CompiledTarget>,
    compiled_target_hash: Digest,
    world: &OfflineWorld,
    tested: (&CompiledTest, Option<BindingPin>),
    fixture: Option<Result<Fixture, Json>>,
) -> (TestOutcome, Option<Json>) {
    let shown = tested.1.as_ref().map(BindingPin::to_json);
    let outcome = run_body(
        engine,
        compiled_target,
        compiled_target_hash,
        world,
        tested,
        fixture,
    )
    .await;
    // Every outcome names the binding that ran, and the digest of what it
    // does: evidence names its binding (audit finding AC-6).
    let (mut outcome, got) = match outcome {
        Ok((outcome, got)) => (outcome, Some(got)),
        Err(outcome) => (outcome, None),
    };
    if let (Some(shown), Json::Object(detail)) = (shown, &mut outcome.detail) {
        detail.insert("binding".to_owned(), shown);
    }
    (outcome, got)
}

/// What a test of an operation is promoted on, where a `binding.promote`
/// asks: the binding being promoted, which a test that names no binding
/// then runs, because once promoted it is the operation's first verified
/// binding and would act live.
#[derive(Debug, Clone)]
pub(crate) struct Promoting {
    pub(crate) operation: a2m_core::OperationName,
    pub(crate) position: usize,
}

/// The binding a test runs: the one its file names (`named`, the place
/// `a2m_files::Compiled::test_bindings` holds), else the one being
/// promoted, else the one that would act live (`default_binding`). `None`
/// for a test of a pipeline, whose operations are chosen for as live, and
/// where the operation has no binding that may run.
pub(crate) fn test_pin(
    compiled_target: &CompiledTarget,
    test: &CompiledTest,
    named: Option<usize>,
    promoting: Option<&Promoting>,
) -> Option<BindingPin> {
    let tool = compiled_target.tools.get(test.tool.get())?;
    let ToolRuns::Operation(index) = tool.runs else {
        return None;
    };
    let operation = compiled_target.operation(index)?;
    let position = named
        .or_else(|| {
            promoting
                .filter(|promoting| promoting.operation == operation.name)
                .map(|promoting| promoting.position)
        })
        .or_else(|| a2m_engine::default_binding(operation))?;
    BindingPin::of(compiled_target, operation, position)
}

async fn run_body(
    engine: &Engine,
    compiled_target: &Arc<CompiledTarget>,
    compiled_target_hash: Digest,
    world: &OfflineWorld,
    (test, binding): (&CompiledTest, Option<BindingPin>),
    fixture: Option<Result<Fixture, Json>>,
) -> Result<(TestOutcome, Json), TestOutcome> {
    let Some(tool) = compiled_target.tools.get(test.tool.get()) else {
        return Err(TestOutcome::failed(
            json!({"reason": "The test names a tool the compiled target does not hold."}),
        ));
    };
    if test.kind != TestKind::Offline {
        return Err(TestOutcome {
            state: "not_run",
            detail: json!({"reason": "A live test runs against a test record of a system, and is not run here."}),
        });
    }
    let fixture = match fixture {
        Some(Ok(fixture)) => fixture,
        Some(Err(wrong)) => {
            return Err(TestOutcome::failed(
                json!({"reason": "The fixture cannot be used.", "fixture_problem": wrong}),
            ));
        }
        None => {
            return Err(TestOutcome::failed(
                json!({"reason": "The offline test names no fixture."}),
            ));
        }
    };
    let (input, source) = match source_of(compiled_target, test, &fixture) {
        Ok(found) => found,
        Err(wrong) => {
            return Err(TestOutcome::failed(
                json!({"reason": "The test's source cannot be used.", "fixture_problem": wrong}),
            ));
        }
    };
    let write = writes(compiled_target, test);
    let expected = test.expect.decode::<Json>().unwrap_or(Json::Null);
    // A test of a write proves its save only against a recorded request
    // (decision 0196): without one it is not run, unless it says that it
    // expects nothing to be sent.
    let nothing_sent = expected.get(SENT).and_then(Json::as_u64) == Some(0);
    if write && !nothing_sent && fixture.requests.is_empty() {
        return Err(TestOutcome {
            state: "not_run",
            detail: json!({
                "reason": format!("A test of a write must record what its save is sent: add `<step>{REQUEST_SUFFIX}` to its fixture, or, for a test that expects the record to hold the intended values already, write `sent: 0` in its `expect`."),
            }),
        });
    }
    let ledger = if write {
        match open_ledger(compiled_target, compiled_target_hash, test, tool, world).await {
            Ok(ledger) => Some(ledger),
            Err(failure) => {
                return Err(TestOutcome::failed(json!({
                    "reason": "The test's own ledger could not be opened.",
                    "failure": {"class": failure.class().to_string(), "code": failure.code().to_string(), "message": failure.message()},
                })));
            }
        }
    } else {
        None
    };
    let replay = Replay::new(fixture.answers.clone());
    let (run, epoch) = match &ledger {
        Some(ledger) => (ledger.fence.run, ledger.fence.epoch),
        None => {
            // A made-up run of the test's own: it is stored nowhere.
            let mut id = [0_u8; 16];
            id.copy_from_slice(&Digest::of(test.name.as_bytes()).as_bytes()[..16]);
            (RunId::from_bytes(id), Epoch::new(1))
        }
    };
    let control = OfflineControl {
        compiled_target: Arc::clone(compiled_target),
        tool: tool.name.clone(),
        workspace: world.workspace,
        result: Mutex::new(None),
        ledger,
    };
    let job = JobSpec {
        run,
        workspace: world.workspace,
        attempt: 1,
        epoch,
        // A read in the sandbox's posture, where a committing step is
        // refused by the handle; a write as a run of its own ledger.
        kind: if write {
            JobKind::Execute
        } else {
            JobKind::Try
        },
        compiled_target: compiled_target_hash,
        tool: ToolRef::Tool(tool.name.clone()),
        environment: None,
        identity: None,
        // An offline test reaches no system, so it hands none a chain.
        chain: None,
        input,
        source,
        snapshot: None,
        conditions: Conditions::default(),
        pin: None,
        binding,
        parallelism: Parallelism::default(),
        lease: LeaseClock::unbounded(),
        capture: CaptureLevel::Minimal,
    };
    let outcome = engine
        .run_offline(&job, &control, Arc::clone(&replay))
        .await;
    let asked = replay.asked();
    let sent = replay.sent();
    let facts = run_facts(&outcome, control.ledger.as_ref(), sent.len()).await;
    let got = control
        .result
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .map(|values| crate::render::plain_values(&values))
        .unwrap_or_else(|| json!({}));
    // A test that names no state expects the run to complete.
    let expects_state = expected.get("state").is_some() && got.get("state").is_none();
    let completed = matches!(
        outcome,
        JobOutcome::Finished {
            state: RunState::Completed,
            ..
        }
    );
    let mut detail = json!({"steps": asked});
    if let Some(records) = facts.get("records") {
        detail["records"] = records.clone();
    }
    if let Some(failure) = outcome.failure() {
        detail["failure"] = json!({
            "class": failure.class().to_string(),
            "code": failure.code().to_string(),
            "message": failure.message(),
        });
    }
    if !completed && !expects_state {
        detail["reason"] = json!("The tool did not complete against its fixture.");
        if !fixture.files.is_empty() {
            detail["not_answers"] = untrusted(fixture.files.clone());
        }
        return Err(TestOutcome::failed(detail));
    }
    let differs = differences(&expected, &got, &facts);
    if write {
        detail["path"] = json!(if nothing_sent {
            PATH_NOTHING_SENT
        } else {
            PATH_SENDS
        });
        let requests = request_differences(&fixture.requests, &sent);
        if !requests.is_empty() {
            detail["reason"] =
                json!("The engine did not send the save the request the fixture recorded.");
            detail["request_differences"] = json!(requests);
            if !differs.is_empty() {
                detail["differences"] = json!(differs);
            }
            return Ok((TestOutcome::failed(detail), got));
        }
    }
    if differs.is_empty() {
        Ok((
            TestOutcome {
                state: "passed",
                detail,
            },
            got,
        ))
    } else {
        detail["reason"] = json!("The result is not the one the test states.");
        detail["differences"] = json!(differs);
        Ok((TestOutcome::failed(detail), got))
    }
}

/// The publish gates the documents name (spec section 403), each with
/// whether this build runs it. Only the schema and lint gate and the
/// offline replay are built; a publish is refused unless both pass, and
/// the evidence and the person's page say of every other gate that it did
/// not run (decision 0180).
pub(crate) const GATES: [(&str, bool); 12] = [
    ("schema_and_lint", true),
    ("offline_replay", true),
    ("contract", false),
    ("determinism", false),
    ("binding_equivalence", false),
    ("write_round_trip", false),
    ("idempotency", false),
    ("resume", false),
    ("fault_injection", false),
    ("performance", false),
    ("agent_usability", false),
    ("human_review", false),
];

/// The digest of a fixture folder as the gate read it: every file by name,
/// in name order, with its bytes. `fixture.record` writes it in the ledger
/// when it records the folder, and the publish review looks the folder's
/// current digest up there (decision 0311), so the digest is of the bytes
/// the tests ran on.
pub(crate) fn fixture_digest(held: &[(String, Vec<u8>)]) -> Digest {
    let mut files: Vec<&(String, Vec<u8>)> = held.iter().collect();
    files.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hasher = a2m_core::FieldHasher::new();
    hasher.field("purpose", b"anything2mcp fixture folder 1");
    for (name, bytes) in files {
        hasher.field("name", name.as_bytes());
        hasher.field("bytes", bytes);
    }
    hasher.finish()
}

/// The state of each of the twelve publish gates, in the order the
/// documents name them: `passed` or `failed` for one this build runs, and
/// `not built` for one it does not. This is the one table of gates; no
/// other place lists them (decision 0311).
pub(crate) fn gate_table(ran: &Json) -> Vec<(&'static str, &'static str)> {
    GATES
        .iter()
        .map(|(name, built)| {
            let state = if *built {
                let found = ran
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|gate| gate["gate"] == *name)
                    .and_then(|gate| gate["state"].as_str());
                if found == Some("passed") {
                    "passed"
                } else {
                    "failed"
                }
            } else {
                "not built"
            };
            (*name, state)
        })
        .collect()
}

/// The gates of [`GATES`] this build does not run.
pub(crate) fn gates_not_built() -> Vec<&'static str> {
    GATES
        .iter()
        .filter(|(_, built)| !built)
        .map(|(name, _)| *name)
        .collect()
}

/// What running the publish gates on a target's drafts found.
pub(crate) struct GateRun {
    /// Each gate that ran, with what it found, in the form `test.run`
    /// returns.
    pub(crate) gates: Json,
    /// Whether every gate that ran passed, and every offline test ran and
    /// passed.
    pub(crate) passed: bool,
    /// The offline tests that did not pass, each with its state and what
    /// to do about it.
    pub(crate) missing: Vec<Json>,
    /// The compiled target the gates ran on, and the digest of every file of
    /// the target it was compiled from, fixtures included: the bytes tested.
    pub(crate) compiled_target: Digest,
    /// See `compiled_target`.
    pub(crate) sources: Digest,
    /// Each fixture folder the tests name, by the path the compiled target
    /// gives it, with the digest of the bytes the gate read there; `None` for
    /// a folder that could not be read.
    pub(crate) fixtures: Vec<(String, Option<Digest>)>,
}

impl GateRun {
    /// The evidence a published version keeps: each gate that ran with its
    /// result, and each the documents name that did not run.
    pub(crate) fn evidence(&self) -> Json {
        json!({
            "gates": self.gates,
            "not_run": gates_not_built(),
            "table": self.table_json(),
            "passed": self.passed,
            "plan": self.compiled_target.to_string(),
            "sources": self.sources.to_string(),
        })
    }

    /// The one table of gates, each as `passed`, `failed`, or `not built`.
    pub(crate) fn table(&self) -> Vec<(&'static str, &'static str)> {
        gate_table(&self.gates)
    }

    fn table_json(&self) -> Json {
        Json::Array(
            self.table()
                .into_iter()
                .map(|(gate, state)| json!({"gate": gate, "state": state}))
                .collect(),
        )
    }

    /// One line per gate, for the page a person decides a publish on.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for gate in self.gates.as_array().into_iter().flatten() {
            let name = gate["gate"].as_str().unwrap_or_default();
            let state = gate["state"].as_str().unwrap_or_default();
            let line = match gate["tests"].as_array() {
                Some(tests) => {
                    // A live test is excused, and said to be (audit finding
                    // AC-4): it is not counted among the offline tests.
                    let offline: Vec<&Json> = tests
                        .iter()
                        .filter(|test| test["kind"] == "offline")
                        .collect();
                    let passed = offline
                        .iter()
                        .filter(|test| test["state"] == "passed")
                        .count();
                    let live = tests.len() - offline.len();
                    let mut line = format!(
                        "Gate {name}: {state}, {passed} of {} offline tests passed.",
                        offline.len()
                    );
                    if live > 0 {
                        line.push_str(&format!(
                            " {live} live tests did not run: the write round trip they belong to is not built, and the gate excuses them."
                        ));
                    }
                    line
                }
                None => format!("Gate {name}: {state}."),
            };
            lines.push(line);
        }
        lines.push(format!(
            "The gates, each as passed, failed, or not built: {}.",
            self.table()
                .iter()
                .map(|(gate, state)| format!("{gate} {state}"))
                .collect::<Vec<_>>()
                .join("; ")
        ));
        lines
    }

    /// The refusal of a publish whose gates did not pass, naming each test
    /// that is missing or did not pass.
    pub(crate) fn refusal(&self, target: &a2m_core::TargetName) -> Failure {
        let names: Vec<String> = self
            .missing
            .iter()
            .map(|test| {
                let state = test["state"].as_str().unwrap_or_default();
                match test["test"].as_str().filter(|name| !name.is_empty()) {
                    Some(name) => format!("{name} ({state})"),
                    None => match test["binding"]["mode"].as_str() {
                        Some(mode) => format!(
                            "{} binding {} `{mode}` ({state})",
                            test["tool"].as_str().unwrap_or_default(),
                            test["binding"]["position"]
                        ),
                        None => format!("{} ({state})", test["tool"].as_str().unwrap_or_default()),
                    },
                }
            })
            .collect();
        codes::input(
            codes::PUBLISH_GATES_NOT_PASSED,
            format!(
                "The target `{target}` is not published: a version is published only when its offline tests have run and passed, and these did not: {}.",
                names.join(", ")
            ),
            format!(
                "Call `test.run` with the target `{target}` to see what each test found, correct the test, its fixture, or the binding, and publish again."
            ),
        )
    }
}

/// The operations a publish compile refused for having no offline test
/// (`kernel.operation_without_test`), by file, each with its two ways on:
/// a test, or the draft removed (decision 0189).
pub(crate) fn without_test(
    target: &a2m_core::TargetName,
    problems: &a2m_files::Diagnostics,
) -> Vec<Json> {
    problems
        .iter()
        .filter(|problem| problem.code.as_str() == a2m_files::codes::OPERATION_WITHOUT_TEST)
        .map(|problem| {
            json!({
                "file": problem.at.file.as_str(),
                "state": "no_test",
                "next": [
                    {"action": "test.run", "input": {"target": target.as_str()}, "when": "after an offline test and its fixture are written"},
                    {"action": "draft.delete", "input": {"target": target.as_str(), "file": problem.at.file.as_str()}, "when": "when the operation is not wanted"},
                ],
            })
        })
        .collect()
}

/// The refusal of a publish whose drafts do not compile for publishing.
/// Where an operation has no offline test, it names the operations and
/// both ways on, `test.run` and `draft.delete`; the gate stays whole, and
/// no operation is published without a passing test.
pub(crate) fn publish_refusal(
    target: &a2m_core::TargetName,
    problems: a2m_files::Diagnostics,
) -> Failure {
    let untested = without_test(target, &problems);
    if untested.is_empty() {
        return Failure::from(problems);
    }
    let files: Vec<&str> = untested
        .iter()
        .filter_map(|entry| entry["file"].as_str())
        .collect();
    codes::input(
        codes::PUBLISH_GATES_NOT_PASSED,
        format!(
            "The target `{target}` is not published: every operation needs a passing offline test, and these have none: {}.",
            files.join(", ")
        ),
        format!(
            "For each, write an offline test with a fixture and run `test.run` with the target `{target}`, or remove the draft with `draft.delete`; then publish again."
        ),
    )
}

/// A test's fixture folder by name, with the fixture read from it.
type HeldFixture<'a> = (Option<&'a str>, &'a Option<Result<Fixture, Json>>);

/// Whether every byte the tests are about to run on is the byte of the
/// compiled target: the load made after the fixtures were read gives the
/// digest the compiled target names for the target's files, and each file a
/// fixture holds has, read as the compiler reads it, the digest that load
/// found for it (audit finding AC-3).
fn tested_as_compiled(
    held: &[HeldFixture<'_>],
    loaded: &a2m_files::Sources,
    sources: Digest,
    set: &a2m_files::CompilerSet,
) -> bool {
    loaded.digest == sources
        && held.iter().all(|(name, fixture)| {
            let (Some(name), Some(Ok(fixture))) = (name, fixture) else {
                return true;
            };
            fixture.held.iter().all(|(file, bytes)| {
                let path = format!("{name}/{file}");
                let Ok(relative) = a2m_files::RelPath::new(&path) else {
                    return false;
                };
                let digest = a2m_files::SourceFile::read(relative, bytes, set)
                    .map(|read| read.digest)
                    .ok();
                digest.is_some() && loaded.file(&path).map(|file| file.digest) == digest
            })
        })
}

/// The folder of one fixture, `fixtures/<name>` inside the target's
/// folder, reached part by part: each part must be a folder itself, never a
/// link, so that no fixture is read from another target's folder or from
/// the project's inputs (audit finding A-2).
pub(crate) fn fixture_folder(target: &CheckedPath, fixture: &str) -> Result<CheckedPath, Json> {
    let wrong = |problem: String| json!({"folder": untrusted(fixture), "problem": problem});
    let mut at = target.clone();
    for part in fixture.split('/') {
        at = at
            .join(part)
            .map_err(|failure| wrong(failure.message().to_owned()))?;
        match at.entry_kind() {
            Ok(EntryKind::Folder) => {}
            Ok(EntryKind::Absent) => {
                return Err(wrong("the fixture folder is not there".to_owned()));
            }
            Ok(_) => {
                return Err(wrong(
                    "a part of the fixture's path is a link or not a folder, so it is not used"
                        .to_owned(),
                ));
            }
            Err(failure) => return Err(wrong(failure.message().to_owned())),
        }
    }
    Ok(at)
}

/// What the gate lacks for each binding that may act once the version is
/// published (audit finding AC-6): every `verified` binding, and the one a
/// `binding.promote` is making so, needs a passing offline test that ran
/// that binding, and, for an operation that writes, one whose save was sent
/// through it and compared. Where no binding of a write may act yet, a
/// passing test of any binding that sent the save is asked for, as before
/// (decision 0196). Each lack is named by its tool and its binding.
fn untested_bindings(
    compiled_target: &CompiledTarget,
    results: &[Json],
    missing: &[Json],
    promoting: Option<&Promoting>,
    target: &a2m_core::TargetName,
    file_modes: &std::collections::BTreeMap<String, Vec<String>>,
) -> Vec<Json> {
    let mut lacks = Vec::new();
    let next = json!({"action": "test.run", "input": {"target": target.as_str()}});
    for tool in &compiled_target.tools {
        let ToolRuns::Operation(index) = tool.runs else {
            continue;
        };
        let Some(operation) = compiled_target.operation(index) else {
            continue;
        };
        let name = tool.name.as_str();
        let tested = |position: Option<usize>, sends: bool| {
            results.iter().any(|test| {
                test["tool"] == name
                    && test["kind"] == "offline"
                    && test["state"] == "passed"
                    && (!sends || test["path"] == PATH_SENDS)
                    && position.is_none_or(|position| {
                        test["binding"]["position"].as_u64() == u64::try_from(position + 1).ok()
                    })
            })
        };
        let any_test = results
            .iter()
            .any(|test| test["tool"] == name && test["kind"] == "offline");
        let already = missing.iter().any(|test| test["tool"] == name);
        if !any_test || already {
            continue;
        }
        let writes = operation.effect != EffectClass::Read;
        let acting: Vec<usize> = operation
            .bindings
            .iter()
            .enumerate()
            .filter(|(position, binding)| {
                binding.status == a2m_core::BindingStatus::Verified
                    || promoting.is_some_and(|promoting| {
                        promoting.operation == operation.name && promoting.position == *position
                    })
            })
            .map(|(position, _)| position)
            .collect();
        if acting.is_empty() {
            if writes && !tested(None, true) {
                lacks.push(json!({
                    "test": "",
                    "tool": name,
                    "state": "no_save_sent",
                    "reason": format!("No passing offline test of this write sends its save: each expects nothing to be sent. Add a test whose fixture records the save's request in `<step>{REQUEST_SUFFIX}`."),
                    "next": next,
                }));
            }
            continue;
        }
        let compiled_modes: Vec<&str> = operation
            .bindings
            .iter()
            .map(|binding| binding.mode.as_str())
            .collect();
        for position in acting {
            let Some(pin) = BindingPin::of(compiled_target, operation, position) else {
                continue;
            };
            // What a person is told to write counts the bindings as the
            // operation's file lists them (package 4.6).
            let shown = file_modes
                .get(name)
                .and_then(|modes| crate::places::file_place(&compiled_modes, modes, position))
                .unwrap_or(position)
                + 1;
            let (state, reason) = if !tested(Some(position), false) {
                (
                    "binding_untested",
                    format!(
                        "No passing offline test ran the binding {shown} (`{}`) of this operation, which may act once published. Add a test that names it with `binding: {{mode: {}, position: {shown}}}`, or that names no binding when it is the operation's first verified one.",
                        pin.mode, pin.mode,
                    ),
                )
            } else if writes && !tested(Some(position), true) {
                (
                    "no_save_sent",
                    format!(
                        "No passing offline test sent this write's save through the binding {shown} (`{}`) and compared it. Add a test of that binding whose fixture records the save's request in `<step>{REQUEST_SUFFIX}`.",
                        pin.mode
                    ),
                )
            } else {
                continue;
            };
            lacks.push(json!({
                "test": "",
                "tool": name,
                "binding": pin.to_json(),
                "state": state,
                "reason": reason,
                "next": next,
            }));
        }
    }
    lacks
}

/// Runs the publish gates this build has on a compiled target: the schema
/// and lint gate, which compiling for publishing passed, and every offline
/// test of the compiled target against its fixture.
///
/// # Errors
///
/// The store's and the engine's failures; `busy`/`engine_degraded` when
/// the tests were interrupted.
pub(crate) async fn run_gates(
    kernel: &crate::kernel::Kernel,
    project_folder: std::path::PathBuf,
    target: &a2m_core::TargetName,
    compiled: &a2m_files::Compiled,
    world: OfflineWorld,
    promoting: Option<Promoting>,
) -> Result<GateRun, Failure> {
    let sources = compiled.compiled_target.header.sources;
    use crate::handlers::build::{off_thread, problems_json, target_folder};
    let compiled_target = Arc::new(compiled.compiled_target.clone());
    let (named, tests) = (target.clone(), compiled_target.tests.clone());
    let compiled_tools: Vec<String> = compiled_target
        .tools
        .iter()
        .map(|tool| tool.name.as_str().to_owned())
        .collect();
    let checker = kernel.clone();
    // Every fixture is read once, off the engine's threads, and held: the
    // tests run on the bytes read here. The compiler names a fixture by
    // its folder inside the target's, `fixtures/<name>`. Then the target's
    // files are loaded once more, after that read: every byte a test runs
    // on must be the byte the load found, and the load's digest of every
    // file the digest the compiled target names (audit finding AC-3), so a
    // file changed between the compile and the tests is never published
    // under evidence it did not earn.
    let (fixtures, tied, file_modes) = off_thread(move || {
        let folder = target_folder(&project_folder, &named)?;
        let fixtures: Vec<_> = tests
            .iter()
            .map(|test| {
                test.fixture
                    .as_deref()
                    .map(|fixture| fixture_folder(&folder, fixture).and_then(read_fixture))
            })
            .collect();
        let set = checker.providers().compiler_set();
        let loaded = a2m_files::load(&a2m_files::TargetRoot::new(folder.as_path()), set).ok();
        let held: Vec<_> = tests
            .iter()
            .map(|test| test.fixture.as_deref())
            .zip(&fixtures)
            .collect();
        // Each operation's bindings, in the order its file lists them.
        let file_modes: std::collections::BTreeMap<String, Vec<String>> = loaded
            .as_ref()
            .map(|loaded| {
                compiled_tools
                    .iter()
                    .filter_map(|name| {
                        crate::places::file_modes(loaded, name).map(|modes| (name.clone(), modes))
                    })
                    .collect()
            })
            .unwrap_or_default();
        // A publish of some tools compiled only their files (decision
        // 0457): the files loaded are taken the same way before their
        // digest is held to the one compiled.
        let loaded = loaded.and_then(|loaded| {
            if loaded.digest == sources {
                return Some(loaded);
            }
            crate::handlers::build::chosen_sources(loaded, &compiled_tools).ok()
        });
        let tied = loaded.is_some_and(|loaded| tested_as_compiled(&held, &loaded, sources, set));
        Ok((fixtures, tied, file_modes))
    })
    .await?;
    if !tied {
        return Err(codes::stale(
            codes::DRAFTS_CHANGED,
            "The target's files changed while its offline tests were read, so the bytes tested are not the bytes compiled. Nothing was published.",
            "Make no change to the target while it is published, and ask again.",
        ));
    }
    // The digest of each fixture folder as read, before the tests take the
    // bytes.
    let mut read_digests: Vec<(String, Option<Digest>)> = Vec::new();
    for (test, fixture) in compiled_target.tests.iter().zip(&fixtures) {
        let Some(folder) = &test.fixture else {
            continue;
        };
        if read_digests.iter().any(|(held, _)| held == folder) {
            continue;
        }
        let digest = fixture
            .as_ref()
            .and_then(|read| read.as_ref().ok())
            .map(|read| fixture_digest(&read.held));
        read_digests.push((folder.clone(), digest));
    }
    let engine = kernel.engine().await?;
    // The engine's future is not `Send`: a driver's prepared state is held
    // across its waits. So the tests run on a thread of their own, driven
    // by this same runtime and tied to it, as the runner loop runs a job:
    // the runtime's end stops them at their next wait (decision 0546).
    let (runs_compiled_target, hash) = (Arc::clone(&compiled_target), compiled.encoded.hash);
    // Each test runs the binding it is evidence for (audit finding AC-6).
    let pins: Vec<Option<BindingPin>> = compiled_target
        .tests
        .iter()
        .enumerate()
        .map(|(at, test)| {
            let named = compiled.test_bindings.get(at).copied().flatten();
            test_pin(&compiled_target, test, named, promoting.as_ref())
        })
        .collect();
    let outcomes = crate::runner::on_a_thread_of_its_own(move || async move {
        {
            let mut outcomes = Vec::new();
            for ((test, fixture), pin) in runs_compiled_target.tests.iter().zip(fixtures).zip(pins)
            {
                outcomes.push(
                    run_test(
                        &engine,
                        &runs_compiled_target,
                        hash,
                        &world,
                        (test, pin),
                        fixture,
                    )
                    .await,
                );
            }
            outcomes
        }
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| {
        codes::busy(
            codes::ENGINE_DEGRADED,
            "The offline tests were interrupted.",
            "Call `test.run` again.",
        )
    })?;
    let mut results = Vec::new();
    let mut missing = Vec::new();
    for (test, outcome) in compiled_target.tests.iter().zip(outcomes) {
        let tool = compiled_target
            .tools
            .get(test.tool.get())
            .map(|tool| tool.name.to_string())
            .unwrap_or_default();
        let mut shown = json!({
            "test": test.name,
            "tool": tool,
            "kind": test.kind.to_string(),
            "fixture": test.fixture,
            "state": outcome.state,
        });
        if let (Json::Object(shown), Json::Object(detail)) = (&mut shown, outcome.detail) {
            shown.extend(detail);
        }
        // A live test belongs to the write round trip, which is not built:
        // the gate excuses it. Every offline test must have run and
        // passed.
        if test.kind == TestKind::Offline && shown["state"] != "passed" {
            missing.push(json!({
                "test": test.name,
                "tool": tool,
                "state": shown["state"],
                "next": {"action": "test.run", "input": {"target": target.as_str()}},
            }));
        }
        results.push(shown);
    }
    missing.extend(untested_bindings(
        &compiled_target,
        &results,
        &missing,
        promoting.as_ref(),
        target,
        &file_modes,
    ));
    let offline: Vec<&Json> = results
        .iter()
        .filter(|test| test["kind"] == "offline")
        .collect();
    let replay_state = if offline.iter().any(|test| test["state"] == "failed") {
        "failed"
    } else if offline.iter().all(|test| test["state"] == "passed") && missing.is_empty() {
        "passed"
    } else {
        "incomplete"
    };
    Ok(GateRun {
        gates: json!([
            {"gate": "schema_and_lint", "state": "passed", "problems": problems_json(&compiled.warnings)},
            {"gate": "offline_replay", "state": replay_state, "tests": results},
        ]),
        compiled_target: compiled.encoded.hash,
        sources,
        passed: missing.is_empty(),
        missing,
        fixtures: read_digests,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &std::path::Path, file: &str, text: &str) {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A fixture changed after the compile, whether or not it is put back
    /// before the gate's own load, is never tested under the compiled
    /// compiled target's digest (audit finding AC-3).
    #[test]
    fn the_bytes_a_gate_tests_are_the_bytes_the_compiled_target_was_compiled_from() {
        let folder = std::env::temp_dir().join(format!("a2m-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        write(&folder, "target.yaml", "title: Example\n");
        write(&folder, "fixtures/one/fixture.yaml", "scrubbed: true\n");
        write(
            &folder,
            "fixtures/one/order_get.json",
            "{\"status\": \"draft\"}",
        );
        let set = a2m_files::CompilerSet::builder().build();
        let root = a2m_files::TargetRoot::new(&folder);
        let compiled = a2m_files::load(&root, &set).unwrap().digest;
        let mut roots = a2m_provider::Roots::none();
        let name = a2m_provider::RootName::new("target").unwrap();
        roots
            .add(name.clone(), &folder, a2m_provider::Access::Read)
            .unwrap();
        let fixture_of = || {
            let target = roots.folder(&name, a2m_provider::Access::Read).unwrap();
            Some(fixture_folder(&target, "fixtures/one").and_then(read_fixture))
        };
        let check = |fixture: &Option<Result<Fixture, Json>>| {
            let loaded = a2m_files::load(&root, &set).unwrap();
            tested_as_compiled(&[(Some("fixtures/one"), fixture)], &loaded, compiled, &set)
        };
        // As compiled: tied.
        assert!(check(&fixture_of()));
        // Changed before the read and left changed: the load's digest is
        // not the compiled target's.
        write(
            &folder,
            "fixtures/one/order_get.json",
            "{\"status\": \"open\"}",
        );
        let changed = fixture_of();
        assert!(!check(&changed));
        // Put back after the read: the bytes held are not the bytes loaded.
        write(
            &folder,
            "fixtures/one/order_get.json",
            "{\"status\": \"draft\"}",
        );
        assert!(!check(&changed));
        assert!(check(&fixture_of()));
        // A fixture folder that is a link is not read (audit finding A-2).
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(folder.join("fixtures/one"), folder.join("fixtures/two"))
                .unwrap();
            let target = roots.folder(&name, a2m_provider::Access::Read).unwrap();
            assert!(fixture_folder(&target, "fixtures/two").is_err());
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}
