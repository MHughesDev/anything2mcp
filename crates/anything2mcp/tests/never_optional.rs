//! What no build leaves out (decision 0509, point 4): the vault, the
//! ledger, policy, the audit, and the redactor are in every build of the
//! product, whichever packs its features compile in. No feature gates this
//! file, so every build CI makes, the one with no pack among them, runs it.
//!
//! An engine is opened as the product opens one and each part is made to
//! work through the command face: a secret is sealed in the vault and the
//! redactor masks it at once; the call that stored it was decided by the
//! policy engine, whose decision the store keeps and explains; the audit
//! log holds the change in a whole chain; and the ledger's runs are read
//! from the store. Recording a write's intent needs a write, and a write
//! needs a pack, so the ledger's own rules are the tests of `a2m-ledger`,
//! which no feature leaves out either.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test file: a helper that cannot do its work stops the test"
)]

use crate::common;

use a2m_actions::HealthState;
use a2m_core::REDACTED;
use common::Machine;

/// A made-up secret, long enough for the vault to take.
const SECRET: &str = "never-optional-secret-4b1d7e";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_vault_the_ledger_policy_the_audit_and_the_redactor_work_in_every_build() {
    let machine = Machine::new("described", &[]);
    let world = machine.open().await;
    let kernel = world.engine.kernel();

    // The store, which holds the ledger and the audit, and the vault
    // opened: the engine is healthy.
    let health = kernel.health();
    assert_eq!(health.state, HealthState::Ok, "{health:?}");

    // The vault seals a secret a person gives, and gives nothing back.
    let stored = world
        .person(&["secret", "set", "example/never/token", "--value", SECRET])
        .await;
    assert_eq!(stored.finished.code, 0, "{:?}", stored.finished);
    assert_eq!(stored.result()["stored"], true, "{}", stored.json);
    assert!(!stored.finished.stdout.contains(SECRET));

    // The redactor knows it from then on.
    let masked = kernel.redact().redact(&format!("the token is {SECRET}."));
    assert_eq!(masked, format!("the token is {REDACTED}."));

    // The policy engine decided the call, and its decision is kept.
    let decision = stored.json["decision"].as_str().unwrap().to_owned();
    let explained = world.ok(&["policy", "explain", &decision]).await;
    assert_eq!(explained["resource"], "action:secret.set", "{explained}");
    assert_eq!(explained["answer"], "allow", "{explained}");

    // The audit log holds the change, in a whole chain, and not the value.
    let audit = world.ok(&["audit", "query"]).await;
    assert_eq!(audit["chain"], "intact", "{audit}");
    assert_eq!(audit["complete"], true, "{audit}");
    let entries = audit["entries"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry["action"].as_str().unwrap_or("").contains("secret")),
        "{audit}"
    );
    assert!(!audit.to_string().contains(SECRET));

    // The ledger's runs are read from the store.
    let runs = world.ok(&["run", "list"]).await;
    assert!(runs.is_object(), "{runs}");

    world.close().await;
}
