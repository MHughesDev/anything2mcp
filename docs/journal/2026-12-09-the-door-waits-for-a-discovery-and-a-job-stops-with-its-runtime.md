# 2026-12-09: The door waits for a discovery, and a job stops with its runtime

**Session:** one worker, under the lead's brief to take up two of the follow-ups that [the session on the tests under load](2026-12-09-the-tests-under-load-and-what-their-failures-were.md) noticed and did not act on, each at its root cause. Branch `claude/door-waits-for-discovery`, from that session's tip.

## State at the end

Over MCP, a call that asks for progress is answered as the same call without it: `a2m_target_probe` and `a2m_auth_detect` wait for their discoveries to end, as decision 0543 has the actions do. A job in hand when its runtime ends stops there, with no panic, whether or not its kernel was closed. Both fixes have a test that failed before and passes now.

## Done

- **The door follows only a call whose answer is its run** ([decision 0545](../decisions/0545-the-mcp-door-follows-only-a-call-whose-answer-is-its-run.md)). The door took every action whose input has `wait_seconds` for one that starts a run and names it, started it with `wait_seconds` 0, and, finding no top-level `run_id`, passed on the answer it got at once. It now follows a call only when the action's output is `run.get`'s (today `tool.call` and `run.resume`), read from the registry; every other call is dispatched as it was written. The same fault reached `scout.run`, `capture.stop`, `endpoints.infer`, and `spec.import` with progress, and goes with it. `crates/a2m-mcp/src/tools.rs`; the crate's design says which calls are followed.
- **A job in hand stops when the runtime that drives it ends** ([decision 0546](../decisions/0546-a-job-in-hand-stops-when-the-runtime-that-drives-it-ends.md)). A job runs on a thread of its own through `Handle::block_on`, which a runtime's end does not stop; a job still in hand went on into a runtime being shut down and panicked at its next timer. Each job is now tied to its runtime by a task of it (`JobTie` in `crates/a2m-actions/src/runner.rs`): that task is dropped with the runtime's other tasks, before the timers and connections are shut down, tells the job to stop, and waits up to ten seconds for its thread to let go of its work. `Kernel::close` is unchanged. A `Release` on the job's thread marks it stopped however the thread ends, a panic included, so a tie never waits for a job that will not stop.
- Tests, each seen to fail before its fix:
  - `a_probe_and_a_sign_in_detection_with_progress_are_answered_once_their_discovery_has_ended` (`crates/a2m-mcp/src/tests/door.rs`). Before: it failed at its first assertion, `complete` false, both surfaces `working`, no findings, and printed two "being shutdown" panics after it. After: passes, five runs in five.
  - `a_discovery_in_hand_when_its_runtime_ends_stops_with_no_panic` (`crates/a2m-actions/src/tests/kernel.rs`), which counts the panics on the threads of a runtime it ends with a discovery held in the driver and the kernel dropped, not closed. Before: two panics, "A Tokio 1.x context was found, but it is being shutdown." After: none, ten runs in ten.

- **A product test that read a trial still running as its result.** On a loaded Windows runner (the no-TLS leg of pull request 50), `asserted_confirm::an_asserted_read_is_tried_only_as_its_person_confirmed_it` failed with `status: running` where it expected `failed`: `draft.try` answers once its wait of 60 seconds is over, with `run.get` as its `next`, and the trial had not ended. The test now follows the run with `run get` until it ends, as the answer says to. The product's answer was right; the test was wrong.

## Proof run here, on Linux

- `cargo fmt --all --check`: clean. `cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings`: clean. `python3 tools/docs_audit.py`: no findings.
- `cargo test -p a2m-actions -p a2m-mcp --locked --no-fail-fast -- --nocapture`: every test passes (207 in `a2m-actions`' library, 38 in `a2m-mcp`'s, and the rest). "being shutdown" printed 3 times with the runner's fix set aside (the new test's two, and one among the door tests) and 0 times with it.
- `cargo test -p anything2mcp --locked --no-fail-fast --test product -- --nocapture`: 194 passed, 6 ignored; "being shutdown" printed 0 times. The modules near the door and discovery (`sign_in_detect`, `screen_drift`, `scout_files`, `local_engine`, `start_on_demand`, `quickstart`, `client_files`, `approval_surface`, `shared_session`, `tool_digest`, `net_tools`, `first_hour`, `first_hour_signed_in`, `described`, `traffic_file`, `capture`, `web_draft`) passed on their own as well, 63 of 63.

## Learned

- The door's rule for what it follows was a guess at the action's shape from its input; the registry already says the shape in the output schema. No hypothesis was tested.
- A runtime's end drops its tasks before it shuts down its drivers. A task held by the runtime is therefore the one notice a thread outside it gets in time.

## Changed in the design

Decisions 0545 and 0546; the designs of [`a2m-mcp`](../architecture/crates/a2m-mcp.md) (which calls are followed, and a row of what must always hold) and [`a2m-actions`](../architecture/crates/a2m-actions.md) (the runner loop's job threads); a changelog line. No roadmap package is this work, so the roadmap is unchanged.

## Noticed, not acted on

- Still open from the session before: `STARTING` is held to the end of `Browsers::open_for`, where decision 0134 says "to its first answer"; for a surface with a session, the driver's prepare time and a discoverer's bound can still each include a browser start; the canary test in the product waits a fixed 180 seconds.
- `long_running` says an action "returns a `run_id` at once", and the command help says so, for `target.probe`, `auth.detect`, `discover.run`, `scout.run`, `capture.stop`, `endpoints.infer`, `spec.import`, and others whose answer has no top-level `run_id`, and which since decision 0543 do not answer at once.
- With progress, `target.probe` and `auth.detect` say nothing while their discoveries run, only that the call was handed over and answered. A client that gives up on a call that says nothing for a while would need notes from the discoveries' events, and the door has the runs only once the call answers.
- `offline.rs` and `fixture.rs` also drive work on a thread through `Handle::block_on`; those are waited for by their callers, and were not looked at.

## Decided without the owner having read it

Decisions 0545 and 0546, both design decisions.

## For the owner

Nothing.

## Next

Run CI on this branch; then take the next of the three follow-ups still open, `STARTING` held to the end of `Browsers::open_for`.
