//! No code path of the engine but `client.connect` writes a client's
//! configuration file (decision 0506, point 2).
//!
//! The engine is served with a home folder of the test's own, which holds
//! a synthetic configuration file at the path each shipped client profile
//! names for this system. An agent then works through the `agent` toolset
//! as the plugin starts it: it wraps the test application, scouts it, reads
//! the report, lints, asks for the status and the drift, searches the
//! published tools, and asks for `client.connect` for every profile, which
//! prints the block and is refused a write. The command line, with no
//! person at a terminal, prints each block and is refused the rest. Every
//! file is byte for byte what it was. That a person's `connect --yes` sets
//! only its own entry in its own file needs a person at a terminal, and is
//! proven on the files themselves by `client.connect`'s unit tests in
//! `a2m-actions`, beside the source-level half, that only `client.connect`
//! reaches a client's file:
//! `only_client_connect_reaches_a_client_configuration_file`.

#![cfg(feature = "pack-http")]
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::common;

use anything2mcp::PASSPHRASE_VARIABLE;
use common::served::{Served, StdioProxy, object, output, stateless};
use common::{Folder, Machine};
use example_app::harness::TestApp;
use serde_json::{Value as Json, json};

/// The client profiles this build carries, as their data files state them,
/// and the synthetic configuration file each is given.
const PROFILES: [(&str, &str, &str); 5] = [
    (
        "claude-code",
        include_str!("../../a2m-actions/clients/claude-code.toml"),
        include_str!("../../a2m-actions/tests/clients/claude-code.json"),
    ),
    (
        "claude-desktop",
        include_str!("../../a2m-actions/clients/claude-desktop.toml"),
        include_str!("../../a2m-actions/tests/clients/claude-desktop.json"),
    ),
    (
        "codex",
        include_str!("../../a2m-actions/clients/codex.toml"),
        include_str!("../../a2m-actions/tests/clients/codex.toml"),
    ),
    (
        "cursor",
        include_str!("../../a2m-actions/clients/cursor.toml"),
        include_str!("../../a2m-actions/tests/clients/cursor.json"),
    ),
    (
        "vscode",
        include_str!("../../a2m-actions/clients/vscode.toml"),
        include_str!("../../a2m-actions/tests/clients/vscode.json"),
    ),
];

/// The key of this system in a profile's `[path]`.
const SYSTEM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};

/// The path a profile names for this system, under `home`, read from the
/// profile's own `[path]` table; `None` when it names none here.
fn file_of(profile: &str, home: &Path) -> Option<PathBuf> {
    let mut in_path = false;
    for line in profile.lines().map(str::trim) {
        if line.starts_with('[') {
            in_path = line == "[path]";
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if in_path && key.trim() == SYSTEM {
            let value = value.trim().trim_matches('"');
            return Some(home.join(value.strip_prefix("~/").unwrap()));
        }
    }
    None
}

/// Every client file of this system, with the bytes it was given.
fn planted(home: &Path) -> BTreeMap<String, (PathBuf, Vec<u8>)> {
    let mut files = BTreeMap::new();
    for (name, profile, fixture) in PROFILES {
        let Some(file) = file_of(profile, home) else {
            continue;
        };
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, fixture).unwrap();
        files.insert(name.to_owned(), (file, fixture.as_bytes().to_vec()));
    }
    files
}

/// The names of the files whose bytes are not what they were given.
fn changed(files: &BTreeMap<String, (PathBuf, Vec<u8>)>) -> Vec<String> {
    files
        .iter()
        .filter(|(_, (file, bytes))| std::fs::read(file).ok().as_ref() != Some(bytes))
        .map(|(name, _)| name.clone())
        .collect()
}

struct Agent {
    stdio: StdioProxy,
    id: u64,
}

impl Agent {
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

    fn ok(&mut self, name: &str, arguments: Json) -> Json {
        let (ok, content) = self.call(name, arguments);
        assert!(ok, "{name}: {content}");
        content
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_flow_of_the_engine_writes_a_client_file() {
    let app = TestApp::start().await.unwrap();
    let machine = Machine::new("orders", &[]).with_passphrase();
    let home = Folder::new("person-home");
    let files = planted(home.path());
    // Every profile but one this system has no client for.
    assert!(files.len() >= 4, "{files:?}");
    let home_text = home.path().display().to_string();
    let homes = [
        ("HOME", home_text.as_str()),
        ("USERPROFILE", home_text.as_str()),
    ];
    let served = Served::start_with(&machine, &homes);
    let command = |args: &[&str]| {
        let mut command = machine.program(args);
        command.envs(homes.iter().copied());
        command
    };

    // The agent, as the plugin starts it.
    let mut agent = Agent {
        stdio: StdioProxy::start(&machine, &["stdio", "--toolset", "agent"]),
        id: 0,
    };
    agent.id += 1;
    let listed = agent
        .stdio
        .ask(&stateless(agent.id, "tools/list", json!({})));
    let names: Vec<&str> = listed["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("{listed}"))
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.first(), Some(&"a2m_target_wrap"), "{names:?}");
    assert!(names.contains(&"a2m_tool_call"), "{names:?}");

    let mut wrapped = agent.ok(
        "a2m_target_wrap",
        json!({"address": app.url(""), "kind": "http", "name": "wrapped"}),
    );
    for _ in 0..20 {
        if wrapped["state"] != "scouting" {
            break;
        }
        wrapped = agent.ok("a2m_target_wrap", wrapped["next"]["args"].clone());
    }
    assert_eq!(wrapped["state"], "scouted", "{wrapped}");
    agent.ok("a2m_scout_report", json!({"target": "wrapped"}));
    agent.call("a2m_draft_lint", json!({"target": "wrapped"}));
    agent.ok("a2m_target_status", json!({}));
    agent.ok("a2m_drift_report", json!({}));
    agent.ok("a2m_tool_search", json!({}));
    for (name, _, _) in PROFILES {
        let printed = agent.ok(
            "a2m_action_run",
            json!({"action": "client.connect", "input": {"client": name, "print": true}}),
        );
        assert_eq!(printed["written"], false, "{printed}");
        let (ok, refused) = agent.call(
            "a2m_action_run",
            json!({"action": "client.connect", "input": {"client": name, "yes": true}}),
        );
        assert!(!ok, "{name}: {refused}");
        assert_eq!(refused["code"], "person_required", "{refused}");
    }
    let (code, _, said) = agent.stdio.close();
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(changed(&files), Vec::<String>::new());

    // The engine's home is the one the files were planted in: a project
    // there is refused as the home folder.
    let mut there = Agent {
        stdio: StdioProxy::start(
            &machine,
            &["--project", &home_text, "stdio", "--toolset", "agent"],
        ),
        id: 0,
    };
    let (ok, refused) = there.call(
        "a2m_target_wrap",
        json!({"address": app.url(""), "kind": "http", "name": "wrapped"}),
    );
    assert!(!ok, "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap_or_default()
            .contains("home folder"),
        "{refused}"
    );
    let (code, _, said) = there.stdio.close();
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(changed(&files), Vec::<String>::new());

    // The command line, started as an agent's client starts it, with no
    // person at a terminal: printed, the block; asked to show or to write
    // the change, a refusal, because writing is a person's act. Nothing is
    // written either way.
    for name in files.keys() {
        let printed = object(&output(command(&["--json", "connect", name, "--print"])).await);
        assert_eq!(printed["result"]["written"], false, "{printed}");
        for args in [
            &["--json", "connect", name][..],
            &["--json", "connect", name, "--yes"][..],
        ] {
            let refused = object(&output(command(args)).await);
            assert_eq!(
                refused["error"]["code"], "person_required",
                "{args:?}: {refused}"
            );
        }
    }
    assert_eq!(changed(&files), Vec::<String>::new());

    let mut stop = command(&["engine", "stop"]);
    stop.env_remove(PASSPHRASE_VARIABLE);
    let stopped = output(stop).await;
    assert_eq!(stopped.status.code(), Some(0), "{stopped:?}");
    assert_eq!(served.ended().0, Some(0));
}
