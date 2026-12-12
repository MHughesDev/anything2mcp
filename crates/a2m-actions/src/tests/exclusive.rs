//! An input that names an exclusive resource (decision 0540): a run on one
//! value waits for the run that holds it, and a run on another value goes
//! ahead; the run that waited takes its turn when the first ends.

use std::time::{Duration, Instant};

use a2m_core::Version;
use serde_json::{Value as Json, json};

use super::kernel::World;
use super::kernel::engine::{self, ORDER_GET};
use super::runs::status;

impl World {
    /// Calls the reading tool for `order` without waiting, and gives the
    /// run's id.
    async fn start_read(&self, order: &str) -> String {
        let started = self
            .call(
                "tool.call",
                json!({"tool": ORDER_GET, "input": {"order_id": order}, "wait_seconds": 0}),
            )
            .await;
        assert!(started.result.is_some(), "{started:?}");
        started.result.as_ref().unwrap()["run_id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// The orders the reading step was given, in the order they reached
    /// the driver.
    fn orders_read(&self) -> Vec<String> {
        self.hooks
            .given("get_order")
            .iter()
            .map(|given| match given.args.get("order_id") {
                Some(a2m_core::Value::Text(order)) => order.clone(),
                other => panic!("the step was given {other:?}"),
            })
            .collect()
    }

    /// Waits, a little at a time, until `done` holds.
    async fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < deadline, "never: {what}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Waits until the run has ended, and gives what reading it says.
    async fn ended(&self, run: &str) -> Json {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let read = self.call("run.get", json!({"run_id": run})).await;
            let shown = status(&read).to_owned();
            if !["queued", "validating", "running"].contains(&shown.as_str()) {
                return read.result.unwrap();
            }
            assert!(Instant::now() < deadline, "{run} never ended: {read:?}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_run_on_a_held_device_waits_its_turn_while_another_device_goes_ahead() {
    let world = World::ready().await;
    let mut compiled_target = engine::compiled_target(&world.app.url(""));
    compiled_target.header.version = Version::new(2, 0, 0);
    let read = compiled_target
        .operations
        .iter_mut()
        .find(|operation| operation.name.as_str() == ORDER_GET)
        .unwrap();
    read.inputs[0].exclusive = Some("device".to_owned());
    // A step that hangs ends at its time limit, and a read is tried again.
    for binding in &mut read.bindings {
        for step in &mut binding.act {
            step.timeout_ms = 2_000;
        }
    }
    world
        .kernel
        .publish_compiled_target(&compiled_target)
        .await
        .unwrap();
    // The first read hangs in its step, holding the device, until the
    // step's time limit ends it and the read is tried again.
    *world.hooks.hangs_on.lock().unwrap() = Some("get_order".to_owned());
    let first = world.start_read("A-100").await;
    world
        .until("the first read reaches the driver", |world| {
            world.orders_read().len() == 1
        })
        .await;
    // Only that step hangs: it waits already.
    *world.hooks.hangs_on.lock().unwrap() = None;
    // The same device, written another way: its value reads the same once
    // the field type has normalized it, so it is the same device.
    let second = world.start_read(" A-100 ").await;
    let other = world.start_read("A-101").await;
    world
        .until("the read of another device reaches the driver", |world| {
            world.orders_read().len() == 2
        })
        .await;
    assert_eq!(world.orders_read(), ["A-100", "A-101"]);
    assert_eq!(world.ended(&other).await["status"], "completed");
    // The read of the held device is still waiting for it.
    tokio::time::sleep(Duration::from_millis(300)).await;
    let holding = world.call("run.get", json!({"run_id": first})).await;
    assert_eq!(status(&holding), "running", "{holding:?}");
    assert_eq!(world.orders_read(), ["A-100", "A-101"]);
    let waiting = world.call("run.get", json!({"run_id": second})).await;
    assert_eq!(status(&waiting), "queued", "{waiting:?}");
    // The first read's step ends at its time limit, the read is tried
    // again and completes, and the run's end frees the device for the read
    // that waited.
    assert_eq!(world.ended(&first).await["status"], "completed");
    assert_eq!(world.ended(&second).await["status"], "completed");
    assert_eq!(world.orders_read(), ["A-100", "A-101", "A-100", "A-100"]);
}
