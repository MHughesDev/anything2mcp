# 0550. The canary test follows its check by its run

**Status:** Accepted. Design decision, made by the worker who took up the follow-ups of the sessions on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** the product test `screen_drift` (`crates/anything2mcp/tests/screen_drift.rs`), how `confirmed_canary` waits for a canary's first check. It changes nothing in the engine. It applies [decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md), a wait counted from what it waits for, to a test.

## Context

The canary test confirmed a canary, moved the engine's clock past its first due time, and then tended the engine every 20 milliseconds for at most 180 seconds of real time (`CHECK_WAIT` in `tests/common/tending.rs`), until the canary said that it had made one check and was not running one. The check is a read through a web form in a real browser. How long it takes on a loaded machine has no fixed bound: browser starts wait for each other one at a time ([decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)), and each is bounded on its own. A fixed 180 seconds counted from the clock's move is the kind of wait decision 0543 found failing the nightly run, and when it ran out, the test said only that the check never ended, not whether it had begun.

## Decision

1. **The check is found by its run.** At the first pass after the clock's move the canary's check is due and is admitted as a run of the canary's read, the only run of that read in the test. The test reads it with `run list` and fails by name when it is not there.
2. **The run is followed to its rest or end,** as the canary's person, through `Kernel::next_events_from`, with one pass of tending whenever it says something or a quarter of a second passes without a word. The test sets no bound on it: the run ends by its own bounds, its step's and its browser start's, however slow the machine.
3. **One pass more records the check,** and the test fails by name when the canary has not recorded it then.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise `CHECK_WAIT` | A longer fixed wait counted from the wrong moment still fails on a machine busy enough |
| Count the 180 seconds from when the check began | The run has bounds of its own; a second bound in the test either repeats them or fails a check the engine would still finish |
| Do the same for the watch tests now (`checked` in `screen_drift`, and `watch.rs`) | A watch's check moves the clock between passes, for its requests' budget, and `watch get` does not name its running check's run; it is a change of its own, left for later |

## Proof

The canary test, and every test of `screen_drift`, passes with the wait, twice in two runs, on an unloaded machine. The wait was not run under load in this session.

## Revisit if

A watch test fails at `CHECK_WAIT` while its check was still working, or the engine's own bounds on a check change.
