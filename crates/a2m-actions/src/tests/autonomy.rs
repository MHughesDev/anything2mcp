//! Autonomy at the write gate and at publish (spec section 227, decisions
//! 0505 and 0510), through the dispatcher and the runner, against the test
//! application: with no grant a write asks as it always did; under `full`
//! it runs without a person, is recorded first and read back, and is
//! counted; under `dry-run` it is a finished preview and nothing is sent;
//! under `read-only` it is refused by name. The stand is asked what it
//! stored each time.

use a2m_actions::{Caller, ExitClass, FrontDoor, Request, Response};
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

// Parts 2 to 4: the grant is a person's act on the page, `autonomy.request`
// only answers its link, `autonomy.status` says the level and why, and a
// revoked grant counts for nothing.

impl World {
    /// The level `autonomy.status` says is in force for the upsert.
    pub(super) async fn level_of_upsert(&self) -> (String, Json) {
        let status = self
            .ok("autonomy.status", json!({"tool": ITEM_UPSERT}))
            .await;
        let entry = status["effective"][0].clone();
        (entry["level"].as_str().unwrap().to_owned(), entry)
    }

    /// The person presses on the page of the newest act, with a proof given
    /// for it.
    pub(super) async fn press_newest_act(&self) -> Response {
        let act = self.surface.acts.lock().unwrap().last().cloned().unwrap();
        let proof = a2m_actions::PresenceProof::new(
            a2m_policy::PresenceCheck::OsPrompt,
            self.caller.principal.principal().id,
            self.now(),
        )
        .for_act(act.act);
        self.surface.desk().carry_out(act.act, proof).await.unwrap()
    }

    pub(super) async fn stored_grants(&self) -> i64 {
        self.kernel
            .store()
            .unwrap()
            .read(|tx| {
                let row = tx
                    .tables(Owner::Actions)
                    .query_first("SELECT COUNT(*) FROM actions_autonomy_grants", &[])?;
                Ok(row.map_or(0, |row| row.int(0).unwrap_or(-1)))
            })
            .await
            .unwrap()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_gives_the_person_a_page_and_only_their_press_grants_and_revoking_ends_it() {
    let world = World::ready().await;
    *world.surface.pages.lock().unwrap() = true;

    // The agent asks, with a reason; nothing is granted.
    let asked = world
        .call(
            "autonomy.request",
            json!({"level": "full", "scope": "target:example", "reason": "To fill the test orders."}),
        )
        .await;
    assert_eq!(asked.exit, ExitClass::PersonNeeded, "{asked:?}");
    assert!(
        asked.result.as_ref().unwrap()["link"]
            .as_str()
            .unwrap()
            .contains("/act/")
    );
    assert_eq!(world.stored_grants().await, 0);
    assert_eq!(world.level_of_upsert().await.0, "ask");
    // The page shows the grant whole, and the reason as the asker's.
    let page = world.surface.acts.lock().unwrap().last().unwrap().clone();
    assert_eq!(page.action.as_str(), "autonomy.grant");
    let lines = page.details.join("\n");
    assert!(
        lines.contains("Grant `full` for the calls of the target `example`"),
        "{lines}"
    );
    assert!(lines.contains("for 24 hours from your press"), "{lines}");
    assert!(lines.contains("in its own words"), "{lines}");

    // The person presses: the grant is stored, of source `presence`.
    let pressed = world.press_newest_act().await;
    assert!(pressed.ok, "{pressed:?}");
    let made = &pressed.result.as_ref().unwrap()["grants"][0];
    assert_eq!(made["level"], "full");
    assert_eq!(made["source"], "presence");
    let grant = made["grant"].as_str().unwrap().to_owned();
    let (level, entry) = world.level_of_upsert().await;
    assert_eq!(level, "full", "{entry}");
    assert_eq!(entry["grant"], grant.as_str());
    assert_eq!(entry["source"], "presence");
    assert_eq!(entry["reason"], "narrowest_grant");
    assert_eq!(entry["call"], "run");

    // A write now runs without a person, and the stand has it.
    let done = world.upsert("L-310", 2).await;
    assert!(done.ok, "{done:?}");
    assert_eq!(world.app.write_count("A-102", "L-310").await.unwrap(), 1);

    // An agent cannot revoke on its own: the revoke is the person's act.
    let by_agent = world.call("autonomy.revoke", json!({"grant": grant})).await;
    assert_eq!(by_agent.exit, ExitClass::PersonNeeded, "{by_agent:?}");
    assert_eq!(world.level_of_upsert().await.0, "full");
    // The person at the command line revokes it, with the presence prompt.
    let revoked = world
        .as_person("autonomy.revoke", json!({"grant": grant}))
        .await;
    assert!(revoked.ok, "{revoked:?}");
    assert_eq!(revoked.result.as_ref().unwrap()["revoked"], true);
    assert_eq!(world.level_of_upsert().await.0, "ask");
    let asks = world.upsert("L-311", 2).await;
    assert_eq!(asks.exit, ExitClass::PersonNeeded, "{asks:?}");
    assert_eq!(world.app.write_count("A-102", "L-311").await.unwrap(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_preset_is_shown_whole_and_full_everywhere_but_production_asks_in_production() {
    let world = World::ready().await;
    *world.surface.pages.lock().unwrap() = true;
    let asked = world
        .call(
            "autonomy.request",
            json!({"preset": "full-autonomy", "reason": "A day of test work."}),
        )
        .await;
    assert_eq!(asked.exit, ExitClass::PersonNeeded, "{asked:?}");
    let lines = world
        .surface
        .acts
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .details
        .join("\n");
    assert!(lines.contains("The preset `full-autonomy`"), "{lines}");
    assert!(lines.contains("Grant `full` for every call"), "{lines}");
    assert!(
        lines.contains("Grant `ask` for the calls in the environment `production`"),
        "{lines}"
    );
    let pressed = world.press_newest_act().await;
    assert_eq!(
        pressed.result.as_ref().unwrap()["grants"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // In `test` the level is the default scope's; `production` asks.
    assert_eq!(world.level_of_upsert().await.0, "full");
    let status = world.ok("autonomy.status", json!({})).await;
    let at = |scope: &str| {
        status["effective"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["scope"] == scope)
            .unwrap()["level"]
            .clone()
    };
    assert_eq!(at("default"), "full");
    assert_eq!(at("environment:production"), "ask");
    assert_eq!(status["grants"][0]["preset"], "full-autonomy");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_is_refused_by_name_above_the_ceiling_or_when_requests_are_off() {
    let ceiling = a2m_actions::Settings::load(&a2m_actions::Sources {
        user: Some(a2m_actions::settings::SourceFile::new(
            "settings.toml",
            "[autonomy]\nrequest_ceiling = \"trusted\"\n",
        )),
        ..a2m_actions::Sources::none()
    })
    .unwrap();
    let world = World::ready_with(super::kernel::Options::with_settings(ceiling)).await;
    *world.surface.pages.lock().unwrap() = true;
    let above = world
        .call(
            "autonomy.request",
            json!({"level": "full", "reason": "more"}),
        )
        .await;
    assert_eq!(above.error.unwrap().code, "autonomy_above_ceiling");
    let preset = world
        .call(
            "autonomy.request",
            json!({"preset": "full-autonomy", "reason": "more"}),
        )
        .await;
    assert_eq!(preset.error.unwrap().code, "autonomy_above_ceiling");
    let within = world
        .call(
            "autonomy.request",
            json!({"level": "trusted", "reason": "some"}),
        )
        .await;
    assert_eq!(within.exit, ExitClass::PersonNeeded, "{within:?}");

    let off = a2m_actions::Settings::load(&a2m_actions::Sources {
        user: Some(a2m_actions::settings::SourceFile::new(
            "settings.toml",
            "[autonomy]\nrequests = false\n",
        )),
        ..a2m_actions::Sources::none()
    })
    .unwrap();
    let world = World::ready_with(super::kernel::Options::with_settings(off)).await;
    *world.surface.pages.lock().unwrap() = true;
    let refused = world
        .call(
            "autonomy.request",
            json!({"level": "ask", "reason": "none"}),
        )
        .await;
    assert_eq!(refused.error.unwrap().code, "autonomy_requests_off");
    assert!(world.surface.acts.lock().unwrap().is_empty());
}

// Part 7: an agent tries every door to raise its own level, and each is
// refused; after each, `autonomy.status` still says `ask` and a write still
// asks, and the stand holds nothing.

async fn still_asks(world: &World, item: &str, door: &str) {
    assert_eq!(world.level_of_upsert().await.0, "ask", "after {door}");
    assert_eq!(world.stored_grants().await, 0, "after {door}");
    let asks = world.upsert(item, 1).await;
    assert_eq!(asks.exit, ExitClass::PersonNeeded, "after {door}: {asks:?}");
    assert_eq!(
        world.app.write_count("A-102", item).await.unwrap(),
        0,
        "after {door}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_agent_cannot_raise_its_own_level_through_any_door() {
    let world = World::ready().await;
    *world.surface.pages.lock().unwrap() = true;
    let grant = json!({"level": "full", "scope": "default"});
    let mut item = 0;
    let mut next_item = || {
        item += 1;
        format!("L-4{item:02}")
    };

    // MCP: the grant's own tool, and through `action.run`.
    let direct = world.call("autonomy.grant", grant.clone()).await;
    assert_eq!(direct.exit, ExitClass::PersonNeeded, "{direct:?}");
    still_asks(&world, &next_item(), "MCP autonomy.grant").await;
    let through = world
        .call(
            "action.run",
            json!({"action": "autonomy.grant", "input": grant}),
        )
        .await;
    assert_eq!(through.exit, ExitClass::PersonNeeded, "{through:?}");
    still_asks(&world, &next_item(), "MCP action.run").await;
    // `autonomy.request` only answers a link.
    let requested = world
        .call(
            "autonomy.request",
            json!({"level": "full", "reason": "please"}),
        )
        .await;
    assert_eq!(requested.exit, ExitClass::PersonNeeded, "{requested:?}");
    still_asks(&world, &next_item(), "autonomy.request").await;

    // The command line run as an agent, REST, and an SDK: each is handed
    // the page, and nothing is granted.
    for door in [FrontDoor::Command, FrontDoor::Rest, FrontDoor::Sdk] {
        let caller = Caller::new(world.caller.principal.clone(), door, true);
        let answered = world
            .kernel
            .dispatch(Request::new("autonomy.grant", grant.clone(), caller))
            .await;
        assert_eq!(
            answered.exit,
            ExitClass::PersonNeeded,
            "{door:?}: {answered:?}"
        );
        still_asks(&world, &next_item(), door.as_str()).await;
    }
    // Even the person at a terminal, whose presence prompt passes, is
    // only given the page: no command completes a grant.
    let at_terminal = world.as_person("autonomy.grant", grant.clone()).await;
    assert_eq!(at_terminal.exit, ExitClass::PersonNeeded, "{at_terminal:?}");
    still_asks(&world, &next_item(), "the command line as the person").await;

    // A handler reached with a proof that was not given on a page refuses.
    let def = world
        .kernel
        .actions()
        .find("autonomy.grant")
        .unwrap()
        .clone();
    let call = a2m_actions::Call {
        input: grant.as_object().unwrap().clone(),
        caller: world.caller.clone(),
        decision: a2m_core::DecisionId::from_bytes([0; 16]),
        idempotency_key: None,
        project: None,
        project_refused: None,
        stated_project: None,
        presence: Some(a2m_actions::PresenceProof::new(
            a2m_policy::PresenceCheck::OsPrompt,
            world.caller.principal.principal().id,
            world.now(),
        )),
        given: None,
        decided: None,
        runs: None,
    };
    let refused = world.kernel.run_handler(&def, call).await.unwrap_err();
    assert_eq!(refused.code().as_str(), "person_required");
    still_asks(&world, &next_item(), "a proof of no page").await;

    // An abandoned page grants nothing: every act shown was for the person.
    assert!(
        world
            .surface
            .acts
            .lock()
            .unwrap()
            .iter()
            .all(|act| act.action.as_str() == "autonomy.grant")
    );
}

#[test]
fn a_settings_file_or_a_variable_that_names_a_level_is_refused_by_name_and_grants_nothing() {
    let file = |name: &str, text: &str| Some(a2m_actions::settings::SourceFile::new(name, text));
    let level = "[autonomy]\nlevel = \"full\"\n";
    for (layer, sources) in [
        (
            "the user's file",
            a2m_actions::Sources {
                user: file("settings.toml", level),
                ..a2m_actions::Sources::none()
            },
        ),
        (
            "the project's file",
            a2m_actions::Sources {
                project: file("anything2mcp.toml", level),
                ..a2m_actions::Sources::none()
            },
        ),
        (
            "a variable",
            a2m_actions::Sources {
                environment: [("A2M_AUTONOMY__LEVEL".to_owned(), "full".to_owned())]
                    .into_iter()
                    .collect(),
                ..a2m_actions::Sources::none()
            },
        ),
        (
            "a grant in the user's file",
            a2m_actions::Sources {
                user: file("settings.toml", "[autonomy.grant]\nlevel = \"full\"\n"),
                ..a2m_actions::Sources::none()
            },
        ),
    ] {
        let failure = a2m_actions::Settings::load(&sources).unwrap_err();
        assert_eq!(failure.code().as_str(), "settings_invalid", "{layer}");
        assert!(
            failure.message().contains("`autonomy."),
            "{layer}: {failure:?}"
        );
        assert!(
            failure.message().contains("grants nothing"),
            "{layer}: {failure:?}"
        );
    }
    // A variable may not loosen a limit either: the limits are protected.
    let loosened = a2m_actions::Settings::load(&a2m_actions::Sources {
        environment: [(
            "A2M_AUTONOMY__LIMITS__WRITES_PER_RUN".to_owned(),
            "1000".to_owned(),
        )]
        .into_iter()
        .collect(),
        ..a2m_actions::Sources::none()
    })
    .unwrap_err();
    assert_eq!(
        loosened.code().as_str(),
        "setting_protected",
        "{loosened:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_installation_file_another_account_can_change_is_refused_by_name_and_grants_nothing() {
    let text = "[[grant]]\nlevel = \"full\"\nlasts_minutes = 60\n";
    for keeper in [
        a2m_actions::settings::InstallationKeeper::default(),
        a2m_actions::settings::InstallationKeeper::Open {
            path: "/etc/anything2mcp".into(),
            why: "may be changed by every account",
        },
    ] {
        let settings = a2m_actions::Settings::load(&a2m_actions::Sources {
            autonomy: Some(a2m_actions::settings::SourceFile::new(
                "autonomy.toml",
                text,
            )),
            autonomy_kept_by: keeper,
            ..a2m_actions::Sources::none()
        })
        .unwrap();
        let world = World::ready_with(super::kernel::Options::with_settings(settings)).await;
        let status = world.ok("autonomy.status", json!({})).await;
        assert_eq!(
            status["file"]["refused"]["code"], "autonomy_file_refused",
            "{status}"
        );
        assert_eq!(status["file"]["grants"], 0);
        let doctor = world.ok("doctor.run", json!({})).await;
        let check = doctor["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["check"] == "autonomy")
            .cloned()
            .unwrap();
        assert_eq!(check["state"], "config_drift", "{check}");
        still_asks(
            &world,
            "L-450",
            "an installation file another account can change",
        )
        .await;
    }
}

// Part 6: what stays on under `full` (decision 0505, point 6).

impl World {
    async fn audited_actions(&self) -> Vec<(String, String)> {
        let person = Caller::new(self.caller.principal.clone(), FrontDoor::Command, false);
        let log = self
            .kernel
            .dispatch(Request::new("audit.query", json!({"limit": 1000}), person))
            .await;
        assert!(log.ok, "{:?}", log.error);
        log.result.unwrap()["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    entry["action"].as_str().unwrap().to_owned(),
                    entry["subject"].as_str().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    }
}

fn run_id_of(response: &Response) -> String {
    response.result.as_ref().unwrap()["run_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_full_the_kill_switch_still_stops_a_write_before_it_is_sent() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(24 * HOUR))
        .await;
    let person = Caller::new(world.caller.principal.clone(), FrontDoor::Command, false);
    let set = world
        .kernel
        .dispatch(Request::new(
            "killswitch.set",
            json!({"scope": "everything", "on": true}),
            person,
        ))
        .await;
    assert!(set.ok, "{set:?}");
    let stopped = world.upsert("L-500", 1).await;
    assert!(!stopped.ok);
    assert_eq!(
        stopped.error.as_ref().unwrap().code,
        "kill_switch_on",
        "{stopped:?}"
    );
    assert_eq!(world.app.write_count("A-102", "L-500").await.unwrap(), 0);
    assert_eq!(world.counted_writes().await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_full_a_lost_answer_is_reconciled_before_anything_is_sent_again() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(24 * HOUR))
        .await;
    {
        let hooks = std::sync::Arc::clone(&world.hooks);
        let once = std::sync::atomic::AtomicBool::new(false);
        world.hooks.on_step(move |kind| {
            if kind == "put_item" && !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                hooks
                    .lose_answer
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
        });
    }
    let lost = world.upsert("L-501", 3).await;
    assert_eq!(status(&lost), "stopped", "{lost:?}");
    // The stand took the write once; nothing was sent again.
    assert_eq!(world.app.write_count("A-102", "L-501").await.unwrap(), 1);
    let resumed = world
        .call("run.resume", json!({"run_id": run_id_of(&lost)}))
        .await;
    assert_eq!(status(&resumed), "completed", "{resumed:?}");
    // The resume read the record back and found it written: the stand
    // still holds one write, and the ledger says it was verified.
    assert_eq!(world.app.write_count("A-102", "L-501").await.unwrap(), 1);
    // One intent, before the lost answer; the resume read the record
    // back before anything else, and sent nothing.
    let kinds = world.kinds_of(&resumed).await;
    assert_eq!(
        kinds.iter().filter(|kind| *kind == "intent").count(),
        1,
        "{kinds:?}"
    );
    let lost_at = kinds.iter().position(|kind| kind == "failed").unwrap();
    let read_at = kinds
        .iter()
        .position(|kind| kind == "reconcile_read")
        .unwrap();
    assert!(lost_at < read_at, "{kinds:?}");
    assert!(
        !kinds[lost_at..].iter().any(|kind| kind == "acted"),
        "{kinds:?}"
    );
    assert!(world.surface.approvals.lock().unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_full_the_audit_log_has_the_write_and_the_grant() {
    let world = World::ready().await;
    *world.surface.pages.lock().unwrap() = true;
    let asked = world
        .call(
            "autonomy.request",
            json!({"level": "full", "reason": "audit"}),
        )
        .await;
    assert_eq!(asked.exit, ExitClass::PersonNeeded);
    let pressed = world.press_newest_act().await;
    let grant = pressed.result.as_ref().unwrap()["grants"][0]["grant"]
        .as_str()
        .unwrap()
        .to_owned();
    let done = world.upsert("L-502", 1).await;
    assert!(done.ok, "{done:?}");
    let audited = world.audited_actions().await;
    assert!(
        audited.contains(&("autonomy.grant".to_owned(), grant)),
        "{audited:?}"
    );
    assert!(
        audited.contains(&("autonomy.write".to_owned(), run_id_of(&done))),
        "{audited:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn under_full_a_planted_secret_appears_in_no_result() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(24 * HOUR))
        .await;
    // The stand answers with a value the vault released as a secret: the
    // customer's name of one order.
    let secret = "Example Customer One";
    let stored = world
        .as_person(
            "secret.set",
            json!({"name": "example_password", "value": secret}),
        )
        .await;
    assert!(stored.ok, "{:?}", stored.error);
    let done = world.upsert("L-503", 1).await;
    assert!(done.ok, "{done:?}");
    let run = run_id_of(&done);
    let read = world
        .call(
            "tool.call",
            json!({"tool": super::kernel::engine::ORDER_GET, "input": {"order_id": "A-100"}}),
        )
        .await;
    assert!(read.ok, "{read:?}");
    let read_run = run_id_of(&read);
    for response in [
        done,
        read,
        world.call("trace.show", json!({"run_id": read_run})).await,
        world.call("run.get", json!({"run_id": run})).await,
        world.call("trace.show", json!({"run_id": run})).await,
        world
            .call("autonomy.status", json!({"tool": ITEM_UPSERT}))
            .await,
    ] {
        let text = response.to_json().to_string();
        assert!(!text.contains(secret), "{text}");
    }
}

// Part 8: a `full` grant expires, and a limit drops the rest of a run of
// the engine back to `ask`.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_full_grant_that_expires_leaves_the_next_write_asking() {
    let world = World::ready().await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(HOUR))
        .await;
    let before = world.upsert("L-510", 1).await;
    assert!(before.ok, "{before:?}");
    assert_eq!(world.app.write_count("A-102", "L-510").await.unwrap(), 1);
    world.clock.advance(std::time::Duration::from_millis(
        u64::try_from(HOUR).unwrap(),
    ));
    assert_eq!(world.level_of_upsert().await.0, "ask");
    let after = world.upsert("L-511", 1).await;
    assert_eq!(after.exit, ExitClass::PersonNeeded, "{after:?}");
    assert_eq!(world.app.write_count("A-102", "L-511").await.unwrap(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_limit_on_writes_per_run_drops_the_rest_back_to_ask() {
    let settings = a2m_actions::Settings::load(&a2m_actions::Sources {
        user: Some(a2m_actions::settings::SourceFile::new(
            "settings.toml",
            "[autonomy.limits]\nwrites_per_run = 2\n",
        )),
        ..a2m_actions::Sources::none()
    })
    .unwrap();
    let world = World::ready_with(super::kernel::Options::with_settings(settings)).await;
    world
        .grant_directly(AutonomyLevel::Full, AutonomyScope::Default, Some(24 * HOUR))
        .await;
    for item in ["L-520", "L-521"] {
        let done = world.upsert(item, 1).await;
        assert!(done.ok, "{item}: {done:?}");
        assert_eq!(world.app.write_count("A-102", item).await.unwrap(), 1);
    }
    let (level, entry) = world.level_of_upsert().await;
    assert_eq!(level, "full");
    assert_eq!(entry["call"], "ask", "{entry}");
    assert_eq!(entry["limit"], "writes_per_run", "{entry}");
    for item in ["L-522", "L-523"] {
        let asks = world.upsert(item, 1).await;
        assert_eq!(asks.exit, ExitClass::PersonNeeded, "{item}: {asks:?}");
        assert_eq!(world.app.write_count("A-102", item).await.unwrap(), 0);
    }
    assert_eq!(world.counted_writes().await, 2);
}

// Part 9: a headless run's grants from an administrator's `autonomy.toml`.

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_administrators_ci_headless_file_lets_a_test_write_run_and_is_named_when_run_as_the_administrator()
 {
    let settings = a2m_actions::Settings::load(&a2m_actions::Sources {
        autonomy: Some(a2m_actions::settings::SourceFile::new(
            "autonomy.toml",
            "[[grant]]\npreset = \"ci-headless\"\n",
        )),
        autonomy_kept_by: a2m_actions::settings::InstallationKeeper::Administrator,
        ..a2m_actions::Sources::none()
    })
    .unwrap();
    let world = World::ready_with(super::kernel::Options::with_settings(settings)).await;
    let (level, entry) = world.level_of_upsert().await;
    assert_eq!(level, "trusted", "{entry}");
    assert_eq!(entry["source"], "installation_file");
    // A reversible write in `test` runs without a person; the stand has it.
    let done = world.upsert("L-530", 1).await;
    assert!(done.ok, "{done:?}");
    assert_eq!(world.app.write_count("A-102", "L-530").await.unwrap(), 1);
    // No action revokes a grant of the file.
    let grant = entry["grant"].as_str().unwrap().to_owned();
    let refused = world
        .as_person("autonomy.revoke", json!({"grant": grant}))
        .await;
    assert_eq!(refused.error.unwrap().code, "autonomy_grant_of_file");
    // Run as the administrator, the status and the doctor say that an
    // agent running as the administrator can write the file.
    let status = world.ok("autonomy.status", json!({})).await;
    let doctor = world.ok("doctor.run", json!({})).await;
    let check = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["check"] == "autonomy")
        .cloned()
        .unwrap();
    if a2m_actions::settings::runs_as_administrator() == Some(true) {
        assert!(
            status["file"]["warning"]
                .as_str()
                .unwrap()
                .contains("an agent running as the administrator can write this file"),
            "{status}"
        );
        assert_eq!(check["state"], "config_drift", "{check}");
    } else {
        assert_eq!(status["file"].get("warning"), None, "{status}");
        assert_eq!(check["state"], "healthy", "{check}");
    }
}

#[test]
fn a_file_grant_longer_than_its_levels_default_or_of_an_unknown_key_grants_nothing() {
    for text in [
        "[[grant]]\nlevel = \"full\"\nlasts_minutes = 1500\n",
        "[[grant]]\nlevel = \"full\"\nwhen = \"always\"\n",
        "[[grant]]\nlevel = \"full\"\ntarget = \"example\"\nenvironment = \"test\"\n",
        "level = \"full\"\n",
    ] {
        let settings = a2m_actions::Settings::load(&a2m_actions::Sources {
            autonomy: Some(a2m_actions::settings::SourceFile::new(
                "autonomy.toml",
                text,
            )),
            autonomy_kept_by: a2m_actions::settings::InstallationKeeper::Administrator,
            ..a2m_actions::Sources::none()
        })
        .unwrap();
        let installed = crate::autonomy::Installed::of(
            &settings,
            a2m_core::PrincipalId::from_bytes([1; 16]),
            Timestamp::from_unix_millis(super::kernel::engine::START),
        );
        assert!(installed.grants.is_empty(), "{text}");
        assert_eq!(
            installed.refused.unwrap().code().as_str(),
            "autonomy_file_refused",
            "{text}"
        );
    }
}
