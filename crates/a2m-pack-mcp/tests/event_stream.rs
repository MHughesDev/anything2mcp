//! The driver against the HTTP form of the test stand when it answers every
//! request with an event stream, as the protocol's reference servers do by
//! default: an event that primes the stream, a comment, a progress
//! notification before the answer to a tool call, and then the answer
//! (decision 0533). Every write is proven by asking the stand what it
//! stored and how often.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use a2m_core::{CompiledTarget, FailureClass, NoSecrets, Step, Value, Values};
use a2m_pack_mcp::codes;
use a2m_provider::{
    Authority, DriverHandle, Observed, Posture, Prepared, Registry, Sent, StepFailure, StepOutcome,
    SurfaceRef,
};
use common::{
    Folder, compiled_fixture, fence_of, input, key, prepare, record, registry, registry_set,
    running, steps, store, surface, token,
};
use example_mcp::faults::{Fault, FaultKind};
use example_mcp::harness::HttpStand;

struct Scene {
    _folder: Folder,
    registry: Registry,
    compiled_target: CompiledTarget,
    stand: HttpStand,
    surface: SurfaceRef,
}

/// A stand that answers with event streams, and a registry made by
/// `registry_of`.
async fn scene_with(registry_of: impl FnOnce(&Folder) -> Registry) -> Scene {
    let folder = Folder::new("event-stream");
    let registry = registry_of(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    stand.control().answer_with_event_streams(true).unwrap();
    let surface = surface(&compiled_target, "orders", Some(&stand.url()));
    Scene {
        _folder: folder,
        registry,
        compiled_target,
        stand,
        surface,
    }
}

async fn scene() -> Scene {
    scene_with(registry).await
}

impl Scene {
    async fn prepared(&self) -> (DriverHandle, Prepared) {
        prepare(
            &self.registry,
            &self.compiled_target,
            &self.surface,
            fence_of(7),
            Posture::Live,
            None,
        )
        .await
        .unwrap()
    }

    async fn read(&self, step: &Step, args: Values) -> Result<StepOutcome, StepFailure> {
        let (handle, mut prepared) = self.prepared().await;
        let result = handle
            .act(
                &mut prepared,
                step,
                &input(&args, None, None, None),
                Authority::Read,
            )
            .await;
        handle.release(prepared, result.is_err()).await;
        result
    }

    async fn get(&self, order: &str) -> Result<StepOutcome, StepFailure> {
        let step = steps(&self.compiled_target, "example_order_get").act;
        self.read(&step, Values::new().with("order_id", order))
            .await
    }
}

fn done(outcome: Result<StepOutcome, StepFailure>) -> Observed {
    match outcome {
        Ok(StepOutcome::Done(observed)) => observed,
        other => panic!("the step was not done: {other:?}"),
    }
}

fn failed(outcome: Result<StepOutcome, StepFailure>) -> (FailureClass, String, Sent) {
    let failure = outcome.expect_err("the step must fail");
    (
        failure.failure.class(),
        failure.failure.code().as_str().to_owned(),
        failure.sent,
    )
}

fn code(
    class: FailureClass,
    code: &a2m_core::FailureCode,
    sent: Sent,
) -> (FailureClass, String, Sent) {
    (class, code.as_str().to_owned(), sent)
}

#[tokio::test]
async fn a_read_over_an_event_stream_returns_what_the_stand_holds_after_its_progress() {
    let scene = scene().await;
    let control = scene.stand.control();
    let read = done(scene.get("A-100").await);
    assert_eq!(read.values.get("status"), Some(&Value::from("draft")));
    assert_eq!(
        read.values.get("note"),
        Some(&Value::from("Deliver to dock 2"))
    );
    // The handshake and the list came as event streams too, and the call's
    // progress notification went before its answer.
    assert_eq!(control.calls_to("orders_get").unwrap(), 1);
    assert_eq!(control.streamed().unwrap(), 1);
    // The same as the same read answered with JSON.
    control.answer_with_event_streams(false).unwrap();
    let plain = done(scene.get("A-100").await);
    assert_eq!(plain.values, read.values);
    assert_eq!(control.streamed().unwrap(), 1);
}

#[tokio::test]
async fn a_write_over_an_event_stream_is_sent_once_and_read_back_from_the_stand() {
    let scene = scene().await;
    let control = scene.stand.control();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let (handle, mut prepared) = prepare(
        &scene.registry,
        &scene.compiled_target,
        &scene.surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let update = steps(&scene.compiled_target, "example_order_note_update");
    let args = Values::new()
        .with("order_id", "A-100")
        .with("field", "note")
        .with("value", "Leave at the gate");
    let order = key("A-100");
    let intent = token(&ledger, fence, 0, "A-100").await;
    done(
        handle
            .act(
                &mut prepared,
                &update.act,
                &input(&args, Some(record(&fence, 0)), Some(&order), None),
                Authority::Write(&intent),
            )
            .await,
    );
    // The stand, not the driver, says what was stored and how often.
    assert_eq!(control.write_count("A-100").unwrap(), 1);
    let stored = control.stored_order("A-100").unwrap().unwrap();
    assert_eq!(stored.note, "Leave at the gate");

    let none = Values::new();
    let read = done(
        handle
            .act(
                &mut prepared,
                &update.read_back.unwrap(),
                &input(&none, Some(record(&fence, 0)), Some(&order), None),
                Authority::Read,
            )
            .await,
    );
    assert_eq!(
        read.values.get("note").and_then(Value::as_text),
        Some(stored.note.as_str())
    );
    assert!(handle.release(prepared, false).await.complete);
    // A progress notification went before each call's answer: the write and
    // its read-back.
    assert_eq!(control.streamed().unwrap(), 2);
}

#[tokio::test]
async fn a_stream_cut_before_the_answer_leaves_the_write_in_doubt_and_it_is_reconciled_not_sent_again()
 {
    let scene = scene().await;
    let control = scene.stand.control();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["new"]).await;
    control
        .set_fault(Fault::once(FaultKind::CutStream).on_tool("orders_create"))
        .unwrap();
    let (handle, mut prepared) = prepare(
        &scene.registry,
        &scene.compiled_target,
        &scene.surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let create = steps(&scene.compiled_target, "example_order_create");
    let args = Values::new()
        .with("customer", "Fourth Example Customer")
        .with("note", Value::Null);
    let intent = token(&ledger, fence, 0, "new").await;
    let cut = handle
        .act(
            &mut prepared,
            &create.act,
            &input(&args, Some(record(&fence, 0)), None, Some("STAMP-0001")),
            Authority::Write(&intent),
        )
        .await;
    assert_eq!(
        failed(cut),
        code(
            FailureClass::PossibleCommit,
            &a2m_provider::codes::NO_CONFIRMATION,
            Sent::Unknown
        )
    );
    handle.release(prepared, true).await;
    // The stand committed it and sent its progress; the answer never left.
    assert_eq!(control.write_count("A-103").unwrap(), 1);
    assert_eq!(control.streamed().unwrap(), 1);

    // Reconcile: the lookup finds the record by its stamp, over a stream of
    // its own. Nothing is written again.
    let (handle, mut prepared) = scene.prepared().await;
    let none = Values::new();
    let found = done(
        handle
            .act(
                &mut prepared,
                &create.lookup.unwrap(),
                &input(&none, None, None, Some("STAMP-0001")),
                Authority::Read,
            )
            .await,
    );
    handle.release(prepared, false).await;
    assert_eq!(found.values.get("order_id"), Some(&Value::from("A-103")));
    assert_eq!(control.calls_to("orders_create").unwrap(), 1);
    assert_eq!(control.write_count("A-103").unwrap(), 1);
    assert_eq!(control.stored_orders().unwrap().len(), 4);

    // A read whose stream is cut is in doubt as well, and nothing ran twice.
    control
        .set_fault(Fault::once(FaultKind::CutStream).on_tool("orders_get"))
        .unwrap();
    assert_eq!(
        failed(scene.get("A-100").await),
        code(
            FailureClass::Transient,
            &codes::CONNECTION_LOST,
            Sent::Unknown
        )
    );
}

#[tokio::test]
async fn a_stream_longer_than_the_limit_is_a_named_stop() {
    let limit = 64 * 1024;
    let scene = scene_with(|folder| {
        registry_set(
            folder,
            Arc::new(NoSecrets),
            Values::new().with("max_message_bytes", Value::Int(limit)),
        )
    })
    .await;
    let control = scene.stand.control();
    // Notifications count against the limit: a log message longer than it,
    // before an answer that alone would fit.
    control
        .set_fault(
            Fault::once(FaultKind::PadStream {
                bytes: usize::try_from(limit).unwrap() * 2,
            })
            .on_tool("orders_get"),
        )
        .unwrap();
    assert_eq!(
        failed(scene.get("A-100").await),
        code(
            FailureClass::UnknownVariant,
            &codes::UNEXPECTED_STATUS,
            Sent::Unknown
        )
    );
    // Padding within the limit is read past.
    control
        .set_fault(Fault::once(FaultKind::PadStream { bytes: 1024 }).on_tool("orders_get"))
        .unwrap();
    done(scene.get("A-100").await);
}

#[tokio::test]
async fn a_stream_open_past_the_steps_time_ends_at_the_deadline() {
    let scene = scene().await;
    let control = scene.stand.control();
    // The stream opens and sends its progress at once; the answer would come
    // after five seconds.
    control
        .set_fault(Fault::once(FaultKind::Delay { ms: 5_000 }).on_tool("orders_get"))
        .unwrap();
    let mut slow = steps(&scene.compiled_target, "example_order_get").act;
    slow.timeout_ms = 300;
    let started = Instant::now();
    let outcome = scene
        .read(&slow, Values::new().with("order_id", "A-100"))
        .await;
    assert!(started.elapsed() < Duration::from_secs(4));
    assert_eq!(
        failed(outcome),
        code(FailureClass::Transient, &codes::TIMEOUT, Sent::Unknown)
    );
    // The progress came on the stream, and did not hold it open.
    assert_eq!(control.streamed().unwrap(), 1);
}
