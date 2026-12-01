//! A saved traffic file is a scout input (decision 0525; package RE1): a
//! person saves a HAR 1.2 file of their own use of the application, puts it
//! in the project's `inputs` folder, and `endpoints infer --file` scouts it.
//! The web probe's reader keeps the requests to the target's own origin by
//! structure alone; a request to another origin is dropped and counted;
//! every finding is `inferred`, of source `third_party`; what is drafted is
//! held; and nothing is sent to the application.
//!
//! The file is synthetic. It plants a cookie, a bearer token, a password in
//! a body, a value in a query, and a value in an answer, and none of them
//! is in anything the engine printed or wrote, outside the file itself.

#![cfg_attr(not(feature = "full"), allow(dead_code, unused_imports))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::path::Path;

use common::{Machine, World};
use example_app::harness::TestApp;
use serde_json::{Value as Json, json};

/// Where the test writes the saved file, from the project folder.
const HAR_FILE: &str = "inputs/example.har";

/// Values planted in the file. None may leave it.
const PLANTED: [&str; 6] = [
    "cookie-planted-7f3a",
    "bearer-planted-91c2",
    "password-planted-0d4e",
    "query-planted-5b81",
    "answer-planted-c6a9",
    "set-cookie-planted-e2f0",
];

/// One entry of the file: a request of `page`, answered with JSON.
fn entry(page: &str, method: &str, url: &str, body: Option<Json>, answer: &Json) -> Json {
    let mut request = json!({
        "method": method,
        "url": url,
        "httpVersion": "HTTP/1.1",
        "headers": [
            {"name": "Cookie", "value": format!("session={}", PLANTED[0])},
            {"name": "Accept", "value": "application/json"}
        ],
        "cookies": [{"name": "session", "value": PLANTED[0]}],
        "queryString": [],
        "headersSize": -1,
        "bodySize": -1
    });
    // A request that sends a body carries a bearer token its page's script
    // set, as such a page's requests do.
    if let Some(body) = body {
        request["headers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "Authorization", "value": format!("Bearer {}", PLANTED[1])}));
        request["postData"] = json!({"mimeType": "application/json", "text": body.to_string()});
    }
    json!({
        "pageref": page,
        "startedDateTime": "2026-12-01T10:00:00.000Z",
        "time": 12,
        "request": request,
        "response": {
            "status": 200,
            "statusText": "OK",
            "httpVersion": "HTTP/1.1",
            "headers": [{"name": "Set-Cookie", "value": format!("session={}", PLANTED[5])}],
            "cookies": [],
            "content": {"size": 10, "mimeType": "application/json; charset=utf-8", "text": answer.to_string()},
            "redirectURL": "",
            "headersSize": -1,
            "bodySize": -1
        },
        "cache": {},
        "timings": {"send": 0, "wait": 10, "receive": 2}
    })
}

/// A HAR 1.2 file of a person's use of the application at `origin`: a read
/// of an order's totals and a search behind `POST`, each twice in one
/// shape, and one request to another origin.
fn saved_file(origin: &str) -> String {
    let totals = json!({"order_id": PLANTED[4], "lines": 2, "total_quantity": 5});
    let rows = json!({"rows": [{"case": PLANTED[4]}]});
    let search = json!({"op": "search", "password": PLANTED[2]});
    let read = || {
        entry(
            "page_1",
            "GET",
            &format!("{origin}/api/orders/A-100/totals"),
            None,
            &totals,
        )
    };
    let searched = || {
        entry(
            "page_2",
            "POST",
            &format!("{origin}/api/cases/rows/search?view=short&q={}", PLANTED[3]),
            Some(search.clone()),
            &rows,
        )
    };
    json!({"log": {
        "version": "1.2",
        "creator": {"name": "example-recorder", "version": "1.0"},
        "pages": [
            {"id": "page_1", "title": format!("{origin}/orders/A-100/summary"), "startedDateTime": "2026-12-01T10:00:00.000Z", "pageTimings": {}},
            {"id": "page_2", "title": format!("{origin}/cases/rows-by-post"), "startedDateTime": "2026-12-01T10:00:01.000Z", "pageTimings": {}}
        ],
        "entries": [
            read(),
            searched(),
            entry("page_1", "GET", "https://elsewhere.example/collect", None, &json!({"ok": true})),
            read(),
            searched()
        ]
    }})
    .to_string()
}

/// Every text file under `folder`, but those under `skip`.
fn texts_under(folder: &Path, skip: &Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.starts_with(skip) {
            continue;
        }
        if path.is_dir() {
            texts_under(&path, skip, out);
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
}

/// An engine over a project that holds the target `example`, one web
/// surface at the test application's address.
async fn with_web_target(machine: &Machine, app: &TestApp) -> World {
    // The web pack's driver is prepared for a discovery in a profile of the
    // engine's own, under the root `profiles`; nothing is opened in it.
    std::fs::create_dir_all(a2m_actions::Paths::under(machine.home.path()).profiles).unwrap();
    let world = machine.open().await;
    world
        .ok(&[
            "target",
            "add",
            "example",
            "--address",
            app.url("").trim_end_matches('/'),
            "--kind",
            "web",
        ])
        .await;
    world
}

#[cfg(feature = "pack-web")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_saved_traffic_file_is_inferred_by_structure_held_and_keeps_no_planted_secret() {
    let machine = Machine::new("described", &[]);
    let app = TestApp::start().await.unwrap();
    let origin = app.url("").trim_end_matches('/').to_owned();
    let world = with_web_target(&machine, &app).await;
    let project = machine.project.path().to_path_buf();
    std::fs::create_dir_all(project.join("inputs")).unwrap();
    std::fs::write(project.join(HAR_FILE), saved_file(&origin)).unwrap();
    let before = app.seen_all().await.unwrap();
    let mut printed = Vec::new();

    // The file is scouted: the reader keeps the requests to the surface's
    // origin by structure, and what is drafted is held.
    let ran = world
        .agent(&["endpoints", "infer", "example", "--file", HAR_FILE])
        .await;
    printed.push(format!("{:?}", ran.finished));
    assert_eq!(ran.finished.code, 0, "{:?}", ran.finished);
    let report = ran.result().clone();
    assert!(report["report_hash"].is_string(), "{report}");
    let surface = &report["content"]["surfaces"][0];
    assert_eq!(
        surface["findings_by_kind"],
        json!({"endpoint": {"inferred": 2}, "exchange": {"inferred": 2}}),
        "{report}"
    );
    // The request to another origin was dropped, and counted.
    let ended = serde_json::to_string(&surface["ended"]).unwrap();
    assert!(ended.contains("web_traffic_file"), "{ended}");
    let reader = surface["ended"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["discoverer"] == "web_traffic_file")
        .unwrap();
    assert_eq!(reader["report"]["dropped"], 1, "{reader}");
    // The read seen twice in one shape is drafted, held; nothing is
    // written outside the holding folder, and nothing is tried.
    let held: Vec<&str> = report["content"]["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file.as_str().unwrap())
        .collect();
    assert!(
        held.contains(&"held/page_requests/api_orders_a_100_totals.yaml"),
        "{held:?}: {report}"
    );
    assert!(
        held.iter()
            .any(|file| file.starts_with("held/operations/api_orders_a_100_totals")),
        "{held:?}"
    );
    assert_eq!(
        report["content"]["drafted"]["written"],
        json!([]),
        "{report}"
    );
    assert_eq!(
        report["content"]["tried"]["state"], "not_looked_at",
        "{report}"
    );
    let totals = std::fs::read_to_string(
        project.join("targets/example/held/page_requests/api_orders_a_100_totals.yaml"),
    )
    .unwrap();
    assert!(
        totals.contains("page: \"/orders/A-100/summary\""),
        "{totals}"
    );

    // The same scout's recordings, inferred again: each endpoint is
    // `inferred`, of source `third_party`.
    let again = world.agent(&["endpoints", "infer", "example"]).await;
    printed.push(format!("{:?}", again.finished));
    assert_eq!(again.finished.code, 0, "{:?}", again.finished);
    let again = again.result();
    assert_eq!(again["scout_id"], report["scout_id"], "{again}");
    let endpoints = again["endpoints"].as_array().unwrap();
    assert_eq!(endpoints.len(), 2, "{again}");
    for one in endpoints {
        assert_eq!(one["level"], "inferred", "{one}");
        assert_eq!(one["source"], "third_party", "{one}");
    }

    // A file outside the `inputs` folder is refused before anything runs.
    let outside = world
        .agent(&[
            "endpoints",
            "infer",
            "example",
            "--file",
            "targets/example/target.yaml",
        ])
        .await;
    printed.push(format!("{:?}", outside.finished));
    assert_ne!(outside.finished.code, 0, "{:?}", outside.finished);
    assert_eq!(
        outside.error()["code"],
        "path_not_allowed",
        "{:?}",
        outside.json
    );

    // A file that is not HAR 1.2 is not read: the reader stops with its
    // named failure, and nothing is drafted from it.
    std::fs::write(
        project.join("inputs/not.har"),
        "{\"log\": {\"version\": \"0.9\"}}",
    )
    .unwrap();
    let unreadable = world
        .agent(&["endpoints", "infer", "example", "--file", "inputs/not.har"])
        .await;
    printed.push(format!("{:?}", unreadable.finished));
    assert!(
        unreadable
            .json
            .to_string()
            .contains("traffic_file_unreadable"),
        "{}",
        unreadable.json
    );

    // Nothing was sent to the application: no page was opened.
    assert_eq!(app.seen_all().await.unwrap(), before);

    // No planted value is in anything printed, or in any file the engine
    // keeps or the project holds, but the saved file itself.
    for text in &printed {
        for planted in PLANTED {
            assert!(!text.contains(planted), "{planted} printed: {text}");
        }
    }
    let mut files = Vec::new();
    texts_under(machine.home.path(), &project.join("inputs"), &mut files);
    texts_under(&project, &project.join("inputs"), &mut files);
    for (path, text) in &files {
        for planted in PLANTED {
            assert!(!text.contains(planted), "{planted} in {}", path.display());
        }
    }
    world.close().await;
}
