//! A build without the HTTP pack (decision 0509): a target whose files and
//! surface are the HTTP pack's, and settings that name the pack, are each
//! refused by the pack's name, `pack_not_built`, with the way to a build
//! that has it, never as a file, a kind, or a key nobody knows.
//!
//! Only a build without the feature `pack-http` runs this file: the build
//! with no pack and each build of one other pack, as CI makes them.

#![cfg(not(feature = "pack-http"))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use std::sync::Arc;

use a2m_actions::{Paths, PersonSurface};
use anything2mcp::{Engine, EngineOptions};
use common::Machine;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_target_of_a_pack_this_build_lacks_is_refused_by_the_packs_name() {
    // The test application's orders, over HTTP: an `http` surface and
    // files in `endpoints/`.
    let machine = Machine::new("orders", &[]);
    let world = machine.open().await;
    let ran = world.agent(&["draft", "lint", "example"]).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    let problems = ran.result()["problems"].as_array().unwrap();
    assert!(!problems.is_empty(), "{}", ran.json);
    for problem in problems {
        assert_eq!(problem["code"], "kernel.pack_not_built", "{problem}");
        let message = problem["message"].as_str().unwrap();
        assert!(message.contains("`http`"), "{problem}");
        assert!(
            problem["fix"].as_str().unwrap().contains("full build"),
            "{problem}"
        );
    }
    // A file in its folder is refused at once. With the pack's files gone,
    // a surface of its kind is refused the same way.
    assert!(
        problems.iter().all(|problem| problem["at"]["file"]
            .as_str()
            .unwrap()
            .starts_with("endpoints/")),
        "{}",
        ran.json
    );
    std::fs::remove_dir_all(machine.project.path().join("targets/example/endpoints")).unwrap();
    let ran = world.agent(&["draft", "lint", "example"]).await;
    assert_ne!(ran.finished.code, 0, "{:?}", ran.finished);
    let surface = ran.result()["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|problem| problem["at"]["file"] == "target.yaml")
        .unwrap_or_else(|| panic!("{}", ran.json))
        .clone();
    assert_eq!(surface["code"], "kernel.pack_not_built", "{surface}");
    assert!(
        surface["message"].as_str().unwrap().contains("`http`"),
        "{surface}"
    );
    world.close().await;
}

/// Opens an engine on `machine` whose installation's settings file holds
/// `settings`, the layer that may name the packs switched off.
async fn open_with(machine: &Machine, settings: &str) -> Result<Engine, a2m_core::Failure> {
    let paths = Paths::under(machine.home.path());
    std::fs::create_dir_all(&paths.installation_config).unwrap();
    std::fs::write(paths.installation_config.join("settings.toml"), settings).unwrap();
    let mut options = EngineOptions::of_machine(
        paths,
        machine.environment(),
        Arc::clone(&machine.surface) as Arc<dyn PersonSurface>,
    );
    options.project = Some(machine.project.path().to_path_buf());
    options.place = machine.place;
    options.key_store.clone_from(&machine.key_store);
    Engine::open(options).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_setting_that_names_a_pack_this_build_lacks_is_refused_by_the_packs_name() {
    let machine = Machine::new("described", &[]);
    for (key, settings) in [
        ("providers.disabled", "[providers]\ndisabled = [\"http\"]\n"),
        (
            "packs.http.max_response_bytes",
            "[packs.http]\nmax_response_bytes = 1000\n",
        ),
    ] {
        let refused = open_with(&machine, settings).await.unwrap_err();
        assert_eq!(
            refused.code().as_str(),
            "pack_not_built",
            "{key}: {refused}"
        );
        assert_eq!(refused.class(), a2m_core::FailureClass::Input, "{key}");
        assert!(refused.message().contains(key), "{key}: {refused}");
        assert!(refused.message().contains("pack-http"), "{key}: {refused}");
        assert!(
            refused.next_step().contains("full build"),
            "{key}: {refused}"
        );
    }
    // Settings that name no pack the build lacks open the engine.
    let engine = open_with(&machine, "").await.unwrap();
    engine.close().await;
}
