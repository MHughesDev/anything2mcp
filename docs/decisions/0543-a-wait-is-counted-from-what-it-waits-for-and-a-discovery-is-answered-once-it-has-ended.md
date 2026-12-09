# 0543. A wait is counted from what it waits for, and a discovery is answered once it has ended

**Status:** Accepted. Design decision, made by the worker who looked into the nightly tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-pack-web-browser`](../architecture/crates/a2m-pack-web-browser.md), `Observer::watching_tab`, which takes a wait instead of a deadline; [`a2m-pack-web-probe`](../architecture/crates/a2m-pack-web-probe.md), the capture's watching tab (`watch.rs`); [`a2m-actions`](../architecture/crates/a2m-actions.md), the waits of `discover.run`, `target.probe`, and `auth.detect`. It extends point 3 of [decision 0189](0189-a-developers-first-hour-runs-without-hand-steps.md), the scout's wait for a discovery to its end, to the actions that start one discovery and answer from it. A caller that says `wait_seconds` is waited for as it says, as before.

## Context

The nightly run of the tests under load (`tools/flaky.py`) failed on 2026-12-07, and on six of the ten nights before it, with the same three kinds of failure.

1. A watching tab's first page was not loaded within its deadline. The deadline was made before the window's browser was started. A start waits for every other start of a browser in the process, one at a time ([decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)), and is bounded on its own by `launch_deadline`. On a busy machine the start took the whole 30 seconds the page was given, and the page was asked for with none left.
2. `discover.run`, `target.probe`, and `auth.detect` answered after a fixed 60 seconds, whether or not the discovery they started had ended, and made their answer from what it had found by then. On a busy machine a discovery of a web surface takes longer: `discover.run` answered with no findings, and `auth.detect` with the surface's level `unknown`, while the discovery was still running. The job then went on, on a thread of its own, after the test that started it had ended, and failed in a runtime that was shutting down.

Neither is the test's fault: a person on a slow machine meets the same answers.

## Decision

1. **A watching tab's wait is the first page's.** `Observer::watching_tab` takes how long the first page may take to load, counted once the window's browser has started and the tab is open. The start is bounded by `launch_deadline`, as every start is. The capture gives its first page `OPEN_WAIT`, or what is left of the job's own bound if that is less.
2. **A discovery is waited for to its end.** `discover.run`, `target.probe`, and `auth.detect`, when the call does not say `wait_seconds`, wait for each discovery they start as long as the discoverers that suit its surface may take by their manifests, and 30 seconds more for the job around them: the scout's wait. A call that says `wait_seconds` is answered when that time has passed, with the run still working if it has not ended, as before.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise the watching tab's 30 seconds, or the 60 seconds of the actions | A longer fixed wait counted from the wrong moment still fails on a machine busy enough; how long a start waits for others has no fixed bound |
| Count the start in the page's wait, and start browsers in parallel | Decision 0134 found cold starts at the same moment each many times slower |
| Have the tests pass `wait_seconds` | The tests show what a caller that leaves it out gets: an answer that says nothing about the surface |

## Proof

- `a_watching_tab_whose_browser_starts_late_still_gives_its_first_page_the_whole_wait` (`crates/a2m-pack-web-browser/src/tests/watching.rs`): it holds the launch lock for the whole wait, then lets the start go; the tab opens and its page loads. With the deadline made before the start, it fails every time.
- With every browser start held 30 seconds longer, the nightly's watching test failed three times in three with the nightly's message before this change, and passed three times in three after it.
- With every start held 10 seconds longer and four busy processes, the product's `screen_drift` and `sign_in_detect` tests failed in every run with the nightly's messages (`by_kind` empty, `status: running`; level `unknown`); after this decision and [decision 0544](0544-a-discovery-with-no-session-is-prepared-in-the-discovery-profile.md), they passed in every run, at 10 and at 20 seconds.

## Revisit if

A caller needs an answer from `auth.detect` or `target.probe` sooner than a discovery ends and does not know to say `wait_seconds`; then the default becomes a choice of the door that calls.
