# 0553. A wait that gives up shows the run as it stands then

**Status:** Accepted. Design decision, made by the worker who looked into the benchmark's macOS failures of 2026-12-12, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

**Changes:** [`a2m-actions`](../architecture/crates/a2m-actions.md), `Kernel::wait_for_rest` (`handlers/tools.rs`), which every action that waits for a run uses: `tool.call`, `run.get`, `run.resume`, the scout's waits, and the keeper's. It changes no public contract.

## Context

`wait_for_rest` reads the run, and when it is still active, waits for the notice that a run changed or for its time to pass. When the time passed, it gave the row it had read before the wait: a row as old as the whole wait, sixty seconds by default. The answer's events and result are read after it, fresh. A run that ended in the instant of giving up was then shown `running` beside a result and the events that say it completed.

The benchmark's macOS job showed exactly that on 2026-12-12 (job 150445661947, scenario `promotion_speedup`): `tool.call` in UI mode came back after the 60 s wait with `"status":"running"`, seven events, and the result already there. Seven events is the whole of a completed interface run (`queued`, `lease_granted`, `validating`, `running`, `step_started`, `binding_chosen`, `completed`), counted from traces of the same scenario on Linux. Why that run took close to sixty seconds is not known (decision 0555); that the answer contradicted itself is this record's.

## Decision

1. **When the wait gives up, the run is read once more,** in the same transaction as whether a job is in hand for it, and that row is the answer. The same holds when the notices of changes end, as when the kernel closes.
2. The wait still waits on notices and never on a timer alone, and gives up at the same time as before.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Read the row, the events and the result in one transaction | Each is read where the answer is built, by different handlers, some with the caller's own checks; one more read of the row at the end of the wait closes the gap that was seen, and the rest are read after it in any case |
| Leave it, since a caller can call `run.get` again | The answer said `running` with the run's result in it: a caller that trusts the status waits for a run that has ended, and one that trusts the result reads a status that contradicts it |

## Proof

`a_wait_that_gives_up_shows_the_run_as_it_stands_at_the_end` (`crates/a2m-actions/src/tests/second.rs`) queues a run on a kernel whose runner claims nothing, waits for it for two seconds, and 300 ms into the wait ends the run by a write that gives no notice, as a run that ends in the instant the wait gives up. Before this change the wait gave `queued`, and the test failed; after it, `cancelled`.

## Revisit if

A caller needs the row, the events and the result as of one instant: then they are read in one transaction.
