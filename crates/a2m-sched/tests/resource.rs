//! An exclusive resource named by an input's value (decision 0540): every
//! job of a run holds the key of the device its input names, so a second
//! run on that device waits for it, and a run on another device does not.
//! What the hold does at each way a job can end is proven here, a fault at
//! a time: done, stopped, stopped with a record in doubt, rested and
//! resumed, a lease that runs out, and a runner process that ended. The
//! store is asked who holds the key; the clock moves only when told.

#![allow(
    clippy::unwrap_used,
    reason = "this file holds only tests; clippy.toml allows unwrap in tests, which it tells by the #[test] attribute, and the helpers the tests share do not carry it"
)]

mod common;

use a2m_core::{FailureClass, FailureCode, RunId, Value};
use a2m_sched::{Enqueue, HealthState, JobEnd, JobKind, Priority, ResourceKey, Resumed};
use common::*;

/// The key of the device `name` of the test target, in its environment.
fn device(name: &str) -> ResourceKey {
    ResourceKey::of_input(
        workspace(),
        &target(),
        &environment(),
        "device",
        &Value::from(name),
    )
    .unwrap()
}

/// A write by `caller` on the device `on`.
fn write_on(caller: u8, input: &str, on: &str) -> a2m_sched::Submission {
    let mut submission = write(caller, input);
    submission.job.exclusive = vec![device(on)];
    submission
}

/// Which job holds the device `on`, or `none`.
fn holder(stand: &Stand, on: &str) -> String {
    stand
        .raw()
        .query_row(
            "SELECT job_id FROM resource_holds WHERE resource_key = ?1",
            [device(on).as_str()],
            |row| row.get::<_, String>(0),
        )
        .unwrap_or_else(|_| "none".to_owned())
}

/// Two runs on the device `one-device` and one on `other-device`, admitted
/// in that order, and the first handed out with the third: the second
/// waits.
struct Three {
    stand: Stand,
    first_run: RunId,
    first: a2m_sched::JobLease,
    second_job: a2m_core::JobId,
    runner: a2m_core::RunnerId,
}

async fn three(name: &str) -> Three {
    let stand = Stand::new(name).await;
    let runner = stand.hello(1).await;
    let (first_run, first_job) = stand.admit(write_on(1, "a", "one-device")).await;
    let (_, second_job) = stand.admit(write_on(2, "b", "one-device")).await;
    let (_, elsewhere_job) = stand.admit(write_on(3, "c", "other-device")).await;
    let leases = stand.claim(runner, 3).await;
    assert_eq!(
        leases.iter().map(|lease| lease.job).collect::<Vec<_>>(),
        [first_job, elsewhere_job],
        "the second waits for the device the first holds; the third's is free"
    );
    assert_eq!(holder(&stand, "one-device"), first_job.to_string());
    assert_eq!(holder(&stand, "other-device"), elsewhere_job.to_string());
    let mut leases = leases.into_iter();
    let first = leases.next().unwrap();
    let elsewhere = leases.next().unwrap();
    stand
        .sched
        .finish(&elsewhere.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    assert_eq!(holder(&stand, "other-device"), "none");
    Three {
        stand,
        first_run,
        first,
        second_job,
        runner,
    }
}

#[test]
fn a_device_is_named_by_its_value_in_one_target_and_environment() {
    let other_target = a2m_core::TargetName::new("example_other").unwrap();
    let other_environment = a2m_core::Environment::new("staging").unwrap();
    let named = |target: &a2m_core::TargetName, environment: &a2m_core::Environment, value| {
        ResourceKey::of_input(workspace(), target, environment, "device", &value).unwrap()
    };
    assert_eq!(device("emulator-1"), device("emulator-1"));
    assert_ne!(device("emulator-1"), device("emulator-2"));
    assert_ne!(
        device("emulator-1"),
        named(&other_target, &environment(), Value::from("emulator-1"))
    );
    assert_ne!(
        device("emulator-1"),
        named(&target(), &other_environment, Value::from("emulator-1"))
    );
    assert_ne!(
        device("emulator-1"),
        ResourceKey::of_input(
            workspace(),
            &target(),
            &environment(),
            "screen",
            &Value::from("emulator-1"),
        )
        .unwrap()
    );
    // A number and the text of it are two values.
    assert_ne!(
        named(&target(), &environment(), Value::Int(7)),
        named(&target(), &environment(), Value::from("7"))
    );
    // The value is not in the key: a long value keeps it short, and the
    // resource stays readable.
    let long = named(&target(), &environment(), Value::from("x".repeat(5_000)));
    assert!(long.as_str().len() < 200);
    assert!(long.as_str().starts_with("resource:"));
    assert!(long.as_str().contains("/device/"));
    for bad in ["Device", "", "a device", &"d".repeat(33)] {
        assert!(
            ResourceKey::of_input(
                workspace(),
                &target(),
                &environment(),
                bad,
                &Value::from("x")
            )
            .is_err(),
            "{bad:?}"
        );
    }
}

#[tokio::test]
async fn a_run_that_ends_done_frees_the_device_for_the_run_that_waits() {
    let Three {
        stand,
        first,
        second_job,
        runner,
        ..
    } = three("device-done").await;
    // Nothing more is handed out while the first holds the device.
    assert!(stand.claim(runner, 2).await.is_empty());
    stand
        .sched
        .finish(&first.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    let second = stand.claim_one(runner).await;
    assert_eq!(second.job, second_job);
    assert_eq!(holder(&stand, "one-device"), second_job.to_string());
}

#[tokio::test]
async fn a_run_that_stops_with_nothing_in_doubt_frees_the_device() {
    let Three {
        stand,
        first,
        second_job,
        runner,
        ..
    } = three("device-stopped").await;
    start_writing(&stand.store, first.fence().unwrap(), "order-1", false).await;
    stand
        .sched
        .finish(
            &first.lease_ref(),
            JobEnd::Stopped {
                class: FailureClass::Rejected,
                code: FailureCode::new("refused_by_the_system").unwrap(),
                in_doubt: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(stand.claim_one(runner).await.job, second_job);
}

#[tokio::test]
async fn a_run_that_stops_in_doubt_keeps_the_device_until_its_reconcile_ends() {
    let Three {
        stand,
        first_run,
        first,
        second_job,
        runner,
    } = three("device-in-doubt").await;
    // The write's intent is stored and the answer is lost: the record is in
    // doubt, and the runner says so.
    start_writing(&stand.store, first.fence().unwrap(), "order-1", true).await;
    stand
        .sched
        .finish(
            &first.lease_ref(),
            JobEnd::Stopped {
                class: FailureClass::PossibleCommit,
                code: FailureCode::new("connection_lost").unwrap(),
                in_doubt: true,
            },
        )
        .await
        .unwrap();
    // The reconcile holds the device from the moment the job ended: the run
    // that waits is not handed out in between.
    let reconcile = stand.claim_one(runner).await;
    assert_eq!(reconcile.run, Some(first_run));
    assert_eq!(reconcile.requirements.kind, JobKind::Reconcile);
    assert_eq!(reconcile.requirements.exclusive, vec![device("one-device")]);
    assert_eq!(holder(&stand, "one-device"), reconcile.job.to_string());
    assert!(stand.claim(runner, 1).await.is_empty());
    stand
        .sched
        .finish(&reconcile.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    assert_eq!(stand.claim_one(runner).await.job, second_job);
}

#[tokio::test]
async fn a_run_that_rests_frees_the_device_and_takes_it_again_in_turn_when_resumed() {
    let Three {
        stand,
        first_run,
        first,
        second_job,
        runner,
    } = three("device-rests").await;
    // The first rests, waiting for its person: it holds nothing while it
    // waits, so the second runs.
    stand
        .sched
        .finish(&first.lease_ref(), JobEnd::Rests)
        .await
        .unwrap();
    let second = stand.claim_one(runner).await;
    assert_eq!(second.job, second_job);
    // Its person resumes it: the job that goes on asks for the device again
    // and waits behind the run that holds it now.
    let resumed = stand
        .sched
        .resume(Enqueue {
            run: first_run,
            job: write_on(1, "a", "one-device").job,
            priority: Priority::Interactive,
            health: HealthState::Ready,
            queue_wait: None,
        })
        .await
        .unwrap();
    let Resumed::Queued(going_on) = resumed else {
        panic!("a run that rests has no job of its own: {resumed:?}");
    };
    assert!(stand.claim(runner, 1).await.is_empty());
    stand
        .sched
        .finish(&second.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    let again = stand.claim_one(runner).await;
    assert_eq!(again.job, going_on);
    assert_eq!(again.run, Some(first_run));
    assert_eq!(holder(&stand, "one-device"), going_on.to_string());
}

#[tokio::test]
async fn a_lost_lease_keeps_the_device_through_the_quarantine_and_its_reconcile() {
    let Three {
        stand,
        first_run,
        first,
        second_job,
        runner,
    } = three("device-lost").await;
    start_writing(&stand.store, first.fence().unwrap(), "order-1", true).await;
    // The runner freezes: no heartbeat, and its lease is declared lost.
    stand.advance(30 + 5);
    let swept = stand.sched.sweep().await.unwrap();
    assert_eq!(swept.lost, vec![first.job]);
    let reconcile = swept.reconcile[0];
    // The device passes to the reconcile in the same transaction, and stays
    // held through the quarantine: the second is not handed out.
    assert_eq!(holder(&stand, "one-device"), reconcile.to_string());
    stand.advance(59);
    assert!(stand.claim(runner, 1).await.is_empty());
    stand.advance(1);
    let again = stand.claim_one(runner).await;
    assert_eq!(again.job, reconcile);
    assert_eq!(again.run, Some(first_run));
    assert!(stand.claim(runner, 1).await.is_empty());
    stand
        .sched
        .finish(&again.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    assert_eq!(stand.claim_one(runner).await.job, second_job);
}

#[tokio::test]
async fn a_runner_whose_process_ended_passes_the_device_to_its_reconcile_across_a_restart() {
    let Three {
        stand,
        first_run,
        first,
        second_job,
        runner,
    } = three("device-crash").await;
    start_writing(&stand.store, first.fence().unwrap(), "order-1", true).await;
    // The engine's process ends and starts again: the hold is in the store,
    // and nothing in the scheduler's memory is needed to keep it.
    let stand = stand.restart().await;
    assert_eq!(holder(&stand, "one-device"), first.job.to_string());
    let runner = {
        let again = stand.hello(1).await;
        assert_eq!(again, runner);
        again
    };
    let report = stand.sched.runner_ended(runner).await.unwrap();
    assert_eq!(report.lost, vec![first.job]);
    let reconcile = report.reconcile[0];
    assert_eq!(holder(&stand, "one-device"), reconcile.to_string());
    // The reconcile waits out the job's longest step, ten seconds, and the
    // second waits behind it all that time.
    stand.advance(9);
    assert!(stand.claim(runner, 1).await.is_empty());
    stand.advance(1);
    let again = stand.claim_one(runner).await;
    assert_eq!(again.job, reconcile);
    assert_eq!(again.run, Some(first_run));
    stand
        .sched
        .finish(&again.lease_ref(), JobEnd::Done)
        .await
        .unwrap();
    assert_eq!(stand.claim_one(runner).await.job, second_job);
    assert_eq!(holder(&stand, "one-device"), second_job.to_string());
}
