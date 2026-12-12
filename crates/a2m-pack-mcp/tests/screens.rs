//! Screen models over an upstream's UI-tree read tool (decision 0539),
//! end to end against the stand's order-entry window: before a step acts
//! through an element, the step before it reads the screen, and a control
//! the element's locator no longer names exactly once stops the step as
//! `screen_changed` before anything is pressed; a change elsewhere is
//! recorded as a warning and the step goes on; the locator the upstream is
//! given comes from the model and is strict; and the write is read back
//! from what the stand stored.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

mod common;

use a2m_core::{CompiledTarget, FailureClass, Step, Values};
use a2m_pack_mcp::codes;
use a2m_provider::{Authority, Posture, Sent, StepFailure, StepOutcome};
use common::{
    Folder, compiled_fixture, input, key, prepare, record, registry, running, store, surface, token,
};
use example_mcp::harness::HttpStand;
use example_mcp::screen::ScreenChange;
use example_mcp::store::{OrderStatus, WriteAction};
use serde_json::json;

/// The steps of the binding of `example_order_submit`: the screen's check,
/// the press, and the read-back.
fn submit_steps(compiled_target: &CompiledTarget) -> (Step, Step, Step) {
    let binding = &compiled_target
        .operations
        .iter()
        .find(|operation| operation.name.as_str() == "example_order_submit")
        .expect("the fixture has the operation")
        .bindings[0];
    assert_eq!(binding.act.len(), 2, "a check and a press");
    // A drift the check finds marks the screen's model, and a changed
    // press tool marks its mapping entry (decision 0380).
    let check = binding.act[0]
        .refers_to
        .as_ref()
        .expect("the check names its screen");
    assert_eq!(check.entry, "order_entry");
    assert_eq!(
        compiled_target.packs[check.section.get()].kind,
        a2m_pack_mcp::SCREEN_KIND
    );
    assert_eq!(binding.act[0].fails_as.code, codes::SCREEN_CHANGED);
    assert_eq!(
        binding.act[1]
            .refers_to
            .as_ref()
            .map(|at| at.entry.as_str()),
        Some("screens/screen_press")
    );
    (
        binding.act[0].clone(),
        binding.act[1].clone(),
        binding.read_back[0].clone(),
    )
}

/// What a run of the submit binding came to.
struct Ran {
    stand: HttpStand,
    check: Result<StepOutcome, StepFailure>,
    press: Option<Result<StepOutcome, StepFailure>>,
    read_back: Option<Result<StepOutcome, StepFailure>>,
}

/// Submits `A-100` through its window, with the window changed as
/// `changes` say before the run, as the engine runs the binding: the
/// check, then the press only when the check passed, then the read-back.
async fn submit_with(changes: Vec<ScreenChange>) -> Ran {
    let folder = Folder::new("screens");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    let control = stand.control();
    control.serve_screens(true).unwrap();
    for change in changes {
        control.change_screen(change).unwrap();
    }
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let surface = surface(&compiled_target, "screens", Some(&stand.url()));
    let (handle, mut prepared) = prepare(
        &registry,
        &compiled_target,
        &surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let (check, press, read_back) = submit_steps(&compiled_target);
    let args = Values::new().with("order_id", "A-100");
    let order = key("A-100");
    let on_record = input(&args, Some(record(&fence, 0)), Some(&order), None);
    let checked = handle
        .act(&mut prepared, &check, &on_record, Authority::Read)
        .await;
    let (mut pressed, mut read) = (None, None);
    if checked.is_ok() {
        let intent = token(&ledger, fence, 0, "A-100").await;
        pressed = Some(
            handle
                .act(&mut prepared, &press, &on_record, Authority::Write(&intent))
                .await,
        );
        read = Some(
            handle
                .act(&mut prepared, &read_back, &on_record, Authority::Read)
                .await,
        );
    }
    assert!(handle.release(prepared, false).await.complete);
    Ran {
        stand,
        check: checked,
        press: pressed,
        read_back: read,
    }
}

fn measured(outcome: &Result<StepOutcome, StepFailure>, name: &str) -> String {
    let Ok(StepOutcome::Done(observed)) = outcome else {
        panic!("the step was not done: {outcome:?}");
    };
    observed
        .acting()
        .expect("the step says how it was done")
        .measured
        .into_iter()
        .find(|detail| detail.name == name)
        .unwrap_or_else(|| panic!("no measured `{name}`"))
        .value
}

#[tokio::test]
async fn a_screen_as_its_model_holds_it_is_pressed_through_the_models_locator_and_read_back() {
    let ran = submit_with(Vec::new()).await;
    assert_eq!(measured(&ran.check, "screen_elsewhere"), "unchanged");
    assert_eq!(measured(&ran.check, "matches"), "1");
    assert!(
        matches!(ran.press, Some(Ok(StepOutcome::Done(_)))),
        "{:?}",
        ran.press
    );
    let Some(Ok(StepOutcome::Done(read))) = &ran.read_back else {
        panic!("the read-back was not done: {:?}", ran.read_back);
    };
    assert_eq!(
        read.values.get("status"),
        Some(&a2m_core::Value::Text("submitted".to_owned()))
    );
    let control = ran.stand.control();
    // The stand stored one submit, and holds the order as submitted.
    let writes = control.writes().unwrap();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].action, WriteAction::Submitted);
    assert_eq!(
        control.stored_order("A-100").unwrap().unwrap().status,
        OrderStatus::Submitted
    );
    // The press was given the model's locator, in the argument the mapping
    // names, and nothing else stood for the control.
    let presses: Vec<_> = control
        .calls()
        .unwrap()
        .into_iter()
        .filter(|call| call.tool == "screen_press")
        .collect();
    assert_eq!(presses.len(), 1);
    assert_eq!(
        presses[0].arguments,
        json!({
            "order_id": "A-100",
            "target": {"role": "button", "name": "Submit", "resource_id": "submit"}
        })
    );
    // The check read the screen once, and named the run as every call does.
    assert_eq!(control.calls_to("screen_read").unwrap(), 1);
}

#[tokio::test]
async fn a_renamed_control_stops_with_screen_changed_before_anything_is_pressed() {
    let ran = submit_with(vec![ScreenChange::ControlRenamed {
        control: "submit".to_owned(),
        name: "Send".to_owned(),
    }])
    .await;
    let failure = ran.check.expect_err("the check stops the step");
    assert_eq!(failure.failure.class(), FailureClass::Drift);
    assert_eq!(failure.failure.code(), &codes::SCREEN_CHANGED);
    assert_eq!(failure.sent, Sent::Answered);
    let message = failure.failure.message();
    assert!(
        message.contains("`order_entry`") && message.contains("`submit`"),
        "{message}"
    );
    assert!(message.contains("matched 0 node(s)"), "{message}");
    // Not a word of the tree is in the sentence: the new name is the
    // server's.
    assert!(!message.contains("Send"), "{message}");
    assert!(ran.press.is_none());
    let control = ran.stand.control();
    assert_eq!(control.calls_to("screen_press").unwrap(), 0);
    assert!(control.writes().unwrap().is_empty());
}

#[tokio::test]
async fn a_doubled_control_stops_with_screen_changed_and_is_never_guessed_between() {
    let ran = submit_with(vec![ScreenChange::ControlDoubled {
        control: "submit".to_owned(),
    }])
    .await;
    let failure = ran.check.expect_err("two matches are not one");
    assert_eq!(failure.failure.code(), &codes::SCREEN_CHANGED);
    assert!(failure.failure.message().contains("matched 2 node(s)"));
    let control = ran.stand.control();
    assert_eq!(control.calls_to("screen_press").unwrap(), 0);
    assert!(control.writes().unwrap().is_empty());
}

#[tokio::test]
async fn a_change_elsewhere_on_the_screen_is_a_warning_and_the_step_goes_on() {
    let ran = submit_with(vec![ScreenChange::ControlAdded]).await;
    assert_eq!(measured(&ran.check, "screen_elsewhere"), "changed");
    assert_ne!(
        measured(&ran.check, "screen_fingerprint"),
        "sha256:ed006ec1ddd23f5ae7eb6560899cd4553ef7260eb5dc37fc4367d39fc5a38571"
    );
    assert!(
        matches!(ran.press, Some(Ok(StepOutcome::Done(_)))),
        "{:?}",
        ran.press
    );
    assert_eq!(ran.stand.control().writes().unwrap().len(), 1);
}

#[tokio::test]
async fn a_clock_and_a_list_that_change_at_every_read_leave_the_fingerprint_as_it_was() {
    let folder = Folder::new("screens-volatile");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    stand.control().serve_screens(true).unwrap();
    let surface = surface(&compiled_target, "screens", Some(&stand.url()));
    let (handle, mut prepared) = prepare(
        &registry,
        &compiled_target,
        &surface,
        common::fence_of(7),
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let (check, _, _) = submit_steps(&compiled_target);
    let args = Values::new().with("order_id", "A-100");
    let mut seen = Vec::new();
    for _ in 0..4 {
        let outcome = handle
            .act(
                &mut prepared,
                &check,
                &input(&args, None, None, None),
                Authority::Read,
            )
            .await;
        assert_eq!(measured(&outcome, "screen_elsewhere"), "unchanged");
        seen.push(measured(&outcome, "screen_fingerprint"));
    }
    assert!(handle.release(prepared, false).await.complete);
    seen.dedup();
    assert_eq!(seen.len(), 1, "{seen:?}");
    // The reads did see different windows: the stand's clock and its list
    // of lines move at every call.
    let order = stand.control().stored_order("A-100").unwrap().unwrap();
    let windows: Vec<serde_json::Value> = stand
        .control()
        .calls()
        .unwrap()
        .iter()
        .map(|call| example_mcp::screen::window(&order, call.seq, &[]))
        .collect();
    assert_eq!(windows.len(), 4);
    assert!(windows.windows(2).all(|pair| pair[0] != pair[1]));
}

#[tokio::test]
async fn the_upstream_refusing_a_locator_that_matches_nothing_is_drift_and_stores_nothing() {
    // The model is checked first, so the stand's own refusal is reached
    // only when the window changes between the check and the press. The
    // press is driven here with the check's answer stale: its control was
    // renamed after the check passed.
    let folder = Folder::new("screens-race");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    let control = stand.control();
    control.serve_screens(true).unwrap();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let surface = surface(&compiled_target, "screens", Some(&stand.url()));
    let (handle, mut prepared) = prepare(
        &registry,
        &compiled_target,
        &surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let (check, press, _) = submit_steps(&compiled_target);
    let args = Values::new().with("order_id", "A-100");
    let order = key("A-100");
    let on_record = input(&args, Some(record(&fence, 0)), Some(&order), None);
    assert!(
        handle
            .act(&mut prepared, &check, &on_record, Authority::Read)
            .await
            .is_ok()
    );
    control
        .change_screen(ScreenChange::ControlRenamed {
            control: "submit".to_owned(),
            name: "Send".to_owned(),
        })
        .unwrap();
    let intent = token(&ledger, fence, 0, "A-100").await;
    let failure = handle
        .act(&mut prepared, &press, &on_record, Authority::Write(&intent))
        .await
        .expect_err("the stand refuses a locator that names nothing");
    assert_eq!(failure.failure.class(), FailureClass::Drift);
    assert_eq!(failure.failure.code(), &codes::UPSTREAM_DRIFT);
    assert_eq!(failure.sent, Sent::Answered);
    assert!(handle.release(prepared, false).await.complete);
    assert_eq!(control.calls_to("screen_press").unwrap(), 1);
    assert!(control.writes().unwrap().is_empty());
}

#[tokio::test]
async fn the_driver_puts_no_locator_but_the_models_and_calls_no_locator_tool_without_one() {
    // Compiled targets this build's compiler would refuse: the driver is
    // the second line behind it.
    let folder = Folder::new("screens-driver");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    let control = stand.control();
    control.serve_screens(true).unwrap();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let surface = surface(&compiled_target, "screens", Some(&stand.url()));
    let (handle, mut prepared) = prepare(
        &registry,
        &compiled_target,
        &surface,
        fence,
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let (_, press, _) = submit_steps(&compiled_target);
    // A press whose step names no screen's element.
    let mut unscreened = press.clone();
    let mut payload: serde_json::Value = unscreened.payload.decode().unwrap();
    payload.as_object_mut().unwrap().remove("screen").unwrap();
    unscreened.payload = a2m_core::PackPayload::encode(&payload).unwrap();
    let order = key("A-100");
    let plain = Values::new().with("order_id", "A-100");
    // A press whose arguments state a locator of their own.
    let stated = Values::new()
        .with("order_id", "A-100")
        .with("target", "Submit");
    let intent = token(&ledger, fence, 0, "A-100").await;
    for (step, args) in [(&unscreened, &plain), (&press, &stated)] {
        let failure = handle
            .act(
                &mut prepared,
                step,
                &input(args, Some(record(&fence, 0)), Some(&order), None),
                Authority::Write(&intent),
            )
            .await
            .expect_err("the press is refused");
        assert_eq!(failure.failure.code().as_str(), "not_granted");
        assert_eq!(failure.sent, Sent::NotSent);
    }
    assert!(handle.release(prepared, false).await.complete);
    assert_eq!(control.calls_to("screen_press").unwrap(), 0);
    assert!(control.writes().unwrap().is_empty());
}

/// Compiles the fixture with one file changed, and gives the problems.
fn problems_after(path: &str, from: &str, to: &str) -> a2m_files::Diagnostics {
    let folder = Folder::new("screens-lint");
    let registry = registry(&folder);
    let root = folder.path().join("target");
    common::write_target(&root, &|file, text| {
        if file == path {
            assert!(text.contains(from), "`{path}` does not hold `{from}`");
            text.replace(from, to)
        } else {
            text
        }
    });
    common::compile(&registry, &root).expect_err("the changed target must not compile")
}

#[test]
fn a_binding_that_does_not_fit_its_screen_or_its_tool_does_not_compile() {
    let binding = "operations/order_submit.yaml";
    for (path, from, to) in [
        // A tool that takes a locator, with no element to fill it.
        (
            binding,
            "    screen: order_entry\n    element: submit\n",
            "",
        ),
        // An element the screen does not have.
        (binding, "element: submit", "element: send"),
        // A screen no file defines.
        (binding, "screen: order_entry", "screen: order_list"),
        // The binding states the locator itself.
        (
            binding,
            "args: {order_id: input.order_id}",
            "args: {order_id: input.order_id, target: \"'Submit'\"}",
        ),
        // The screen's read tool is not mapped as a read.
        (
            "screens/order_entry.yaml",
            "tool: screen_read",
            "tool: screen_press",
        ),
        // The read is given an argument the act does not have.
        (
            "screens/order_entry.yaml",
            "args: [order_id]",
            "args: [customer]",
        ),
    ] {
        let problems = problems_after(path, from, to);
        assert!(
            problems.find("mcp.screen_binding").is_some(),
            "{path}: {to}: {}",
            common::shown(&problems)
        );
    }
    // A fingerprint that is not one, and an element with an empty name.
    for (from, to) in [
        ("fingerprint: \"sha256:ed00", "fingerprint: \"md5:ed00"),
        ("name: Cancel", "name: \"\""),
    ] {
        let problems = problems_after("screens/order_entry.yaml", from, to);
        assert!(
            problems.find("mcp.screen_invalid").is_some(),
            "{to}: {}",
            common::shown(&problems)
        );
    }
}
