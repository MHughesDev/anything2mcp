//! The vault's root key from a key the host application gives, through the
//! real program (decision 0536). A host starts `serve --host-key-from-stdin`
//! and writes the key on its standard input: the engine opens its vault and
//! a secret stored through it is read after a restart by an engine a command
//! started on demand, which hands the key from its own environment on the
//! same pipe. The wrong key, a key that is not one, and no key each stop by
//! name; and neither key is in any output or any file. The passphrase route
//! is untouched: its own tests (`vault_restart`, `first_run`) still hold it.

#![cfg(all(target_os = "linux", feature = "pack-http"))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use a2m_actions::Paths;
use a2m_local::EngineLock;
use anything2mcp::HOST_KEY_VARIABLE;
use anything2mcp::cli::READY_LINE;
use common::{HOST_KEY, IN_PROCESS_VARIABLE, Machine};
use example_app::harness::{BEARER_TOKEN, TestApp};
use serde_json::Value as Json;

const READ: [&str; 5] = [
    "tool",
    "call",
    "example_order_get",
    "--input",
    r#"{"order_id": "A-100"}"#,
];

/// A made-up key that is not the machine's: 32 other bytes.
const WRONG: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

/// How long a test waits for what should happen at once. Only a failure
/// waits this long.
const PATIENCE: Duration = Duration::from_secs(120);

/// The real program, which starts an engine when it finds none.
fn starting(machine: &Machine, args: &[&str]) -> Command {
    let mut command = machine.program(args);
    command.env_remove(IN_PROCESS_VARIABLE);
    command
}

async fn output(mut command: Command) -> Output {
    tokio::task::spawn_blocking(move || command.output().unwrap())
        .await
        .unwrap()
}

fn object(output: &Output) -> Json {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "not one JSON object: {} / {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

/// Waits until no engine holds the machine's lock.
async fn no_engine(machine: &Machine) {
    let paths = Paths::under(machine.home.path());
    let give_up = tokio::time::Instant::now() + PATIENCE;
    while EngineLock::held(&paths).unwrap() {
        assert!(
            tokio::time::Instant::now() < give_up,
            "an engine still runs"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Stops the engine that runs, and waits until it is gone.
async fn stop(machine: &Machine) {
    let stopped = output(machine.program(&["engine", "stop"])).await;
    assert_eq!(stopped.status.code(), Some(0), "{stopped:?}");
    no_engine(machine).await;
}

fn files_under(folder: &Path, out: &mut Vec<PathBuf>) {
    let Ok(listing) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in listing {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Nothing under the machine's home or its project holds any of `needles`,
/// in either case.
fn in_no_file(machine: &Machine, needles: &[&str]) {
    let mut files = Vec::new();
    files_under(machine.home.path(), &mut files);
    files_under(machine.project.path(), &mut files);
    assert!(!files.is_empty());
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes).to_lowercase();
        for needle in needles {
            assert!(!text.contains(&needle.to_lowercase()), "{}", path.display());
        }
    }
}

/// Neither key, nor the stored secret, is in what a command printed.
fn says_no_key(output: &Output) {
    for stream in [&output.stdout, &output.stderr] {
        let text = String::from_utf8_lossy(stream).to_lowercase();
        for needle in [HOST_KEY, WRONG, BEARER_TOKEN] {
            assert!(!text.contains(&needle.to_lowercase()), "{text}");
        }
    }
}

/// A command that finds no engine, given `key` in its environment, stops
/// by the vault's failure `code` and leaves no engine running.
async fn stops_with(machine: &Machine, key: Option<&str>, code: &str) {
    let mut command = starting(machine, &READ);
    match key {
        Some(key) => command.env(HOST_KEY_VARIABLE, key),
        None => command.env_remove(HOST_KEY_VARIABLE),
    };
    let refused = output(command).await;
    assert_ne!(refused.status.code(), Some(0), "{refused:?}");
    assert_eq!(object(&refused)["error"]["code"], code, "{refused:?}");
    says_no_key(&refused);
    no_engine(machine).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_gives_the_key_on_the_pipe_and_the_vault_opens_again_with_it_alone() {
    let app = TestApp::start().await.unwrap();
    let machine =
        Machine::new("secured", &[("http://127.0.0.1:4010", &app.url(""))]).with_host_key();
    let world = machine.open().await;
    let published = world.person(&["version", "publish", "example"]).await;
    assert_eq!(published.finished.code, 0, "{:?}", published.finished);
    world.close().await;

    // The host starts the engine itself and writes the key on its standard
    // input; the engine's environment holds no key.
    let mut serve = machine.program(&["serve", "--host-key-from-stdin"]);
    serve.env_remove(HOST_KEY_VARIABLE).stdin(Stdio::piped());
    let mut served = serve.spawn().unwrap();
    let mut pipe = served.stdin.take().unwrap();
    pipe.write_all(format!("{HOST_KEY}\n").as_bytes()).unwrap();
    drop(pipe);
    let mut said = BufReader::new(served.stderr.take().unwrap()).lines();
    let heard: Vec<String> = tokio::task::spawn_blocking(move || {
        let mut heard = Vec::new();
        for line in said.by_ref() {
            let line = line.unwrap();
            if line == READY_LINE {
                return heard;
            }
            heard.push(line);
        }
        panic!("`serve` ended before it was ready: {heard:?}");
    })
    .await
    .unwrap();
    assert!(!heard.join("\n").contains(HOST_KEY), "{heard:?}");

    // A command of the person's, with no key of its own, uses that engine:
    // the secret is sealed under the host's key.
    let mut set = starting(
        &machine,
        &[
            "secret",
            "set",
            "example/service/token",
            "--value",
            BEARER_TOKEN,
        ],
    );
    set.env_remove(HOST_KEY_VARIABLE);
    let stored = output(set).await;
    assert_eq!(stored.status.code(), Some(0), "{stored:?}");
    says_no_key(&stored);
    stop(&machine).await;
    let ended = tokio::task::spawn_blocking(move || served.wait_with_output().unwrap())
        .await
        .unwrap();
    says_no_key(&ended);

    // An engine a command starts on demand is handed the key from that
    // command's environment, on the same pipe, and reads with the secret.
    let read = output(starting(&machine, &READ)).await;
    assert_eq!(read.status.code(), Some(0), "{read:?}");
    let held = app.stored_order("A-100").await.unwrap().unwrap();
    assert_eq!(
        object(&read)["result"]["result"]["customer"],
        held.customer.as_str()
    );
    says_no_key(&read);
    stop(&machine).await;

    // The wrong key, a key that is not one, and no key: each stops by its
    // own name, and says nothing of either key.
    stops_with(&machine, Some(WRONG), "vault_host_key_mismatch").await;
    stops_with(&machine, Some("not-a-key"), "vault_host_key_malformed").await;
    stops_with(&machine, None, "vault_host_key_missing").await;

    // The right key still opens it, and no file holds either key.
    let again = output(starting(&machine, &READ)).await;
    assert_eq!(again.status.code(), Some(0), "{again:?}");
    stop(&machine).await;
    in_no_file(&machine, &[HOST_KEY, WRONG, BEARER_TOKEN]);
}
