//! Autonomy at the write gate and at publish (spec section 227, decisions
//! 0505 and 0510), through the dispatcher and the runner, against the test
//! application: with no grant a write asks as it always did; under `full`
//! it runs without a person, is recorded first and read back, and is
//! counted; under `dry-run` it is a finished preview and nothing is sent;
//! under `read-only` it is refused by name. The stand is asked what it
//! stored each time.

use a2m_actions::{ExitClass, Response};
use a2m_core::{AutonomyLevel, GrantId, Timestamp};
use a2m_ledger::{Durability, Owner};
use a2m_policy::{AutonomyGrant, AutonomyScope, GrantSource};
use serde_json::{Value as Json, json};

use super::kernel::World;
use super::kernel::engine::ITEM_UPSERT;

pub(super) const HOUR: i64 = 60 * 60 * 1_000;

impl World {
    /// Stores a grant as the person's own act would, straight into the
    /// store: the grant flow is not what these tests are about.
    pub(super) async fn grant_directly(
        &self,
        level: AutonomyLevel,
        scope: AutonomyScope,
        lasts_ms: Option<i64>,
    ) -> GrantId {
        let workspace = self.caller.principal.workspace();
        let person = self.caller.principal.principal().id;
        let now = self.now();
        let id = GrantId::from_parts(now, [7; 10]).unwrap();
        let grant = AutonomyGrant {
            id,
            level,
            scope,
            record_filter: None,
            expires_at: lasts_ms.map(|ms| Timestamp::from_unix_millis(now.as_unix_millis() + ms)),
            granted_by: person,
            granted_at: now,
            source: GrantSource::Presence,
        };
        grant.check().unwrap();
        self.kernel
            .store()
            .unwrap()
            .write(Durability::Synced, move |tx| {
                crate::autonomy::insert(tx, workspace, &grant, None)
            })
            .await
            .unwrap();
        id
    }

    /// How many writes the store counted as run without a person.
    pub(super) async fn counted_writes(&self) -> i64 {
        self.kernel
            .store()
            .unwrap()
            .read(|tx| {
                let row = tx
                    .tables(Owner::Actions)
                    .query_first("SELECT COUNT(*) FROM actions_autonomy_writes", &[])?;
                Ok(row.map_or(0, |row| row.int(0).unwrap_or(-1)))
            })
            .await
            .unwrap()
    }

    /// Calls the test application's upsert of one line item of A-102 and
    /// waits until the run settles.
    pub(super) async fn upsert(&self, item: &str, quantity: u32) -> Response {
        let input = json!({
            "order_id": "A-102",
            "item_code": item,
            "description": "New rail",
            "quantity": quantity,
            "length_in": "150.5",
        });
        let response = self
            .call("tool.call", json!({"tool": ITEM_UPSERT, "input": input}))
            .await;
        self.settled(response).await
    }

    /// The run's answer: `tool.call` answers once the run settles.
    pub(super) async fn settled(&self, response: Response) -> Response {
        response
    }

    pub(super) async fn kinds_of(&self, response: &Response) -> Vec<String> {
        let run = response.result.as_ref().unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned();
        let trace = self.ok("trace.show", json!({"run_id": run})).await;
        trace["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| event["kind"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn status(response: &Response) -> &str {
    response
        .result
        .as_ref()
        .and_then(|result| result["status"].as_str())
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn with_no_grant_a_write_waits_for_a_person_as_it_always_did() {
    let world = World::ready().await;
    let rested = world.upsert("L-300", 3).await;
    assert_eq!(rested.exit, ExitClass::PersonNeeded, "{rested:?}");
    assert_eq!(status(&rested), "needs_approval");
    assert_eq!(world.app.write_count("A-102", "L-300").await.unwrap(), 0);
    assert_eq!(world.counted_writes().await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_full_a_write_runs_without_a_person_is_recorded_first_read_back_and_counted() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(24 * HOUR))
        .await;
    let done = world.upsert("L-301", 4).await;
    assert!(done.ok, "{done:?}");
    assert_eq!(status(&done), "completed");
    // The stand holds the write, once, with its values.
    assert_eq!(world.app.write_count("A-102", "L-301").await.unwrap(), 1);
    let stored = world
        .app
        .stored_item("A-102", "L-301")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.quantity, 4);
    // No person was asked, and the ledger tells the write in order.
    assert!(world.surface.approvals.lock().unwrap().is_empty());
    let kinds = world.kinds_of(&done).await;
    let at = |kind: &str| kinds.iter().position(|found| found == kind).unwrap();
    assert!(at("intent") < at("acted"), "{kinds:?}");
    assert!(at("acted") < at("verified"), "{kinds:?}");
    assert_eq!(world.counted_writes().await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_dry_run_a_write_is_a_finished_preview_and_nothing_is_sent() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::DryRun, AutonomyScope::Default, None)
        .await;
    let previewed = world.upsert("L-302", 5).await;
    assert!(previewed.ok, "{previewed:?}");
    assert_eq!(previewed.exit, ExitClass::Succeeded);
    assert_eq!(status(&previewed), "previewed");
    let result = previewed.result.as_ref().unwrap();
    assert!(result["diff"]["hash"].is_string(), "{result}");
    assert_eq!(result.get("failure"), None);
    assert_eq!(world.app.write_count("A-102", "L-302").await.unwrap(), 0);
    assert!(world.surface.approvals.lock().unwrap().is_empty());
    assert_eq!(world.counted_writes().await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_read_only_a_write_is_refused_by_name_and_a_read_still_runs() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::ReadOnly, AutonomyScope::Default, None)
        .await;
    let refused = world.upsert("L-303", 6).await;
    assert!(!refused.ok);
    let failure = &refused.result.as_ref().unwrap()["failure"];
    assert_eq!(failure["code"], "autonomy_read_only", "{refused:?}");
    assert_eq!(world.app.write_count("A-102", "L-303").await.unwrap(), 0);
    // A read runs at every level.
    let read = world
        .call(
            "tool.call",
            json!({"tool": super::kernel::engine::ORDER_GET, "input": {"order_id": "A-102"}}),
        )
        .await;
    let read = world.settled(read).await;
    assert!(read.ok, "{read:?}");
}

/// The rows of `table` in the store, for a test that asks what was kept.
#[allow(dead_code, reason = "used by the tests of later parts")]
pub(super) async fn rows(world: &World, sql: &'static str) -> Vec<Json> {
    world
        .kernel
        .store()
        .unwrap()
        .read(move |tx| {
            let rows = tx.tables(Owner::Actions).query(sql, &[])?;
            Ok(rows
                .into_iter()
                .map(|row| json!(row.text(0).unwrap_or_default()))
                .collect())
        })
        .await
        .unwrap()
}
