//! The README's quickstart, as a test (decision 0496, package B7): an
//! agent at the MCP door, with the `build` toolset's task-shaped tools
//! alone, takes the built-in test application from an empty folder to a
//! published read tool, and a person's press on the engine's page is the
//! one act that is not the agent's.
//!
//! The agent starts the real program's `stdio` with `--project` naming an
//! empty folder, as `client.connect` writes it, and calls, in turn:
//! `a2m_target_wrap` with the application's address, which makes the
//! folder a project, adds the target, and scouts it, called again as its
//! `next` says until the scout is done; `a2m_scout_report`;
//! `a2m_draft_try` with the call the report carries for one proven read;
//! `a2m_draft_lint`; and `a2m_draft_ready` for that read, which answers
//! `needs_person` with the page's link. The person presses on the page, with
//! the presence prompt stubbed as `ready.rs` stubs it. The agent then calls
//! the published tool through the `use` toolset, and its answer is what the
//! application holds, asked of the application. No call goes through
//! `a2m_action_run`, and nothing is written to the application.

#![cfg(feature = "pack-http")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use a2m_actions::{BoxFuture, Paths, PersonSurface};
use a2m_local::{Availability, PresencePrompt, PromptAnswer, PromptName, PromptText, StopReason};
use anything2mcp::{EngineOptions, LocalEngine, PASSPHRASE_VARIABLE};
use common::served::{StdioProxy, output, stateless};
use common::{Folder, IN_PROCESS_VARIABLE, PASSPHRASE, Surface, USER};
use example_app::harness::TestApp;
use serde_json::{Value as Json, json};

/// The read the agent makes ready and calls once it is published.
const READ: &str = "example_api_orders_get";

/// The `build` toolset's first tools, in the order it lists them
/// (decision 0496, point 2).
const FIRST: [&str; 12] = [
    "a2m_target_wrap",
    "a2m_scout_report",
    "a2m_draft_lint",
    "a2m_draft_try",
    "a2m_draft_ready",
    "a2m_target_status",
    "a2m_session_login",
    "a2m_secret_request",
    "a2m_drift_report",
    "a2m_action_search",
    "a2m_action_describe",
    "a2m_action_run",
];

/// The tools the quickstart may call: the task-shaped tools, and the
/// published read through the `use` toolset.
const TASK_TOOLS: [&str; 9] = [
    "a2m_target_wrap",
    "a2m_scout_report",
    "a2m_draft_lint",
    "a2m_draft_try",
    "a2m_draft_ready",
    "a2m_target_status",
    "a2m_session_login",
    "a2m_secret_request",
    "a2m_drift_report",
];

/// A presence prompt that a person passes, and that counts.
struct Passed(AtomicU32);

impl PresencePrompt for Passed {
    fn available(&self) -> BoxFuture<'_, Availability> {
        Box::pin(async { Availability::ready(PromptName::Polkit, "The prompt of a test.") })
    }

    fn ask(
        &self,
        _text: PromptText,
        _deadline: tokio::time::Instant,
    ) -> BoxFuture<'_, PromptAnswer> {
        Box::pin(async move {
            self.0.fetch_add(1, Ordering::SeqCst);
            PromptAnswer::Present(PromptName::Polkit)
        })
    }
}

/// The developer's machine: a home for the engine and an empty folder.
struct Desk {
    home: Folder,
    project: Folder,
}

impl Desk {
    fn new() -> Self {
        let home = Folder::new("home");
        let installation = Paths::under(home.path()).installation_config;
        std::fs::create_dir_all(&installation).unwrap();
        std::fs::write(
            installation.join("settings.toml"),
            "[vault]\nbackend = \"passphrase\"\n",
        )
        .unwrap();
        Self {
            home,
            project: Folder::new("quickstart-project"),
        }
    }

    /// The real program, as an agent's client starts it: no terminal, no
    /// passphrase, no engine of its own.
    fn program(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_anything2mcp"));
        command
            .args(args)
            .current_dir(self.home.path())
            .env_remove(PASSPHRASE_VARIABLE)
            .env("A2M_HOME", self.home.path())
            .env("USER", USER)
            .env(IN_PROCESS_VARIABLE, "true")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        command
    }

    /// The agent's server for `toolset`, in the project folder named as
    /// `client.connect` names it.
    fn stdio(&self, toolset: &str) -> StdioProxy {
        let project = self.project.path().display().to_string();
        StdioProxy::of(self.program(&["--project", &project, "stdio", "--toolset", toolset]))
    }
}

/// An agent at the MCP door: one stdio proxy, and the number of its next
/// request.
struct Agent {
    stdio: StdioProxy,
    id: u64,
}

impl Agent {
    /// Calls the tool `name`, and gives its structured content, or the
    /// failure's object when the call failed.
    fn call(&mut self, name: &str, arguments: Json) -> (bool, Json) {
        self.id += 1;
        let answer = self.stdio.ask(&stateless(
            self.id,
            "tools/call",
            json!({"name": name, "arguments": arguments}),
        ));
        let result = &answer["result"];
        assert!(result.is_object(), "{name}: {answer}");
        let failed = result["isError"] == true;
        let content = if failed {
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
        } else {
            result["structuredContent"].clone()
        };
        (!failed, content)
    }

    /// The same, for a call that must succeed.
    fn ok(&mut self, name: &str, arguments: Json) -> Json {
        let (ok, content) = self.call(name, arguments);
        assert!(ok, "{name}: {content}");
        content
    }

    fn listed(&mut self) -> Vec<String> {
        self.id += 1;
        let listed = self.stdio.ask(&stateless(self.id, "tools/list", json!({})));
        listed["result"]["tools"]
            .as_array()
            .unwrap_or_else(|| panic!("{listed}"))
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// The tool a result's `next` names, which must be a task-shaped tool, and
/// its arguments.
fn next_of(content: &Json) -> (String, Json) {
    let next = &content["next"];
    let tool = next["tool"].as_str().unwrap_or_default().to_owned();
    assert!(
        TASK_TOOLS.contains(&tool.as_str()),
        "`next` leaves the task-shaped tools: {content}"
    );
    (tool, next["args"].clone())
}

/// The README's quickstart, end to end, through the MCP door.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_quickstart_takes_an_agent_from_an_empty_folder_to_a_published_tool() {
    let app = TestApp::start().await.unwrap();
    let desk = Desk::new();
    let prompt = Arc::new(Passed(AtomicU32::new(0)));
    let options = EngineOptions::of_machine(
        Paths::under(desk.home.path()),
        std::collections::BTreeMap::from([
            (
                "A2M_HOME".to_owned(),
                desk.home.path().display().to_string(),
            ),
            ("USER".to_owned(), USER.to_owned()),
            (PASSPHRASE_VARIABLE.to_owned(), PASSPHRASE.to_owned()),
        ]),
        Surface::new() as Arc<dyn PersonSurface>,
    );
    let local = LocalEngine::start(options, Arc::clone(&prompt) as Arc<dyn PresencePrompt>)
        .await
        .unwrap();
    let serving = tokio::spawn(local.serve());

    // The agent's server lists the task-shaped tools first.
    let mut agent = Agent {
        stdio: desk.stdio("build"),
        id: 0,
    };
    let listed = agent.listed();
    assert_eq!(listed[..FIRST.len()], FIRST, "{listed:?}");
    assert!(!listed.iter().any(|tool| tool == "a2m_secret_set"));
    assert!(!desk.project.path().join("anything2mcp.toml").exists());

    // 1. The agent wraps the application, by its address and the kind of
    // its surface, and calls again as `next` says until the scout is done.
    let address = app.url("");
    let mut wrapped = agent.ok(
        "a2m_target_wrap",
        json!({"address": address, "kind": "http", "name": "example"}),
    );
    assert_eq!(wrapped["project"]["made"], true, "{wrapped}");
    assert_eq!(wrapped["added"], true, "{wrapped}");
    assert!(desk.project.path().join("anything2mcp.toml").is_file());
    for _ in 0..20 {
        if wrapped["state"] != "scouting" {
            break;
        }
        let (tool, args) = next_of(&wrapped);
        assert_eq!(tool, "a2m_target_wrap", "{wrapped}");
        wrapped = agent.ok(&tool, args);
        assert_eq!(wrapped["added"], false, "{wrapped}");
    }
    assert_eq!(wrapped["state"], "scouted", "{wrapped}");
    assert!(
        wrapped["tried"]["proven"].as_u64().unwrap_or(0) > 0,
        "{wrapped}"
    );
    let (tool, _) = next_of(&wrapped);
    assert_eq!(tool, "a2m_draft_ready", "{wrapped}");

    // 2. It reads the report, tries one proven read as the report says to
    // try it, lints the drafts, and asks for the read to be made ready.
    let report = agent.ok("a2m_scout_report", json!({"target": "example"}));
    let tried = agent.ok(
        "a2m_scout_report",
        json!({"target": "example", "part": "tried.tools", "limit": 100}),
    );
    let entry = tried["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["tool"] == READ)
        .cloned()
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(entry["state"], "proven", "{entry}");
    assert_eq!(entry["call"]["action"], "draft.try", "{entry}");
    let trial = agent.ok("a2m_draft_try", entry["call"]["input"].clone());
    assert_eq!(trial["status"], "completed", "{trial}");
    let linted = agent.ok("a2m_draft_lint", json!({"target": "example"}));
    assert_eq!(linted["ok"], true, "{linted}");
    let asked = agent.ok(
        "a2m_draft_ready",
        json!({"target": "example", "tools": [READ], "version": "1.0.0"}),
    );
    assert_eq!(asked["publish"]["state"], "needs_person", "{asked}");
    assert_eq!(asked["state"], "needs_person", "{asked}");
    let link = asked["publish"]["link"].as_str().unwrap().to_owned();
    // `next` is the call of the published read, with the input its trial
    // read through: `tool.call`, which the `build` toolset does not list,
    // so it is named through `a2m_action_run`; the agent makes it through
    // the `use` toolset, where the read is a tool of its own.
    assert_eq!(asked["next"]["action"], "action.run", "{asked}");
    assert_eq!(asked["next"]["args"]["action"], "tool.call", "{asked}");
    let call = asked["next"]["args"]["input"].clone();
    assert_eq!(call["tool"], READ, "{asked}");
    assert_eq!(prompt.0.load(Ordering::SeqCst), 0);

    // Nothing is published until the person presses: the status says the
    // publish waits on the person.
    let status = agent.ok("a2m_target_status", json!({}));
    let example = status["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["target"] == "example")
        .cloned()
        .unwrap();
    assert_eq!(example["waiting_on"], "person", "{status}");

    // 3. The person presses, on the page's own origin.
    let http = a2m_auth::tls::client_builder(&a2m_auth::tls::Trust::system().unwrap())
        .no_proxy()
        .build()
        .unwrap();
    let text = http.get(&link).send().await.unwrap().text().await.unwrap();
    assert!(
        text.contains("version.publish") && text.contains(READ),
        "{text}"
    );
    let marker = "name=\"once\" value=\"";
    let from = text.find(marker).unwrap() + marker.len();
    let once = &text[from..from + text[from..].find('"').unwrap()];
    let origin = &link[..link.find("/act/").unwrap()];
    let pressed = http
        .post(format!("{link}/confirm"))
        .header("origin", origin)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("once={once}"))
        .send()
        .await
        .unwrap();
    let said = pressed.text().await.unwrap();
    assert!(said.contains("was carried out as you, once"), "{said}");
    assert_eq!(prompt.0.load(Ordering::SeqCst), 1);
    let (code, _, said) = agent.stdio.close();
    assert_eq!(code, Some(0), "{said}");

    // 4. The agent calls the published tool through the `use` toolset, with
    // the input `next` gave; the answer is what the application holds.
    let mut user = Agent {
        stdio: desk.stdio("use"),
        id: 0,
    };
    let held = app
        .stored_order(call["input"]["order_id"].as_str().unwrap())
        .await
        .unwrap()
        .unwrap();
    let called = user.ok(READ, call["input"].clone());
    let answer = if called["result"].is_object() {
        &called["result"]
    } else {
        &called
    };
    assert_eq!(answer["customer"], held.customer.as_str(), "{called}");
    assert_eq!(answer["order_id"], held.order_id.as_str(), "{called}");
    let (code, _, said) = user.stdio.close();
    assert_eq!(code, Some(0), "{said}");

    // Nothing in all of it wrote to the application.
    assert!(app.writes().await.unwrap().is_empty());
    let mut stop = desk.program(&["engine", "stop"]);
    stop.current_dir(desk.project.path());
    let stopped = output(stop).await;
    assert_eq!(stopped.status.code(), Some(0), "{stopped:?}");
    assert_eq!(serving.await.unwrap(), StopReason::Asked);
}
