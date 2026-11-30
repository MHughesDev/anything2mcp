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
    assert!(
        detail.contains("Toolsets on: `use`, `build`, `agent`."),
        "{on}"
    );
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn setup_asks_shows_the_setting_and_writes_exactly_that_only_with_yes() {
    let machine = Machine::new("orders", &[]);
    let file = a2m_actions::Paths::under(machine.home.path())
        .config
        .join("settings.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let kept = "# The person's own words.\n[logging]\nlevel = \"debug\"\n";
    std::fs::write(&file, kept).unwrap();
    let world = machine.open().await;

    // Without packs, the packs of the build, each with its description,
    // and the question; a part of a pack is not offered alone.
    let asked = world.ok(&["setup"]).await;
    assert!(
        asked["question"].as_str().unwrap().contains("--packs"),
        "{asked}"
    );
    assert_eq!(asked["written"], false);
    let packs = asked["packs"].as_array().unwrap();
    let web = packs
        .iter()
        .find(|pack| pack["name"] == "web")
        .unwrap_or_else(|| panic!("{asked}"));
    assert_eq!(web["providers"], serde_json::json!(["web", "web_probe"]));
    assert!(!web["description"].as_str().unwrap().is_empty(), "{web}");
    assert!(
        packs.iter().all(|pack| pack["name"] != "web_probe"),
        "{asked}"
    );
    assert!(
        packs
            .iter()
            .all(|pack| !pack["description"].as_str().unwrap().is_empty()),
        "{asked}"
    );

    // With packs and no `yes`: the setting is shown, and nothing written.
    let shown = world.person(&["setup", "--packs", "http,web"]).await;
    assert_eq!(shown.finished.code, 0, "{:?}", shown.finished);
    let setting = shown.result()["setting"].as_str().unwrap().to_owned();
    assert_eq!(
        setting, "packs.enabled = [\"http\", \"web\", \"web_probe\"]",
        "{}",
        shown.json
    );
    assert_eq!(shown.result()["written"], false);
    assert_eq!(shown.json["next"]["args"]["yes"], true, "{}", shown.json);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);

    // An agent may look, and never write; a name that is no pack is
    // refused by name.
    let refused = world
        .agent(&["setup", "--packs", "http,web", "--yes"])
        .await;
    assert_eq!(
        refused.error()["code"],
        "person_required",
        "{}",
        refused.json
    );
    let refused = world.person(&["setup", "--packs", "htp"]).await;
    assert_eq!(
        refused.error()["code"],
        "settings_invalid",
        "{}",
        refused.json
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept);

    // With `yes`, the person's file holds exactly the setting shown, and
    // every other byte it held.
    let written = world
        .person(&["setup", "--packs", "http,web", "--yes"])
        .await;
    assert_eq!(written.finished.code, 0, "{:?}", written.finished);
    assert_eq!(written.result()["written"], true);
    assert_eq!(written.result()["setting"], setting.as_str());
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(kept), "{text}");
    assert_eq!(
        text[kept.len()..].trim(),
        "[packs]\nenabled = [\"http\", \"web\", \"web_probe\"]",
        "{text}"
    );
    world.close().await;

    // The next engine starts with it.
    let world = machine.open().await;
    let doctor = world.ok(&["doctor"]).await;
    let on = doctor["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["check"] == "switched_on")
        .unwrap()
        .clone();
    assert!(
        on["detail"]
            .as_str()
            .unwrap()
            .contains("Packs on: `http`, `web`, `web_probe`."),
        "{on}"
    );
    world.close().await;
}
