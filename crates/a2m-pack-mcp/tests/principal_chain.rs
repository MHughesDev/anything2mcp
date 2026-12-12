//! Every call names its run and who the run acts for in the request's
//! `_meta` (decisions 0532, point 7, and 0538): the person, each agent,
//! the client's label, and the tool. The stand keeps the `_meta` it
//! received, so the test asks the stand what reached it.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

mod common;

use a2m_core::{OperationName, PrincipalId, Timestamp, Values};
use a2m_provider::{Authority, Posture, PrincipalChain, StepOutcome};
use common::{Folder, compiled_fixture, fence_of, input, prepare, registry, steps, surface};
use example_mcp::harness::HttpStand;
use serde_json::{Value, json};

fn person(n: u8) -> PrincipalId {
    PrincipalId::from_parts(Timestamp::from_unix_millis(9), [n; 10]).unwrap()
}

/// Reads `A-100` once, with `chain` as who the run acts for, and gives the
/// `_meta` the stand received with the call.
async fn meta_of_a_read(chain: Option<&PrincipalChain>) -> (Value, String) {
    let folder = Folder::new("principal-chain");
    let registry = registry(&folder);
    let compiled_target = compiled_fixture(&registry);
    let stand = HttpStand::start().await.unwrap();
    let surface = surface(&compiled_target, "orders", Some(&stand.url()));
    let fence = fence_of(5);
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
    let step = steps(&compiled_target, "example_order_get").act;
    let args = Values::new().with("order_id", "A-100");
    let outcome = handle
        .act(
            &mut prepared,
            &step,
            &input(&args, None, None, None).with_chain(chain),
            Authority::Read,
        )
        .await;
    assert!(matches!(outcome, Ok(StepOutcome::Done(_))), "{outcome:?}");
    assert!(handle.release(prepared, false).await.complete);
    let calls = stand.control().calls().unwrap();
    assert_eq!(calls.len(), 1);
    (
        calls[0].meta.clone().expect("the call carried a `_meta`"),
        fence.run.to_string(),
    )
}

#[tokio::test]
async fn a_call_names_its_run_and_the_chain_from_the_person_through_each_agent_to_the_tool() {
    let chain = PrincipalChain {
        person: person(1),
        agents: vec![person(2), person(3)],
        client: "an agent's client".to_owned(),
        tool: OperationName::new("example_order_get").unwrap(),
    };
    let (meta, run) = meta_of_a_read(Some(&chain)).await;
    assert_eq!(meta["anything2mcp/run_id"], json!(run));
    assert_eq!(
        meta["anything2mcp/principal_chain"],
        json!([
            {"kind": "person", "id": person(1).to_string()},
            {"kind": "agent", "id": person(2).to_string()},
            {"kind": "agent", "id": person(3).to_string()},
            {"kind": "client", "label": "an agent's client"},
            {"kind": "tool", "name": "example_order_get"},
        ])
    );
    // Labels only: nothing else is added to the request.
    assert_eq!(meta.as_object().unwrap().len(), 2);
}

#[tokio::test]
async fn a_call_whose_engine_names_no_chain_still_names_its_run() {
    let (meta, run) = meta_of_a_read(None).await;
    assert_eq!(meta, json!({"anything2mcp/run_id": run}));
}
