//! Packs switched on and off at run time (decision 0509): with
//! `packs.enabled` in the project's settings, a target of a pack left out
//! is refused by the pack's name, `kernel.pack_disabled`, a published tool
//! of such a pack is not listed and a call of it is refused as
//! `pack_disabled`, and a pack left on works as before against the test
//! application.

#![cfg(all(feature = "pack-http", feature = "pack-web"))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use common::Machine;
use example_app::harness::TestApp;

const PLACEHOLDER: &str = "http://127.0.0.1:4010";

/// Writes the project's settings file of `machine`.
fn project_settings(machine: &Machine, text: &str) {
    std::fs::write(machine.project.path().join("anything2mcp.toml"), text).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pack_switched_off_lists_no_tool_and_its_targets_and_calls_are_refused_by_name() {
    // A web target, with only the HTTP pack on: its surface is refused by
    // the web pack's name, with the setting that switches it on.
    let pages = Machine::new("pages", &[]);
    project_settings(&pages, "[packs]\nenabled = [\"http\"]\n");
    let world = pages.open().await;
    let ran = world.agent(&["draft", "lint", "example"]).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    let refused = ran.result()["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|problem| problem["code"] == "kernel.pack_disabled")
        .unwrap_or_else(|| panic!("{}", ran.json))
        .clone();
    assert!(
        refused["message"].as_str().unwrap().contains("`web`"),
        "{refused}"
    );
    assert!(
        refused["fix"].as_str().unwrap().contains("packs.enabled"),
        "{refused}"
    );
    // The doctor lists what is on.
    let doctor = world.ok(&["doctor"]).await;
    let on = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["check"] == "switched_on")
        .unwrap_or_else(|| panic!("{doctor}"))
        .clone();
    assert_eq!(on["state"], "healthy", "{on}");
    let detail = on["detail"].as_str().unwrap();
    assert!(detail.contains("Packs on: `http`."), "{on}");
    assert!(detail.contains("Doors on: `mcp`, `rest`"), "{on}");
    assert!(detail.contains("Toolsets on: `use`, `build`."), "{on}");
    // And a pack a person switched off is no problem of the machine.
    let web = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["check"] == "provider.web")
        .unwrap_or_else(|| panic!("{doctor}"))
        .clone();
    assert_eq!(web["state"], "healthy", "{web}");
    world.close().await;

    // An HTTP target, with the same setting, is read from the test
    // application and published.
    let app = TestApp::start().await.unwrap();
    let orders = Machine::new("orders", &[(PLACEHOLDER, &app.url(""))]).on_disk();
    project_settings(&orders, "[packs]\nenabled = [\"http\"]\n");
    let world = orders.open().await;
    let linted = world.ok(&["draft", "lint", "example"]).await;
    assert_eq!(linted["ok"], true, "{linted}");
    let published = world.person(&["version", "publish", "example"]).await;
    assert_eq!(published.finished.code, 0, "{:?}", published.finished);
    let call = [
        "tool",
        "call",
        "example_order_get",
        "--input",
        r#"{"order_id": "A-100"}"#,
    ];
    let ran = world.agent(&call).await;
    assert_eq!(ran.finished.code, 0, "{:?}", ran.finished);
    assert_eq!(ran.result()["result"]["customer"], "Example Customer One");
    world.close().await;

    // The HTTP pack switched off: its published tool is not listed, a call
    // of it is refused by name, and its target files are refused too.
    project_settings(&orders, "[packs]\nenabled = [\"web\", \"web_probe\"]\n");
    let world = orders.open().await;
    let found = world.agent(&["tool", "search"]).await;
    assert_eq!(found.finished.code, 0, "{:?}", found.finished);
    assert_eq!(
        found.result()["tools"],
        serde_json::json!([]),
        "{}",
        found.json
    );
    assert!(
        found.json["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("`http`")),
        "{}",
        found.json
    );
    let ran = world.agent(&call).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    assert_eq!(ran.error()["code"], "pack_disabled", "{}", ran.json);
    assert!(
        ran.error()["fix"]
            .as_str()
            .unwrap()
            .contains("packs.enabled"),
        "{}",
        ran.json
    );
    let ran = world.agent(&["draft", "lint", "example"]).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    assert!(
        ran.result()["problems"]
            .as_array()
            .unwrap()
            .iter()
            .all(|problem| problem["code"] == "kernel.pack_disabled"),
        "{}",
        ran.json
    );
    world.close().await;

    // With the setting gone, every pack is on again, and the tool with it.
    project_settings(&orders, "");
    let world = orders.open().await;
    let ran = world.agent(&call).await;
    assert_eq!(ran.finished.code, 0, "{:?}", ran.finished);
    world.close().await;
}
