//! Anything, proven once (milestone 4), and then once for each other pack:
//! the same flow as the first read, through another pack and another kind
//! of system. Target files in a project folder, lint, publish, and one
//! value read from the pack's test stand, which is asked what it holds.

// A test that needs a pack is gated on its feature; what only such tests
// use is unused in a build without it.
#![cfg_attr(not(feature = "full"), allow(dead_code, unused_imports))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::path::Path;

use common::{Folder, Machine, World};
use example_app::harness::TestApp;
use example_broker::harness::TestBroker;
use example_cli::harness::Stand;
use example_db::harness::TestDb;
use example_db::schema::Table;
use example_device::TestDevice;
use example_files::harness::FileStand;
use example_mcp::harness::HttpStand;
use serde_json::Value as Json;

/// A path as a YAML scalar in single quotes.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

async fn published(machine: &Machine) -> World {
    let world = machine.open().await;
    let linted = world.ok(&["draft", "lint", "example"]).await;
    assert_eq!(linted["ok"], true, "{linted}");
    let published = world.person(&["version", "publish", "example"]).await;
    assert_eq!(published.finished.code, 0, "{:?}", published.finished);
    world
}

/// The trace signature of a run, and its event kinds.
async fn signature(world: &World, run: &str) -> String {
    let trace = world.ok(&["trace", "show", run]).await;
    assert!(trace["trace"].as_str().unwrap().starts_with("blob:"));
    trace["signature"].as_str().unwrap().to_owned()
}

#[cfg(feature = "pack-command")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_command_line_program_is_read_through_the_command_pack() {
    let stand = Stand::start().unwrap();
    let digest = a2m_core::Digest::of(&std::fs::read(stand.program()).unwrap());
    let platform = a2m_provider::current_platform();
    let machine = Machine::new(
        "inventory",
        &[
            ("'/opt/example/bin/example-cli'", &quoted(stand.program())),
            ("'/var/lib/example/home'", &quoted(stand.home())),
            (
                "linux-x86_64: [\"sha256:1111111111111111111111111111111111111111111111111111111111111111\"]",
                &format!("{platform}: [\"sha256:{digest}\"]"),
            ),
        ],
    )
    .on_disk();
    let world = published(&machine).await;

    let held = stand.control().stored_item("SK-1001").unwrap().unwrap();
    let before = stand.control().invocations().unwrap().len();
    let mut signatures = Vec::new();
    // Five runs of one read through the engine loop leave one trace
    // signature (package D3).
    for _ in 0..5 {
        let ran = world
            .agent(&[
                "tool",
                "call",
                "example_item_get",
                "--input",
                r#"{"sku": "SK-1001"}"#,
            ])
            .await;
        assert_eq!(ran.finished.code, 0, "{:?}", ran.finished);
        let result = ran.result();
        assert_eq!(result["status"], "completed");
        assert_eq!(result["mode"], "cli");
        // The value is what the program's own store holds.
        assert_eq!(result["result"]["name"], held.name.as_str());
        assert_eq!(result["result"]["quantity"], held.quantity);
        assert_eq!(result["result"]["location"], held.location.as_str());
        signatures.push(signature(&world, result["run_id"].as_str().unwrap()).await);
    }
    assert_eq!(signatures.len(), 5);
    assert!(
        signatures.iter().all(|one| one == &signatures[0]),
        "{signatures:?}"
    );
    // The program was started, and only to read.
    let starts = stand.control().invocations().unwrap();
    assert!(starts.len() > before, "{starts:?}");
    assert_eq!(
        stand.control().stored_item("SK-1001").unwrap().unwrap(),
        held
    );
    world.close().await;
}

/// Calls a read tool twice, and gives its result once both runs completed
/// through `mode` with one trace signature.
async fn read_twice(world: &World, tool: &str, input: &str, mode: &str) -> Json {
    let mut signatures = Vec::new();
    let mut results = Vec::new();
    for _ in 0..2 {
        let ran = world.agent(&["tool", "call", tool, "--input", input]).await;
        assert_eq!(ran.finished.code, 0, "{:?}", ran.finished);
        let result = ran.result();
        assert_eq!(result["status"], "completed");
        assert_eq!(result["mode"], mode);
        signatures.push(signature(world, result["run_id"].as_str().unwrap()).await);
        results.push(result["result"].clone());
    }
    assert_eq!(signatures[0], signatures[1]);
    assert_eq!(results[0], results[1]);
    results.remove(0)
}

#[cfg(feature = "pack-device")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_device_is_read_through_the_device_pack() {
    let device = TestDevice::start().await.unwrap();
    let address = device.address().to_string();
    let machine = Machine::new(
        "controller",
        &[("127.0.0.1:502", &address), ("127.0.0.1:1502", &address)],
    );
    let world = published(&machine).await;
    let read = read_twice(&world, "example_pump_speed_get", "{}", "device").await;
    // The value is what the device's own registers hold: a tenth of the
    // raw word, and the bit.
    let raw = device.control().number("pump_speed_measured").unwrap();
    let running = device.control().bit("pump_running").unwrap();
    // The speed is an exact decimal: a result carries one as its exact
    // decimal text, never as a float.
    let speed = read["speed"]
        .as_str()
        .unwrap_or_else(|| panic!("the speed is not a decimal: {read}"));
    let (whole, part) = speed.split_once('.').unwrap_or((speed, "0"));
    let tenths = whole.parse::<i64>().unwrap() * 10 + part[..1].parse::<i64>().unwrap();
    assert_eq!(tenths, raw, "{read}");
    assert_eq!(read["running"], running, "{read}");
    // Nothing was written to the device.
    assert_eq!(device.control().write_count("pump_speed_setpoint"), 0);
    world.close().await;
}

/// Copy test 8, finding 50: the offline test of a device's update is
/// answered from one file named for the map, a list of twelve answers in
/// the order the file formats reference gives: the write's own six steps,
/// the acknowledgement's two, and the read-back's four, the last holding
/// the register's value as the write left it under the output's name. No
/// device is reached; the test passes on what was sent.
#[cfg(feature = "pack-device")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_devices_update_is_tested_offline_from_twelve_answers_in_order() {
    let machine = Machine::new("controlwrite", &[]);
    let world = machine.open().await;
    let linted = world.ok(&["draft", "lint", "example"]).await;
    assert_eq!(linted["ok"], true, "{linted}");
    let tested = world.ok(&["test", "example"]).await;
    let test = tested["gates"][1]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test"] == "heater_limit_set")
        .cloned()
        .unwrap_or_else(|| panic!("{tested}"));
    assert_eq!(test["state"], "passed", "{tested}");
    assert_eq!(test["path"], "sends", "{tested}");
    assert_eq!(test["records"]["verified"], 1, "{tested}");
    assert_eq!(test["steps"].as_array().unwrap().len(), 12, "{tested}");
    assert!(
        test["steps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|step| step == "controller.main"),
        "{tested}"
    );

    // One answer fewer, and the step it lacked is named.
    let answers = machine
        .project
        .path()
        .join("targets/example/fixtures/heater_limit_set/controller.main.json");
    let twelve: Json = serde_json::from_slice(&std::fs::read(&answers).unwrap()).unwrap();
    let mut eleven = twelve.as_array().unwrap().clone();
    eleven.remove(0);
    std::fs::write(&answers, Json::Array(eleven).to_string()).unwrap();
    let ran = world.agent(&["test", "example"]).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    let short = ran.result().clone();
    let test = short["gates"][1]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test"] == "heater_limit_set")
        .cloned()
        .unwrap_or_else(|| panic!("{short}"));
    assert_eq!(test["state"], "failed", "{short}");
    assert!(test.to_string().contains("fixture_no_answer"), "{short}");
    world.close().await;
}

#[cfg(feature = "pack-stream")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_broker_is_read_through_the_stream_pack() {
    let broker = TestBroker::start().await.unwrap();
    let machine = Machine::new(
        "messages",
        &[("broker.example.test:7001", &broker.address().to_string())],
    );
    let world = published(&machine).await;
    let read = read_twice(
        &world,
        "example_order_status_get",
        r#"{"order_id": "A-100"}"#,
        "stream",
    )
    .await;
    // The value is the one the broker retains for the key, and reading it
    // took nothing from the channel.
    let held = broker.retained("example.orders.status", "A-100").unwrap();
    assert_eq!(read["status"], held.body["status"], "{read}");
    assert!(broker.retained("example.orders.status", "A-100").is_some());
    world.close().await;
}

#[cfg(feature = "pack-mcp")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_mcp_server_is_read_through_the_mcp_pack() {
    let stand = HttpStand::start().await.unwrap();
    let machine = Machine::new("upstream", &[("http://127.0.0.1:9/mcp", &stand.url())]);
    let world = published(&machine).await;
    let read = read_twice(
        &world,
        "example_order_get",
        r#"{"order_id": "A-100"}"#,
        "mcp",
    )
    .await;
    // The value is what the server's own store holds, and the one tool
    // that was called is the one the mapping pins.
    let held = stand.control().stored_order("A-100").unwrap().unwrap();
    assert_eq!(
        read["status"],
        serde_json::to_value(held.status).unwrap(),
        "{read}"
    );
    assert_eq!(read["note"], held.note.as_str(), "{read}");
    assert_eq!(stand.control().calls_to("orders_get").unwrap(), 2);
    assert_eq!(stand.control().write_count("A-100").unwrap(), 0);
    // Each call named its own run and who the run acted for, as labels in
    // its `_meta`: the person, the client, and the tool (decision 0538).
    let mut runs = Vec::new();
    for call in stand.control().calls().unwrap() {
        let meta = call.meta.expect("the call carried a `_meta`");
        runs.push(meta["anything2mcp/run_id"].as_str().unwrap().to_owned());
        let chain = meta["anything2mcp/principal_chain"].as_array().unwrap();
        let kinds: Vec<&str> = chain
            .iter()
            .map(|link| link["kind"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["person", "client", "tool"], "{chain:?}");
        assert!(chain[0]["id"].as_str().is_some_and(|id| !id.is_empty()));
        assert_eq!(chain[2]["name"], "example_order_get");
    }
    runs.dedup();
    assert_eq!(runs.len(), 2, "{runs:?}");
    world.close().await;
}

#[cfg(feature = "pack-file")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_is_read_through_the_file_pack() {
    // The project folder is the stand's own root: the root `files` of the
    // product is the project folder, and the stand keeps its files there.
    let stand = FileStand::start().unwrap();
    let machine = Machine::in_folder("stockfiles", &[], Folder::of_another(stand.root()));
    let world = published(&machine).await;
    let rows = stand.stored_rows("prices/stock.csv", ',').unwrap();
    let row = rows[1].clone();
    let input = format!(r#"{{"item_code": "{}"}}"#, row[0]);
    let before = stand.sha256("prices/stock.csv").unwrap();
    let read = read_twice(&world, "example_stock_get", &input, "file").await;
    // The value is the row the stand's file holds, and the file is as it
    // was, byte for byte.
    assert_eq!(read["description"], row[1].as_str(), "{read}");
    assert_eq!(read["on_hand"].to_string(), row[2], "{read}");
    // The row's note cell is empty: a cell of a document that is neither
    // a key nor declared `required` may be empty, and reads as null
    // (decision 0315).
    assert_eq!(row[3], "", "{row:?}");
    assert!(read["note"].is_null(), "{read}");
    assert_eq!(stand.sha256("prices/stock.csv").unwrap(), before);
    world.close().await;
}

/// Records the offline test of `tool` from one real read of the stand, as
/// `name` (decision 0196), and holds that the recorded test passed, that
/// `test` lists it passed, and that no value of `held`, what the stand
/// holds, is in any byte the recording wrote (decision 0200).
async fn recorded(
    machine: &Machine,
    world: &World,
    (tool, input, name): (&str, &str, &str),
    held: &[String],
) {
    let recorded = world
        .ok(&[
            "fixture", "record", "example", "--tool", tool, "--input", input, "--name", name,
        ])
        .await;
    assert_eq!(recorded["test_state"], "passed", "{recorded}");
    let tested = world.ok(&["test", "example"]).await;
    let listed = tested["gates"][1]["tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|test| test["test"] == name && test["state"] == "passed");
    assert!(listed, "{tested}");
    let target = machine.project.path().join("targets").join("example");
    let mut files = vec![target.join("tests").join(format!("{name}.yaml"))];
    for entry in std::fs::read_dir(target.join("fixtures").join(name)).unwrap() {
        files.push(entry.unwrap().path());
    }
    for file in files {
        let text = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
        for value in held {
            assert!(
                !text.contains(value.as_str()),
                "{value} in {}: {text}",
                file.display()
            );
        }
    }
}

#[cfg(feature = "pack-data")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_data_store_is_read_through_the_data_pack() {
    // The project folder is the folder the stand keeps its store in: the
    // root `project` of the product is the project folder, and the target
    // names the store's file below it.
    let stand = TestDb::start().unwrap();
    let folder = Folder::of_another(stand.path().parent().unwrap());
    let file = stand
        .path()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let machine = Machine::in_folder("storefile", &[("example.db", &file)], folder);
    let world = published(&machine).await;
    let writes = stand.writes().unwrap().len();
    let read = read_twice(
        &world,
        "example_customer_get",
        r#"{"customer_id": "C-002"}"#,
        "sql",
    )
    .await;
    // The value is the row the store holds, and nothing was written.
    let held = stand
        .stored_row(Table::Customers, &["C-002"])
        .unwrap()
        .unwrap();
    assert_eq!(read["name"], held.text("name").unwrap(), "{read}");
    assert_eq!(
        read["credit_limit_cents"],
        held.integer("credit_limit_cents").unwrap(),
        "{read}"
    );
    assert_eq!(read["notes"], held.text("notes").unwrap(), "{read}");
    assert_eq!(stand.writes().unwrap().len(), writes);
    // The read's offline test, recorded from it: nothing the store holds
    // for the customer is in a file written.
    let values: Vec<String> = held
        .values()
        .filter_map(|(_, value)| match value {
            example_db::rows::Value::Text(text) => Some(text.clone()),
            example_db::rows::Value::Integer(number) => Some(number.to_string()),
            _ => None,
        })
        .filter(|value| value.chars().count() >= 3)
        .collect();
    recorded(
        &machine,
        &world,
        (
            "example_customer_get",
            r#"{"customer_id": "C-002"}"#,
            "customer_get_recorded",
        ),
        &values,
    )
    .await;
    assert_eq!(stand.writes().unwrap().len(), writes);
    world.close().await;
}

#[cfg(feature = "pack-web")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_page_is_read_through_the_web_pack() {
    let app = TestApp::start().await.unwrap();
    let machine = Machine::new("pages", &[("http://127.0.0.1:4010", &app.url(""))]).on_disk();
    let world = published(&machine).await;
    let read = read_twice(
        &world,
        "example_line_item_get",
        r#"{"order_id": "A-100", "item_code": "L-101"}"#,
        "ui",
    )
    .await;
    // The value is what the application holds for the line item.
    let held = app.stored_item("A-100", "L-101").await.unwrap().unwrap();
    assert_eq!(read["description"], held.description.as_str(), "{read}");
    assert_eq!(read["quantity"], held.quantity, "{read}");
    assert_eq!(app.write_count("A-100", "L-101").await.unwrap(), 0);
    // The read's offline test, recorded from the page: nothing the
    // application holds for the line item is in a file written.
    let values: Vec<String> = [
        "A-100".to_owned(),
        held.item_code.clone(),
        held.description.clone(),
        held.quantity.to_string(),
        held.length_sixteenths.to_string(),
    ]
    .into_iter()
    .filter(|value| value.chars().count() >= 3)
    .collect();
    recorded(
        &machine,
        &world,
        (
            "example_line_item_get",
            r#"{"order_id": "A-100", "item_code": "L-101"}"#,
            "line_item_recorded",
        ),
        &values,
    )
    .await;
    assert_eq!(app.write_count("A-100", "L-101").await.unwrap(), 0);
    world.close().await;
}
