# 0546. A job in hand stops when the runtime that drives it ends

**Status:** Accepted. Design decision, made by the worker who took up two of the follow-ups of the session on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-actions`](../architecture/crates/a2m-actions.md), the in-process runner loop (`Kernel::run_job` and `JobTie` in `runner.rs`). It leaves `Kernel::close`, which still waits for every job in hand to end of itself, the lease rules, and the engine as they are, and changes no public contract.

## Context

The engine's future is not `Send`, so the runner loop runs each job on a thread of its own, driven by the loop's runtime through `Handle::block_on`, with the runtime's timers and connections. A runtime that ends drops its tasks and shuts down its timers and connections, but it does not stop such a thread. A job still in hand then went on into a runtime being shut down, and its next wait on a timer panicked: "A Tokio 1.x context was found, but it is being shutdown." That happens wherever a kernel is dropped without `Kernel::close` while a job runs, and its runtime then ends: a test that fails, or ends with a call still open, as the nightly's failing tests did after their answer came from a discovery still running ([decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md)). The panic was the job's, after the test, and said nothing about the test.

The job holds a clone of the kernel until it ends, so dropping the last handle a caller holds drops nothing that a job could be told by.

## Decision

1. **Each job is tied to the runtime that drives it.** Before its thread starts, the runner spawns a task on that runtime that holds the job's tie and never ends of itself. A runtime that ends drops its tasks before it shuts down its timers and connections, so the tie is dropped first. It then tells the job to stop and waits until the job's thread has let go of its work, its clone of the kernel, and its slot, up to ten seconds (`JOB_STOP_WAIT`), so that the job never waits on a timer or a connection of a runtime that has ended.
2. **A job told to stop stops at its next wait.** The job's thread waits for the stop before its work at every turn, and when it comes, drops the work there. Its run is left as the end of a process leaves it: its lease runs out, and the next start of the runner loop declares that lease lost and reconciles the run before it is written again ([decision 0416](0416-a-runner-that-starts-again-holds-nothing-and-its-earlier-leases-are-lost-at-once.md)).
3. **A job that ends of itself ends its tie,** which then finds the job stopped and returns at once. `Kernel::close` is unchanged: it stops the loops and waits for each job in hand to end of itself, and only then lets the runtime go.
4. While the runtime runs, a kernel dropped without being closed leaves its jobs in hand to their ends, as before; only the runtime's end stops them.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Stop the jobs when the product's `Engine` is dropped without being closed | The runner loop and every job hold clones of the kernel, so no drop of a handle says that nobody wants the work; and while the runtime runs, a job ends of itself without fault |
| Give each job a runtime of its own | A job uses the process's own browsers and connections, which are tasks and resources of the one runtime; a second runtime would stop them with it, or poll them from another |
| Catch the panic on the job's thread | The panic is printed before it is caught, and the job had gone on into a runtime being shut down |
| Leave it, as a fault of tests only | The product's own process meets it too whenever its runtime ends with a job in hand and the kernel not closed |

## Proof

`a_discovery_in_hand_when_its_runtime_ends_stops_with_no_panic` (`crates/a2m-actions/src/tests/kernel.rs`) runs a kernel on a runtime of its own, starts a discovery through `target.probe` with `wait_seconds` 0, holds the discovery's read in the driver, drops the kernel without closing it, and ends the runtime; it counts the panics on the runtime's threads. Before this change it failed with two, each "A Tokio 1.x context was found, but it is being shutdown."; after it, none, ten times in ten. Over the whole test suites of `a2m-actions` and `a2m-mcp`, the message was printed three times before this change (the new test's two, and one among the door tests of `a2m-mcp`, from a test that ended with a job in hand) and none after.

## Revisit if

A step comes to hold a job's thread for longer than ten seconds without a wait, so that the runtime ends without it; or the engine's future becomes `Send`, and a job can be a task of the runtime like any other.
