# The tests under load, and what their failures were

**Date:** 2026-12-09
**Session:** one worker, under the lead's brief to run the repository and fix what it finds. The nightly "Flaky tests" run (`tools/flaky.py`, "Tests under load on ubuntu-latest") failed on main at `473779a` on 2026-12-07, and before that on 11-26, 11-27, 11-28, 11-29, 11-30, and 12-03, each time with the same tests.

## What happened

- **The watching tab's first page had no time left** ([decision 0543](../decisions/0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md), point 1). `a_watching_tab_records_every_method_by_structure_and_the_engine_sends_nothing` failed at its first `goto`: the deadline was made before the window's browser started, and a start waits for every other start in the process ([decision 0134](../decisions/0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)). On CI the start took the whole 30 seconds. A product fault: a capture on a busy machine meets it. `Observer::watching_tab` now takes the page's wait, counted after the start. A new test holds the launch lock for the whole wait and then lets the start go; it fails against the old placement and passes now.
- **Three actions answered from a discovery still running** (0543, point 2). `screen_drift`'s two drift tests found no findings (`by_kind` empty, `status: running`), and `sign_in_detect` found the level `unknown`: `discover.run`, `auth.detect`, and `target.probe` answered after a fixed 60 seconds. They now wait for each discovery to its end, as the scout does, unless the call says `wait_seconds`. The panic after each failure ("a Tokio 1.x context was found, but it is being shutdown") was the discovery's job, left running on a thread of its own after the test that started it had panicked without closing its engine; it goes with the cause.
- **A discovery started two browsers** ([decision 0544](../decisions/0544-a-discovery-with-no-session-is-prepared-in-the-discovery-profile.md)). With the waits alone, `sign_in_detect` still failed: the `ui` driver was prepared in `anonymous`, and `web_auth` started the `discovery` profile's browser inside its own 30 seconds, queued behind other starts. A discovery with no session now prepares the driver in `discovery`.

## Learned

- **Busy processes did not reproduce any of it here**; holding every browser start longer did (a temporary sleep inside the one-start section, since removed). With starts held 30 seconds, the watching test failed three in three before and passed three in three after; with starts held 10 seconds and four busy processes, the three product tests failed in every run before, with the nightly's messages, and passed in every run after (three at 10 seconds, two at 20).
- On CI the browser tests take about five times as long as here (620 seconds against 117 to 137 for the browser crate's library tests).

## Noticed, not acted on

- The MCP door's progress path calls `auth.detect` and `target.probe` with `wait_seconds: 0`; their answer has no top-level `run_id`, so the door has no run to follow and answers at once, from a discovery that has barely begun.
- `STARTING` is held to the end of `Browsers::open_for`, where decision 0134 says "to its first answer".
- A discovery's job thread outlives its runtime when an engine is dropped without being closed.
- For a surface with a session, the driver's prepare time and a discoverer's bound can still each include a browser start.
- The canary test in the product waits a fixed 180 seconds.

## Not done

The macOS and Windows legs and the nightly itself were not run here; the full product suite was run on Linux.

## Next

Dispatch `flaky.yml` on this branch, and see the nightly pass on main after it is merged.
