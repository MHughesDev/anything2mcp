//! An upstream tool's own error codes, sorted by the surface's mapping into
//! the engine's failure classes (decision 0537): a run rests or stops by
//! the class, and a code the mapping does not sort stays `rejected`. The
//! stand answers each call with the error result a test sets, and says
//! that it ran nothing and stored nothing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

mod common;

use a2m_core::{FailureClass, FailureCode, Values};
use a2m_pack_mcp::codes;
use a2m_provider::{Authority, Posture, Sent, StepFailure, StepOutcome};
use common::{
    Folder, compiled_fixture, fence_of, input, key, prepare, record, registry, running, steps,
    store, surface, token,
};
use example_mcp::faults::{Fault, FaultKind};
use example_mcp::harness::HttpStand;
use serde_json::json;

/// What one failure was: its class, its code, and whether the call was
/// sent, with whether the tool's own words were carried apart.
fn of(failure: &StepFailure) -> (FailureClass, String, Sent, bool) {
    (
        failure.failure.class(),
        failure.failure.code().as_str().to_owned(),
        failure.sent,
        failure.failure.said().is_some(),
    )
}

fn answered(class: FailureClass, code: &FailureCode) -> (FailureClass, String, Sent, bool) {
    (class, code.as_str().to_owned(), Sent::Answered, true)
}

/// Reads `A-100` once through the `orders` surface, with the stand set to
/// refuse the read with an error result holding `content`.
async fn read_refused_with(content: serde_json::Value) -> (StepFailure, HttpStand) {
    let folder = Folder::new("error-classes");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    stand
        .control()
        .set_fault(Fault::once(FaultKind::ToolError { content }).on_tool("orders_get"))
        .unwrap();
    let surface = surface(&compiled_target, "orders", Some(&stand.url()));
    let (handle, mut prepared) = prepare(
        &registry,
        &compiled_target,
        &surface,
        fence_of(3),
        Posture::Live,
        None,
    )
    .await
    .unwrap();
    let step = steps(&compiled_target, "example_order_get").act;
    let args = Values::new().with("order_id", "A-100");
    let outcome = handle
        .act(
            &mut prepared,
            &step,
            &input(&args, None, None, None),
            Authority::Read,
        )
        .await;
    handle.release(prepared, outcome.is_err()).await;
    let failure = match outcome {
        Err(failure) => failure,
        Ok(StepOutcome::Done(observed)) => panic!("the read was done: {observed:?}"),
        Ok(other) => panic!("the read did not fail: {other:?}"),
    };
    (failure, stand)
}

#[tokio::test]
async fn each_code_the_mapping_sorts_ends_in_its_class_and_the_stand_ran_nothing() {
    let cases = [
        ("held_by_person", FailureClass::Busy, &codes::UPSTREAM_BUSY),
        ("leased", FailureClass::Busy, &codes::UPSTREAM_BUSY),
        ("agents_paused", FailureClass::Busy, &codes::UPSTREAM_BUSY),
        ("cooldown", FailureClass::Busy, &codes::UPSTREAM_BUSY),
        ("element_stale", FailureClass::Drift, &codes::UPSTREAM_DRIFT),
        (
            "approval_denied",
            FailureClass::Policy,
            &codes::UPSTREAM_REFUSED,
        ),
    ];
    for (upstream_code, class, code) in cases {
        let (failure, stand) = read_refused_with(json!({"code": upstream_code})).await;
        assert_eq!(of(&failure), answered(class, code), "{upstream_code}");
        // The product's sentence names the mapping's code; the server's own
        // words are carried apart.
        assert!(
            failure.failure.message().contains(upstream_code),
            "{upstream_code}: {}",
            failure.failure.message()
        );
        assert!(!failure.failure.message().contains("refused"));
        let calls = stand.control().calls().unwrap();
        assert_eq!(calls.len(), 1, "{upstream_code}");
        assert_eq!(
            calls[0].outcome,
            example_mcp::state::CallOutcome::ErrorResult
        );
    }
}

#[tokio::test]
async fn a_code_the_mapping_does_not_sort_and_an_error_with_no_code_stay_rejected() {
    for content in [
        json!({"code": "something_else"}),
        json!({"code": "HELD_BY_PERSON"}),
        json!({"code": {"held_by_person": true}}),
        json!({"reason": "held_by_person"}),
        json!(["held_by_person"]),
    ] {
        let (failure, _stand) = read_refused_with(content.clone()).await;
        assert_eq!(
            of(&failure),
            answered(FailureClass::Rejected, &codes::APP_VALIDATION_ERROR),
            "{content}"
        );
    }
}

#[tokio::test]
async fn a_write_refused_as_busy_is_answered_and_not_in_doubt_and_the_stand_stored_nothing() {
    let folder = Folder::new("error-classes-write");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    let control = stand.control();
    control
        .set_fault(
            Fault::once(FaultKind::ToolError {
                content: json!({"code": "held_by_person"}),
            })
            .on_tool("orders_update"),
        )
        .unwrap();
    let (ledger, _vault) = store().await;
    let fence = running(&ledger, 1, &["A-100"]).await;
    let surface = surface(&compiled_target, "orders", Some(&stand.url()));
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
    let update = steps(&compiled_target, "example_order_note_update");
    let args = Values::new()
        .with("order_id", "A-100")
        .with("field", "note")
        .with("value", "Leave at the gate");
    let order = key("A-100");
    let intent = token(&ledger, fence, 0, "A-100").await;
    let failure = handle
        .act(
            &mut prepared,
            &update.act,
            &input(&args, Some(record(&fence, 0)), Some(&order), None),
            Authority::Write(&intent),
        )
        .await
        .expect_err("the write is refused");
    assert_eq!(
        of(&failure),
        answered(FailureClass::Busy, &codes::UPSTREAM_BUSY)
    );
    assert!(handle.release(prepared, false).await.complete);
    assert_eq!(control.write_count("A-100").unwrap(), 0);
    assert_eq!(control.calls_to("orders_update").unwrap(), 1);
}

/// Compiles the fixture with its `orders` mapping changed, and with a
/// second mapping document of the surface when `more` holds one, and gives
/// the problems.
fn problems_with_mapping(from: &str, to: &str, more: Option<&str>) -> a2m_files::Diagnostics {
    let folder = Folder::new("error-classes-lint");
    let registry = registry(&folder);
    let root = folder.path().join("target");
    common::write_target(&root, &|path, text| {
        if path == "mappings/orders.yaml" {
            assert!(text.contains(from), "the mapping does not hold `{from}`");
            text.replace(from, to)
        } else {
            text
        }
    });
    if let Some(more) = more {
        std::fs::write(root.join("mappings").join("orders_more.yaml"), more).unwrap();
    }
    common::compile(&registry, &root).expect_err("the changed target must not compile")
}

#[test]
fn a_class_that_is_not_one_a_code_may_be_sorted_into_and_two_sortings_of_one_code_do_not_compile() {
    // `transient` would let the engine retry a call the server refused;
    // only `busy`, `drift`, and `policy` say more than `rejected`.
    let problems = problems_with_mapping("cooldown: busy", "cooldown: transient", None);
    assert!(
        problems
            .iter()
            .any(|problem| problem.at.file.as_str() == "mappings/orders.yaml"),
        "{}",
        common::shown(&problems)
    );

    let problems = problems_with_mapping(
        "purpose: tools",
        "purpose: tools",
        Some(
            "surface: orders\nerrors:\n  code: [code]\n  classes: {held_by_person: drift}\ntools: {}\n",
        ),
    );
    let conflict = problems
        .find("mcp.mapping_conflict")
        .unwrap_or_else(|| panic!("{}", common::shown(&problems)));
    assert_eq!(conflict.at.file.as_str(), "mappings/orders_more.yaml");
    assert!(!conflict.fix.is_empty());
}
