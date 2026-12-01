//! A capture of a person's use of a web application, through the product
//! (package E2; decision 0392, points 1, 3, and 4; decision 0394).
//!
//! The agent asks for a capture with `capture start`; the person begins it
//! on the engine's own page; the engine opens a watching tab in a window of
//! its own browser, on the surface's address, and sends nothing after that.
//! The person is a script of the test application, which every page carries
//! while the test has set it: it opens the page that asks for its rows by
//! `POST` twice, the summaries of two orders, whose script reads by `GET`,
//! and the form of a line item, where it saves once and sends one search
//! whose body names a planted credential. The agent ends the capture with
//! `capture stop`; the findings are read with `finding list` and `finding
//! describe`; its answer is the reference of the report of the scout its
//! findings went through (decision 0400), which `scout report` reads.
//!
//! What the test asks of it: the read by `GET` the pages made twice is
//! drafted, held, as a page request and a read; the search behind `POST`
//! is drafted, held, as a page request with the question in place of its
//! effect, its body's schema closed and without a value, and no read; the
//! save is stored once by the application and drafted as nothing; nothing
//! is drafted outside the holding folder; the application heard nothing
//! the engine did not open itself; and the planted credential is in no
//! file under the engine's home or the project.
//!
//! A window needs a screen: the engine runs in a child process of this test
//! binary with the display of a virtual screen of its own. Where no screen
//! can be had the test says so and passes, unless `A2M_REQUIRE_DESKTOP=1`.

#![cfg(feature = "pack-web")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use a2m_actions::{BoxFuture, Paths, PersonSurface};
use a2m_core::Finding;
use a2m_local::{Availability, PresencePrompt, PromptAnswer, PromptName, PromptText, StopReason};
use a2m_pack_web_browser::test_support::{Screen, screen_required};
use anything2mcp::{EngineOptions, LocalEngine, PASSPHRASE_VARIABLE};
use common::{Folder, IN_PROCESS_VARIABLE, PASSPHRASE, Surface, USER};
use example_app::harness::TestApp;
use example_app::person::WalkStep;
use serde_json::{Value as Json, json};

/// A made-up credential, stored in the vault, that the person types into a
/// form and that names a field of a body. A plain word, so that only the
/// redactor, and no rule of form, can tell it is one.
const PLANTED: &str = "examplecapturedword";

const ROWS: &str = "/cases/rows-by-post";
const ROWS_SEARCH: &str = "/api/cases/rows/search";
const FIRST: &str = "/orders/A-100/summary";
const SECOND: &str = "/orders/A-101/summary";
const FORM: &str = "/orders/A-100/items/L-101";
const ITEM: &str = "/api/orders/A-100/items/L-101";
const LAST: &str = "/orders";

/// The child test that runs with a display.
const WINDOW_CHILD: &str = "capture_use::a_person_s_use_is_captured_in_a_watching_tab_and_drafted_held_on_the_display_it_is_given";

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

/// The person's machine, and every text a command printed.
struct Desk {
    home: Folder,
    project: Folder,
    printed: std::sync::Mutex<Vec<String>>,
}

impl Desk {
    /// A machine whose project holds one target, `example`, with one web
    /// surface at the address of `app`.
    fn new(app: &TestApp) -> Self {
        let home = Folder::new("capture-use-home");
        let paths = Paths::under(home.path());
        std::fs::create_dir_all(&paths.installation_config).unwrap();
        std::fs::create_dir_all(&paths.profiles).unwrap();
        std::fs::write(
            paths.installation_config.join("settings.toml"),
            "[vault]\nbackend = \"passphrase\"\n",
        )
        .unwrap();
        let project = Folder::new("capture-use");
        let target = project.path().join("targets").join("example");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(project.path().join("anything2mcp.toml"), "").unwrap();
        std::fs::write(
            target.join("target.yaml"),
            format!(
                "schema_version: 1\ntarget: example\ntitle: Example orders\nsurfaces:\n  app:\n    kind: web\n    origin: \"{}\"\nenvironments:\n  test:\n    kind: test\ndefault_environment: test\nenvironment: {{locale: en-US, timezone: UTC}}\ndrift_risk: low\n",
                app.url("").trim_end_matches('/')
            ),
        )
        .unwrap();
        Self {
            home,
            project,
            printed: std::sync::Mutex::new(Vec::new()),
        }
    }

    fn environment(&self) -> BTreeMap<String, String> {
        BTreeMap::from([
            (
                "A2M_HOME".to_owned(),
                self.home.path().display().to_string(),
            ),
            ("USER".to_owned(), USER.to_owned()),
            (PASSPHRASE_VARIABLE.to_owned(), PASSPHRASE.to_owned()),
        ])
    }

    /// The real program, run in the project folder as an agent runs it.
    fn program(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_anything2mcp"));
        command
            .arg("--json")
            .args(args)
            .current_dir(self.project.path())
            .env_remove(PASSPHRASE_VARIABLE)
            .env("A2M_HOME", self.home.path())
            .env("USER", USER)
            .env(IN_PROCESS_VARIABLE, "true")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        command
    }

    /// Runs a command to its end; gives its exit code and its object, and
    /// keeps everything it printed.
    async fn run(&self, args: &[&str]) -> (Option<i32>, Json) {
        let mut command = self.program(args);
        let done: Output = tokio::task::spawn_blocking(move || command.output().unwrap())
            .await
            .unwrap();
        let stdout = String::from_utf8_lossy(&done.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
        let object = serde_json::from_str(&stdout).unwrap_or_else(|_| {
            panic!(
                "`{}` printed no single object: {stdout} / {stderr}",
                args.join(" ")
            )
        });
        self.printed.lock().unwrap().extend([stdout, stderr]);
        (done.status.code(), object)
    }

    async fn ok(&self, args: &[&str]) -> Json {
        let (code, object) = self.run(args).await;
        assert_eq!(code, Some(0), "`{}`: {object}", args.join(" "));
        object
    }

    /// The engine as `serve` starts it in this project.
    async fn engine(&self, prompt: &Arc<Passed>) -> LocalEngine {
        let mut options = EngineOptions::of_machine(
            Paths::under(self.home.path()),
            self.environment(),
            Surface::new() as Arc<dyn PersonSurface>,
        );
        options.project = Some(self.project.path().to_path_buf());
        LocalEngine::start(options, Arc::clone(prompt) as Arc<dyn PresencePrompt>)
            .await
            .unwrap()
    }
}

/// An HTTP client for the engine's own page, as the person's browser.
fn browser() -> reqwest::Client {
    a2m_auth::tls::client_builder(&a2m_auth::tls::Trust::system().unwrap())
        .no_proxy()
        .build()
        .unwrap()
}

/// The page's one-time value.
fn once_of(page: &str) -> String {
    let marker = "name=\"once\" value=\"";
    let from = page.find(marker).unwrap() + marker.len();
    page[from..from + page[from..].find('"').unwrap()].to_owned()
}

/// Every file under a folder, as text.
fn texts_under(folder: &Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    let Ok(listing) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in listing {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts_under(&path, out);
        } else if let Ok(bytes) = std::fs::read(&path) {
            out.push((path, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
}

/// The lines the application heard, each with how often.
fn counted(lines: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for line in lines {
        *out.entry(line).or_insert(0) += 1;
    }
    out
}

/// A page the person opens and reads once it says it has loaded.
fn visit(path: &str) -> [WalkStep; 3] {
    [
        WalkStep::Go(path.to_owned()),
        WalkStep::WaitFor {
            id: "state".to_owned(),
            text: "Loaded.".to_owned(),
        },
        WalkStep::Linger(LINGER),
    ]
}

/// How long the person looks at each page, in milliseconds, before they
/// move on: long enough for the watching tab to see the page's own requests
/// end and take its snapshot.
const LINGER: u64 = 3000;

/// What the person does in the window, from the page the engine opened.
/// The second summary shows a picture that is answered only after the
/// person has moved on, so its page is never quiet while they read it: its
/// screen's snapshot is missed, and its request is still put to it.
fn walk() -> Vec<WalkStep> {
    let mut steps = vec![WalkStep::Linger(LINGER)];
    for page in [ROWS, FIRST, ROWS, &format!("{SECOND}?picture=slow")] {
        steps.extend(visit(page));
    }
    steps.extend([
        WalkStep::Go(FORM.to_owned()),
        WalkStep::Linger(LINGER),
        WalkStep::Type {
            form: "line-item".to_owned(),
            field: "description".to_owned(),
            text: format!("Seen in the capture {PLANTED}"),
        },
        WalkStep::Submit("line-item".to_owned()),
        WalkStep::WaitFor {
            id: "status".to_owned(),
            text: "Saved.".to_owned(),
        },
        WalkStep::PostJson {
            to: ROWS_SEARCH.to_owned(),
            body: json!({"status": "open", "op": "search", PLANTED: "named"}),
        },
        WalkStep::Linger(LINGER),
        WalkStep::Go(LAST.to_owned()),
        WalkStep::Linger(LINGER),
    ]);
    steps
}

/// Runs the child test `child` of this binary with the display of a virtual
/// screen of its own, as a window needs one. Where no screen can be had the
/// test says so and passes, unless `A2M_REQUIRE_DESKTOP=1`.
fn on_a_display(child: &str) {
    let screen = match Screen::start() {
        Ok(screen) => screen,
        Err(why) if !screen_required() => {
            eprintln!("NOT RUN, no screen on this machine: {why}");
            return;
        }
        Err(why) => panic!("no screen, and A2M_REQUIRE_DESKTOP=1 says one must be had: {why}"),
    };
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args([
        child,
        "--exact",
        "--ignored",
        "--test-threads=1",
        "--nocapture",
    ]);
    command.env_remove("WAYLAND_DISPLAY");
    match screen.display() {
        Some(display) => command.env("DISPLAY", display),
        None => command.env_remove("DISPLAY"),
    };
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "the child did not capture the person's use:\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A person uses the application in a watching tab through the product,
/// and what was captured is drafted, held. A window needs a screen: the
/// engine runs in a child process of this test binary with the display of
/// a virtual screen of its own. Where no screen can be had the test says so
/// and passes, unless `A2M_REQUIRE_DESKTOP=1`.
#[test]
fn a_person_s_use_is_captured_in_a_watching_tab_and_drafted_held() {
    on_a_display(WINDOW_CHILD);
}

/// Run only by the test above, in a child process that has a display.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run by `a_person_s_use_is_captured_in_a_watching_tab_and_drafted_held` in a child process"]
async fn a_person_s_use_is_captured_in_a_watching_tab_and_drafted_held_on_the_display_it_is_given()
{
    let app = TestApp::start().await.unwrap();
    let desk = Desk::new(&app);
    let prompt = Arc::new(Passed(AtomicU32::new(0)));
    let local = desk.engine(&prompt).await;
    let serving = tokio::spawn(local.serve());
    let http = browser();

    // The credential is the vault's, so the redactor knows it.
    desk.ok(&["secret", "set", "example/planted", "--value", PLANTED])
        .await;
    app.set_person_walk(&walk()).await.unwrap();
    let before = app.seen().await.unwrap();

    // The agent asks for a capture. It waits for its person, on the
    // engine's page, and nothing is opened yet.
    let (code, asked) = desk.run(&["capture", "start", "example"]).await;
    assert_eq!(code, Some(3), "{asked}");
    assert_eq!(asked["result"]["state"], "asked", "{asked}");
    let link = asked["result"]["link"].as_str().unwrap().to_owned();
    assert_eq!(app.seen().await.unwrap(), before);

    // The person begins it on the page, past the prompt. The engine opens
    // the watching tab on the surface's address, and the person's walk
    // starts there.
    let text = http.get(&link).send().await.unwrap().text().await.unwrap();
    assert!(text.contains("What is kept"), "{text}");
    let origin = link[..link.find("/act/").unwrap()].to_owned();
    let said = http
        .post(format!("{link}/confirm"))
        .header("origin", &origin)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("once={}", once_of(&text)))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(said.contains("Stop recording"), "{said}");

    // The walk ends at the list of orders, after the save.
    let last = format!("GET {LAST}");
    let saved = format!("PUT {ITEM}");
    let walked = tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            let heard = app.seen().await.unwrap();
            let at_save = heard.iter().position(|line| *line == saved);
            if at_save.is_some_and(|at| heard[at..].contains(&last)) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;
    assert!(walked.is_ok(), "the person's walk did not end");

    // The agent ends the capture. What was found is stored.
    let stopped = desk.ok(&["capture", "stop", "example"]).await;
    let stopped = &stopped["result"];
    assert_eq!(stopped["state"], "ended", "{stopped}");
    assert_eq!(stopped["ended_by"], "asked", "{stopped}");
    assert!(stopped["findings"].as_u64().unwrap() > 0, "{stopped}");

    // The capture ended as a scout does: its findings went through the
    // scout's stages, and the answer is the report's reference, which
    // `scout report` reads (decision 0400).
    assert_eq!(stopped["report"]["state"], "finished", "{stopped}");
    let scout = stopped["report"]["scout_id"].as_str().unwrap().to_owned();
    let read = desk
        .ok(&["scout", "report", "example", "--scout", &scout])
        .await;
    let report = read["result"].clone();
    assert_eq!(
        report["report_hash"], stopped["report"]["report_hash"],
        "{report}"
    );
    let content = &report["content"];
    assert_eq!(content["capture"]["coverage"], "partial", "{report}");
    assert_eq!(content["surfaces"][0]["observed_by"], "person", "{report}");

    // The findings, as the product lists and describes them.
    let listed = desk
        .ok(&["finding", "list", "example", "--limit", "200"])
        .await;
    let mut findings: Vec<Finding> = Vec::new();
    for one in listed["result"]["findings"].as_array().unwrap() {
        let id = one["id"].as_str().unwrap();
        let described = desk
            .ok(&["finding", "describe", id, "--target", "example"])
            .await;
        findings.push(serde_json::from_value(described["result"]["finding"].clone()).unwrap());
    }
    let kinds: Vec<&str> = findings.iter().map(|one| one.kind().as_str()).collect();
    for kind in ["exchange", "screen", "endpoint"] {
        assert!(kinds.contains(&kind), "{kind}: {kinds:?}");
    }

    // The inference is run again over the capture's stored recordings
    // (package E2d): the held drafts the scout wrote are taken away, and
    // `endpoints infer` gives the endpoints by structure and drafts them
    // again, held, with nothing sent to the application.
    let folder = desk.project.path().join("targets").join("example");
    let held_by_scout =
        std::fs::read_to_string(folder.join("held/page_requests/api_orders_totals.yaml")).unwrap();
    std::fs::remove_dir_all(folder.join("held")).unwrap();
    let heard_before_infer = app.seen().await.unwrap();
    let inferred = desk
        .ok(&["endpoints", "infer", "example", "--scout", &scout])
        .await;
    let inferred = &inferred["result"];
    assert_eq!(inferred["scout_id"], scout.as_str(), "{inferred}");
    assert_eq!(inferred["from"], "capture", "{inferred}");
    assert!(inferred["exchanges"].as_u64().unwrap() > 0, "{inferred}");
    let endpoints: Vec<Json> = inferred["endpoints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| serde_json::from_str(one["found"]["untrusted"].as_str().unwrap()).unwrap())
        .collect();
    // The search behind `POST`, by structure: its path, the names and kinds
    // of its body, each seen in all three requests, and no value.
    let search = endpoints
        .iter()
        .find(|one| one["method"] == "POST" && one["path"] == ROWS_SEARCH)
        .unwrap_or_else(|| panic!("no endpoint of the search: {inferred}"));
    assert_eq!(search["seen"], 3, "{search}");
    assert_eq!(
        search["request"]["fields"]["op"]["type"], "text",
        "{search}"
    );
    assert_eq!(
        search["request"]["fields"]["op"]["seen_in_all"], 3,
        "{search}"
    );
    // Two orders' totals, each its own path: a short key is not a
    // parameter by its form, and tier two is not asked (decision 0322).
    let totals = endpoints
        .iter()
        .filter(|one| one["method"] == "GET" && one["path"].as_str().unwrap().ends_with("/totals"))
        .count();
    assert_eq!(totals, 2, "{inferred}");
    let again: Vec<&str> = inferred["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();
    for file in [
        "held/page_requests/api_orders_totals.yaml",
        "held/operations/api_orders_totals_request.yaml",
        "held/page_requests/api_cases_rows_search.yaml",
    ] {
        assert!(again.contains(&file), "{file}: {inferred}");
    }
    // The same recordings draft the same file.
    assert_eq!(
        std::fs::read_to_string(folder.join("held/page_requests/api_orders_totals.yaml")).unwrap(),
        held_by_scout
    );
    assert_eq!(inferred["drafted"]["written"], json!([]), "{inferred}");
    assert_eq!(app.seen().await.unwrap(), heard_before_infer);

    let (code, _) = desk.run(&["engine", "stop"]).await;
    assert_eq!(code, Some(0));
    assert_eq!(serving.await.unwrap(), StopReason::Asked);

    // The save was the person's: stored once, and nothing archived.
    assert_eq!(app.write_count("A-100", "L-101").await.unwrap(), 1);
    let rows = app.case_rows().await.unwrap();
    assert!(
        rows.received.iter().all(|op| op != "archive"),
        "{:?}",
        rows.received
    );

    // The application heard the address the engine opened and what the
    // person did, and nothing of the engine's own.
    let mut heard = app.seen().await.unwrap();
    heard.drain(..before.len());
    let mut expected = vec!["GET /".to_owned(), format!("GET {LAST}")];
    for page in [ROWS, FIRST, ROWS, SECOND] {
        expected.push(format!("GET {page}"));
    }
    expected.extend([
        format!("POST {ROWS_SEARCH}"),
        format!("POST {ROWS_SEARCH}"),
        "GET /api/orders/A-100/totals".to_owned(),
        "GET /api/orders/A-101/totals".to_owned(),
        "GET /pictures/slow".to_owned(),
        format!("GET {FORM}"),
        format!("PUT {ITEM}"),
        format!("POST {ROWS_SEARCH}"),
        format!("GET {LAST}"),
    ]);
    assert_eq!(counted(heard), counted(expected));

    // Drafted by the rules of the engine's own registry, into the target,
    // by the scout of the capture.
    let held: Vec<&str> = content["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap())
        .collect();

    // Every draft from a capture waits in the holding folder, and nothing
    // was tried: a held draft is not.
    assert_eq!(content["drafted"]["written"], json!([]), "{report}");
    assert_eq!(content["tried"]["tools"], json!([]), "{report}");

    // The read by `GET` the pages of two orders made, each once: one page
    // request and one read over it, both held.
    for file in [
        "held/page_requests/api_orders_totals.yaml",
        "held/operations/api_orders_totals_request.yaml",
    ] {
        // The whole report and every finding's kind and subject, so that a
        // capture that missed an exchange names which one (macOS, 2026-11-25).
        let seen: Vec<String> = findings
            .iter()
            .map(|one| format!("{} {:?}", one.kind().as_str(), one.subject()))
            .collect();
        assert!(
            held.contains(&file),
            "{file}: {held:?}\nfindings: {seen:#?}\nreport: {report}"
        );
    }
    let totals =
        std::fs::read_to_string(folder.join("held/page_requests/api_orders_totals.yaml")).unwrap();
    assert!(totals.contains("method: \"GET\""), "{totals}");
    assert!(
        totals.contains("page: \"/orders/{order_id}/summary\""),
        "{totals}"
    );

    // The search behind `POST`, seen twice in one shape: a page request
    // with the question in place of its effect, a closed body with no
    // value, and no read.
    let search_file = "held/page_requests/api_cases_rows_search.yaml";
    assert!(held.contains(&search_file), "{held:?}");
    let search = std::fs::read_to_string(folder.join(search_file)).unwrap();
    assert!(search.contains("method: \"POST\""), "{search}");
    assert!(search.contains(&format!("page: \"{ROWS}\"")), "{search}");
    assert!(search.contains("additionalProperties: false"), "{search}");
    assert!(search.contains("op:"), "{search}");
    assert!(search.contains("status:"), "{search}");
    // The drafter writes neither the person's word nor a value.
    let keys: Vec<&str> = search
        .lines()
        .map(|line| line.trim_start().split(':').next().unwrap_or_default())
        .collect();
    assert!(!keys.contains(&"read_asserted"), "{search}");
    assert!(!keys.contains(&"enum"), "{search}");
    assert!(search.contains("effect: {open_question:"), "{search}");
    assert!(
        search.contains("is not evidence that a request of this shape never does"),
        "{search}"
    );
    assert!(
        held.iter()
            .all(|file| !(file.starts_with("held/operations/") && file.contains("rows_search"))),
        "{held:?}"
    );

    // The save, seen once, is drafted as nothing, and said to be.
    let mut drafted = Vec::new();
    texts_under(&folder, &mut drafted);
    for (path, text) in &drafted {
        assert!(!text.contains("/items/"), "{}: {text}", path.display());
        assert!(
            !text.contains("method: \"PUT\""),
            "{}: {text}",
            path.display()
        );
    }
    assert!(
        content["drafted"]["not_drafted"]
            .as_array()
            .unwrap()
            .iter()
            .any(|left| left["reason"].as_str().unwrap().contains("seen once")),
        "{report}"
    );

    // The credential is in nothing a command printed, and in no file under
    // the engine's home or the project.
    for printed in desk.printed.lock().unwrap().iter() {
        assert!(!printed.contains(PLANTED), "{printed}");
    }
    let mut files = Vec::new();
    texts_under(desk.home.path(), &mut files);
    texts_under(desk.project.path(), &mut files);
    for (path, text) in &files {
        assert!(!text.contains(PLANTED), "{}", path.display());
    }
}

/// The agent asks for a capture, and the person begins it on the engine's
/// page, past the prompt.
async fn begun(desk: &Desk, http: &reqwest::Client) {
    let (code, asked) = desk.run(&["capture", "start", "example"]).await;
    assert_eq!(code, Some(3), "{asked}");
    let link = asked["result"]["link"].as_str().unwrap().to_owned();
    let text = http.get(&link).send().await.unwrap().text().await.unwrap();
    let origin = link[..link.find("/act/").unwrap()].to_owned();
    let said = http
        .post(format!("{link}/confirm"))
        .header("origin", &origin)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("once={}", once_of(&text)))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(said.contains("Stop recording"), "{said}");
}

/// Waits until the application has heard `line` `times` times.
async fn heard(app: &TestApp, line: &str, times: usize) {
    let waited = tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            let heard = app.seen().await.unwrap();
            if heard.iter().filter(|one| *one == line).count() >= times {
                return;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;
    assert!(
        waited.is_ok(),
        "the person's walk did not reach `{line}` {times} times"
    );
}

/// The agent ends the capture; what it drafted, by the scout report.
async fn stopped(desk: &Desk) -> Json {
    let stopped = desk.ok(&["capture", "stop", "example"]).await;
    let stopped = &stopped["result"];
    assert_eq!(stopped["state"], "ended", "{stopped}");
    let scout = stopped["report"]["scout_id"].as_str().unwrap().to_owned();
    let read = desk
        .ok(&["scout", "report", "example", "--scout", &scout])
        .await;
    read["result"]["content"].clone()
}

/// The person's release of one held draft: each line that holds an open
/// question is given the answer of its key, and the file is moved to its
/// place (decision 0298, point 5).
fn release(folder: &Path, held: &str, answers: &[(&str, &str)]) {
    let from = folder.join(held);
    let text = std::fs::read_to_string(&from).unwrap();
    let mut out = String::new();
    for line in text.lines() {
        let key = line.trim_start().split(':').next().unwrap_or_default();
        if line.contains("open_question") {
            let indent = &line[..line.len() - line.trim_start().len()];
            let answer = answers
                .iter()
                .find(|(asked, _)| *asked == key)
                .unwrap_or_else(|| panic!("no answer for `{key}`: {text}"))
                .1;
            out.push_str(&format!("{indent}{key}: {answer}\n"));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    let to = folder.join(held.strip_prefix("held/").unwrap());
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::write(&to, out).unwrap();
    std::fs::remove_file(&from).unwrap();
}

const LISTED: &str = "/orders/listed";
const LIST_READ: &str = "example_orders_listed_items_list";
const RECORD_READ: &str = "example_orders_record_get";
const PAGES_CHILD: &str = "capture_use::a_person_s_use_of_pages_drawn_on_the_server_drafts_a_list_and_a_record_held_that_a_person_releases_and_tries_on_the_display_it_is_given";
const KEPT_CHILD: &str = "capture_use::a_person_s_two_visits_to_a_page_that_keeps_its_state_draft_its_unnamed_table_and_its_held_request_on_the_display_it_is_given";

/// A person's use of a list of links and of two records headed by their
/// values, through the product (decision 0473): both reads are drafted
/// held, a person releases them, and a try of each returns what the
/// application holds.
#[test]
fn a_person_s_use_of_pages_drawn_on_the_server_drafts_a_list_and_a_record_held_that_a_person_releases_and_tries()
 {
    on_a_display(PAGES_CHILD);
}

/// Run only by the test above, in a child process that has a display.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run by its test of the same name in a child process"]
async fn a_person_s_use_of_pages_drawn_on_the_server_drafts_a_list_and_a_record_held_that_a_person_releases_and_tries_on_the_display_it_is_given()
 {
    let app = TestApp::start().await.unwrap();
    let desk = Desk::new(&app);
    let prompt = Arc::new(Passed(AtomicU32::new(0)));
    let local = desk.engine(&prompt).await;
    let serving = tokio::spawn(local.serve());
    let http = browser();
    let mut steps = vec![WalkStep::Linger(LINGER)];
    for page in [
        LISTED,
        "/orders/A-100/record",
        LISTED,
        "/orders/A-101/record",
        LISTED,
    ] {
        steps.extend([WalkStep::Go(page.to_owned()), WalkStep::Linger(LINGER)]);
    }
    app.set_person_walk(&steps).await.unwrap();
    begun(&desk, &http).await;
    heard(&app, &format!("GET {LISTED}"), 3).await;
    let content = stopped(&desk).await;

    // Both reads are drafted held, each with its screen.
    let held: Vec<String> = content["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap().to_owned())
        .collect();
    let files = [
        "held/screens/orders_listed_items.yaml",
        "held/operations/orders_listed_items_list.yaml",
        "held/screens/orders_record.yaml",
        "held/operations/orders_record_get.yaml",
    ];
    for file in files {
        assert!(held.iter().any(|one| one == file), "{file}: {held:?}");
    }
    assert_eq!(content["drafted"]["written"], json!([]), "{content}");
    let folder = desk.project.path().join("targets").join("example");
    let list = std::fs::read_to_string(folder.join(files[0])).unwrap();
    assert!(list.contains("gives the list no accessible name"), "{list}");
    let record = std::fs::read_to_string(folder.join(files[2])).unwrap();
    assert!(
        record.contains("url: \"/orders/{order_id}/record\""),
        "{record}"
    );
    assert!(
        record.contains("the heading is the record's own value"),
        "{record}"
    );

    // The person answers each question with what the question names, and
    // releases the drafts.
    let ready = "{visible: {role: main, name: \"\"}}";
    release(
        &folder,
        files[0],
        &[("ready", ready), ("locate", "[{role: list, name: \"\"}]")],
    );
    release(
        &folder,
        files[2],
        &[("ready", ready), ("locate", "[{heading: 1}]")],
    );
    release(&folder, files[1], &[]);
    release(&folder, files[3], &[]);

    // Each read, tried, returns what the application holds.
    let tried = desk
        .ok(&["draft", "try", "example", "--tool", LIST_READ])
        .await;
    assert_eq!(tried["result"]["status"], "completed", "{tried}");
    let ids: Vec<Json> = app
        .stored_orders()
        .await
        .unwrap()
        .iter()
        .map(|order| json!(order.order_id))
        .collect();
    assert_eq!(tried["result"]["result"]["items"], json!(ids), "{tried}");
    let order = app.stored_order("A-102").await.unwrap().unwrap();
    let tried = desk
        .ok(&[
            "draft",
            "try",
            "example",
            "--tool",
            RECORD_READ,
            "--input",
            r#"{"order_id": "A-102"}"#,
        ])
        .await;
    assert_eq!(tried["result"]["status"], "completed", "{tried}");
    assert_eq!(
        tried["result"]["result"]["heading"],
        json!(order.customer),
        "{tried}"
    );
    assert_eq!(
        tried["result"]["result"]["values"],
        json!([
            order.order_id,
            example_app::listed::status_words(order.status)
        ]),
        "{tried}"
    );

    let (code, _) = desk.run(&["engine", "stop"]).await;
    assert_eq!(code, Some(0));
    assert_eq!(serving.await.unwrap(), StopReason::Asked);
    // Nothing was written.
    assert!(app.writes().await.unwrap().is_empty());
}

/// Two visits of a person to a page whose table has no name and whose
/// request adds what the browser kept after the first visit, through the
/// product (decision 0474): the table's read and the page request are
/// drafted held.
#[test]
fn a_person_s_two_visits_to_a_page_that_keeps_its_state_draft_its_unnamed_table_and_its_held_request()
 {
    on_a_display(KEPT_CHILD);
}

/// Run only by the test above, in a child process that has a display.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run by its test of the same name in a child process"]
async fn a_person_s_two_visits_to_a_page_that_keeps_its_state_draft_its_unnamed_table_and_its_held_request_on_the_display_it_is_given()
 {
    const KEPT: &str = "/cases/rows-kept";
    let app = TestApp::start().await.unwrap();
    let desk = Desk::new(&app);
    let prompt = Arc::new(Passed(AtomicU32::new(0)));
    let local = desk.engine(&prompt).await;
    let serving = tokio::spawn(local.serve());
    let http = browser();
    let mut steps = vec![WalkStep::Linger(LINGER)];
    for _ in 0..2 {
        steps.extend(visit(KEPT));
        steps.extend([WalkStep::Go(LAST.to_owned()), WalkStep::Linger(LINGER)]);
    }
    app.set_person_walk(&steps).await.unwrap();
    begun(&desk, &http).await;
    // The surface's address leads to the list of orders first; the walk
    // ends there after its second visit.
    heard(&app, "POST /api/cases/rows/kept", 2).await;
    heard(&app, &format!("GET {LAST}"), 3).await;
    let content = stopped(&desk).await;
    let (code, _) = desk.run(&["engine", "stop"]).await;
    assert_eq!(code, Some(0));
    assert_eq!(serving.await.unwrap(), StopReason::Asked);
    assert_eq!(
        counted(app.seen().await.unwrap())
            .get("POST /api/cases/rows/kept")
            .copied(),
        Some(2)
    );

    let held: Vec<String> = content["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap().to_owned())
        .collect();
    let folder = desk.project.path().join("targets").join("example");
    // The table with no name, by its headings as a person reads them.
    for file in [
        "held/screens/cases_rows_kept_table.yaml",
        "held/operations/cases_rows_kept_table_list.yaml",
        "held/page_requests/api_cases_rows_kept.yaml",
    ] {
        assert!(held.iter().any(|one| one == file), "{file}: {held:?}");
    }
    let screen =
        std::fs::read_to_string(folder.join("held/screens/cases_rows_kept_table.yaml")).unwrap();
    assert!(
        screen.contains("  header:\n    - \"Order\"\n    - \"Customer\"\n"),
        "{screen}"
    );
    assert!(!screen.contains("Activate"), "{screen}");
    // The page's request, seen twice and counted in one shape: held, with
    // its effect asked and every field of the later body in its schema.
    let request =
        std::fs::read_to_string(folder.join("held/page_requests/api_cases_rows_kept.yaml"))
            .unwrap();
    assert!(request.contains("method: \"POST\""), "{request}");
    assert!(request.contains("effect: {open_question:"), "{request}");
    assert!(request.contains("additionalProperties: false"), "{request}");
    for field in ["draw:", "start:", "length:", "order:"] {
        assert!(request.contains(field), "{field}: {request}");
    }
}

const ASSERTED_CHILD: &str = "capture_use::a_person_asserts_the_held_request_of_a_captured_page_confirms_it_and_its_read_is_tried_made_ready_and_published_on_the_display_it_is_given";
const CASES_READ: &str = "example_cases_rows_by_post_cases_list";

/// The person's press on the engine's page at `link`, past the prompt:
/// what the page said after.
async fn pressed(http: &reqwest::Client, link: &str) -> String {
    let text = http.get(link).send().await.unwrap().text().await.unwrap();
    let origin = link[..link.find("/act/").unwrap()].to_owned();
    http.post(format!("{link}/confirm"))
        .header("origin", &origin)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("once={}", once_of(&text)))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap()
}

/// The person's release of the held page request: its question answered
/// with their assertion, `effect: read` and `read_asserted: true`, the
/// values of the body that read named under `enum`, and the field every
/// answer holds named `required` (decisions 0392, point 4, and 0298).
fn assert_and_release(folder: &Path, held: &str) {
    let from = folder.join(held);
    let text = std::fs::read_to_string(&from).unwrap();
    let mut out = String::new();
    for line in text.lines() {
        let key = line.trim_start().split(':').next().unwrap_or_default();
        match key {
            "effect" if line.contains("open_question") => {
                out.push_str("effect: read\nread_asserted: true\n");
            }
            "required" if line.contains("open_question") => {
                out.push_str("  required: [rows]\n");
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    for (field, value) in [("op", "search"), ("status", "open")] {
        let shape = format!("    {field}:\n      type: \"string\"\n");
        assert!(out.contains(&shape), "{field}: {out}");
        out = out.replace(&shape, &format!("{shape}      enum: [\"{value}\"]\n"));
    }
    let to = folder.join(held.strip_prefix("held/").unwrap());
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::write(&to, out).unwrap();
    std::fs::remove_file(&from).unwrap();
}

/// The test application's case 39 from a capture to a published read
/// (decision 0475): a person's two visits are captured and drafted held;
/// the person asserts the page's search and releases the drafts; the try
/// stops until the person confirms the assertion on the engine's page;
/// then the try reads the rows, `draft ready` records, promotes, and asks
/// for the publish, the person publishes, and the call reads the rows. No
/// file is written by hand but the person's release of the held drafts.
#[test]
fn a_person_asserts_the_held_request_of_a_captured_page_confirms_it_and_its_read_is_tried_made_ready_and_published()
 {
    on_a_display(ASSERTED_CHILD);
}

/// Run only by the test above, in a child process that has a display.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run by its test of the same name in a child process"]
async fn a_person_asserts_the_held_request_of_a_captured_page_confirms_it_and_its_read_is_tried_made_ready_and_published_on_the_display_it_is_given()
 {
    let app = TestApp::start().await.unwrap();
    let seeded = app.case_rows().await.unwrap();
    let desk = Desk::new(&app);
    let prompt = Arc::new(Passed(AtomicU32::new(0)));
    let local = desk.engine(&prompt).await;
    let serving = tokio::spawn(local.serve());
    let http = browser();
    let mut steps = vec![WalkStep::Linger(LINGER)];
    for _ in 0..2 {
        steps.extend(visit(ROWS));
        steps.extend([WalkStep::Go(LAST.to_owned()), WalkStep::Linger(LINGER)]);
    }
    app.set_person_walk(&steps).await.unwrap();
    begun(&desk, &http).await;
    heard(&app, &format!("POST {ROWS_SEARCH}"), 2).await;
    heard(&app, &format!("GET {LAST}"), 3).await;
    let content = stopped(&desk).await;
    let searched = app.case_rows().await.unwrap().received.len();

    // The page request and the table's read, drafted held.
    let held: Vec<String> = content["drafted"]["held_back"]
        .as_array()
        .unwrap()
        .iter()
        .map(|path| path.as_str().unwrap().to_owned())
        .collect();
    let files = [
        "held/page_requests/api_cases_rows_search.yaml",
        "held/screens/cases_rows_by_post_cases.yaml",
        "held/operations/cases_rows_by_post_cases_list.yaml",
    ];
    for file in files {
        assert!(held.iter().any(|one| one == file), "{file}: {held:?}");
    }
    let folder = desk.project.path().join("targets").join("example");

    // The person asserts the search and releases the three drafts; the
    // screen's one question is what shows the page is ready.
    assert_and_release(&folder, files[0]);
    release(
        &folder,
        files[1],
        &[("ready", "{visible: {text: \"Loaded.\"}}")],
    );
    release(&folder, files[2], &[]);
    let asserted =
        std::fs::read_to_string(folder.join("page_requests/api_cases_rows_search.yaml")).unwrap();
    assert!(asserted.contains("read_asserted: true"), "{asserted}");

    // The try stops: the assertion is in a file, and a file is no
    // person's act. Its next step names the confirmation.
    let refused = |tried: &Json| {
        assert_eq!(tried["result"]["status"], "failed", "{tried}");
        let failure = tried["result"]["failure"].to_string() + &tried["error"].to_string();
        assert!(failure.contains("page_write_refused"), "{tried}");
        assert!(failure.contains("assertion.confirm"), "{tried}");
    };
    let (_, tried) = desk
        .run(&["draft", "try", "example", "--tool", CASES_READ])
        .await;
    refused(&tried);

    // The agent asks for the confirmation: the person's page waits, and
    // until the person presses the try still stops.
    let (code, asked) = desk.run(&["assertion", "confirm", "example"]).await;
    assert_eq!(code, Some(3), "{asked}");
    assert_eq!(asked["result"]["state"], "needs_person", "{asked}");
    let link = asked["result"]["link"].as_str().unwrap().to_owned();
    let (_, tried) = desk
        .run(&["draft", "try", "example", "--tool", CASES_READ])
        .await;
    refused(&tried);
    assert_eq!(prompt.0.load(Ordering::SeqCst), 1, "only the capture's");

    // The page names the request as the publish page does, and what the
    // press lets.
    let page = http.get(&link).send().await.unwrap().text().await.unwrap();
    for words in [
        "assertion.confirm",
        "/api/cases/rows/search",
        "`op`, a `string`, one of `search`",
        "`status`, a `string`, one of `open`",
        "the only evidence that this request changes nothing",
        "an environment of kind `test`",
    ] {
        assert!(
            page.contains(&words.replace('`', "&#96;")) || page.contains(words),
            "{words}: {page}"
        );
    }
    let said = pressed(&http, &link).await;
    assert!(said.contains("was carried out as you, once"), "{said}");
    assert_eq!(prompt.0.load(Ordering::SeqCst), 2);

    // The try reads the open rows the application holds.
    let open: Vec<Json> = seeded
        .rows
        .iter()
        .filter(|row| row.status == "open")
        .map(|row| json!(row.case_id))
        .collect();
    assert_eq!(open.len(), 2);
    let tried = desk
        .ok(&["draft", "try", "example", "--tool", CASES_READ])
        .await;
    assert_eq!(tried["result"]["status"], "completed", "{tried}");
    assert_eq!(tried["result"]["result"]["case"], json!(open), "{tried}");

    // `draft ready` records the fixture from a trial, promotes the binding
    // on it, passes the gates, and asks the person to publish.
    let (code, ready) = desk
        .run(&["draft", "ready", "example", "--version", "1.0.0"])
        .await;
    assert_eq!(code, Some(3), "{ready}");
    let result = &ready["result"];
    assert_eq!(result["failed"], json!([]), "{ready}");
    assert_eq!(result["ready"][0]["tool"], CASES_READ, "{ready}");
    assert_eq!(result["ready"][0]["fixture"], "recorded", "{ready}");
    assert_eq!(result["ready"][0]["binding"], "promoted", "{ready}");
    assert_eq!(result["gates"]["passed"], true, "{ready}");
    assert_eq!(result["publish"]["state"], "needs_person", "{ready}");
    let link = result["publish"]["link"].as_str().unwrap().to_owned();
    let said = pressed(&http, &link).await;
    assert!(said.contains("was carried out as you, once"), "{said}");
    assert_eq!(prompt.0.load(Ordering::SeqCst), 3);

    // The published read, called, reads the rows.
    let called = desk
        .ok(&["call", CASES_READ, "--input", &json!({}).to_string()])
        .await;
    assert_eq!(called["result"]["status"], "completed", "{called}");
    assert_eq!(called["result"]["result"]["case"], json!(open), "{called}");

    let (code, _) = desk.run(&["engine", "stop"]).await;
    assert_eq!(code, Some(0));
    assert_eq!(serving.await.unwrap(), StopReason::Asked);

    // The route heard searches and never an archive; no row changed, and
    // nothing was written.
    let after = app.case_rows().await.unwrap();
    assert_eq!(after.rows, seeded.rows);
    assert!(after.received.len() > searched, "{after:?}");
    assert!(after.received.iter().all(|op| op == "search"), "{after:?}");
    assert!(app.writes().await.unwrap().is_empty());
    // No file of the target says `verified` but the one the promote wrote.
    let mut written = Vec::new();
    texts_under(&folder, &mut written);
    let verified: Vec<String> = written
        .iter()
        .filter(|(_, text)| {
            text.contains("status: verified") || text.contains("status: \"verified\"")
        })
        .map(|(path, _)| path.display().to_string())
        .collect();
    assert_eq!(verified.len(), 1, "{verified:?}");
    assert!(
        verified[0].ends_with("cases_rows_by_post_cases_list.yaml"),
        "{verified:?}"
    );
}
