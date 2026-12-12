# 2026-12-09: The start gate, the discovery profile, and what a long call says

**Session:** one worker, under the lead's brief to take up the six follow-ups that [the session on the door's waits](2026-12-09-the-door-waits-for-a-discovery-and-a-job-stops-with-its-runtime.md) noticed and did not act on, each at its root cause. Branch `claude/starting-and-long-running`, from `main` at the merge of that session.

## State at the end

All six are taken up, five with a change to the product and one with a change to a test. Each change to the product has a test that failed before it and passes now.

## Done

- **The start gate is held only to a browser's first answer** (decision 0134, applied as written). `Browsers::open_for` held `STARTING` to its end, through the in-memory context, the browser-wide locks, and a window's notice; it now lets it go once the browser has answered. A start that failed still holds it until its program is closed. `crates/a2m-pack-web-browser/src/browsers.rs`.
- **A discovery under a session is prepared in the discovery profile** ([decision 0547](../decisions/0547-a-discovery-is-prepared-in-the-discovery-profile-with-or-without-a-session.md)). For a surface with a session, the driver's prepare opened its tab in the person's session browser, a browser no discoverer looks through, and each discoverer then started the `discovery` profile's: two starts, one in each bound. The prepare now opens its tab in the `discovery` profile whatever the lease, as decision 0544 has it without one. That the prepare time (decision 0427) includes one start is by design, not a fault of the kind 0543 fixed. `crates/a2m-pack-web-ui/src/driver.rs`.
- **`long_running` says that an action may take long** ([decision 0548](../decisions/0548-long-running-says-an-action-may-take-long-and-only-a-run-s-answer-names-its-run-id.md)). The registry tells apart, by its output schema, the two actions whose answer is their run; the help of each long-running command says how its answer is followed, from the registry; the door reads its test of what it follows from there; the spec says the same.
- **A call tells the door the runs it waits for** ([decision 0549](../decisions/0549-a-call-tells-the-door-the-runs-it-waits-for-and-the-door-follows-them.md)). A request may carry a `RunTap`; `submit_discovery` tells it each discovery; the MCP door follows each run it is told, with progress, and names it in each note. `target.probe`, `auth.detect`, `discover.run`, `scout.run`, and `spec.import` now say what their discoveries do while they are waited for. Their answers are unchanged.
- **The canary test follows its check by its run** ([decision 0550](../decisions/0550-the-canary-test-follows-its-check-by-its-run.md)), not for a fixed 180 seconds.
- **`test.run` and `fixture.record` are tied to their runtime** (decision 0546, extended to them). Each drove its work on a thread through `Handle::block_on` with nothing to stop it when the runtime ended, the fault 0546 fixed for jobs. Both now use `runner::on_a_thread_of_its_own`, the job's tie made a helper, which the runner's jobs use too.
- Tests, each seen to fail before its fix:
  - `a_start_holds_the_start_gate_only_to_its_first_answer` (`a2m-pack-web-browser`, `tests/launching.rs`). Before: the second start timed out after 120 seconds. After: passes, three in three.
  - `a_discovery_under_a_session_is_prepared_in_the_profile_its_discoverers_look_through` (`a2m-pack-web-ui`, `tests/sign_in.rs`). Before: the tab was in the session's browser (`left: 0, right: 1`). After: passes, two in two.
  - `a_long_running_actions_help_names_a_run_id_only_where_its_answer_is_its_run` (`anything2mcp`, `cli/parse.rs`). Before: failed at `tool.call`'s "It returns a `run_id` at once". After: passes.
  - `a_probe_and_a_sign_in_detection_with_progress_are_answered_once_their_discovery_has_ended` (`a2m-mcp`, `tests/door.rs`), extended to read the stream while each discovery's read is held. Before: it waited 60 seconds for a note after "The call was handed to the engine." and failed. After: passes, five in five.
  - `work_on_a_thread_of_its_own_stops_with_its_runtime_and_does_not_panic` (`a2m-actions`, `tests/kernel.rs`). Before: one panic, "A Tokio 1.x context was found, but it is being shutdown". After: none, five in five.

## Proof run here, on Linux

- `cargo fmt --all --check`: clean. `cargo clippy --workspace --all-targets --locked --keep-going -- -D warnings`: clean.
- `cargo test -p a2m-pack-web-browser -p a2m-pack-web-ui -p a2m-actions -p a2m-mcp --locked --no-fail-fast`: 546 passed, 0 failed; "being shutdown" printed 0 times.
- `cargo test -p anything2mcp --locked --no-fail-fast --lib --test product`: 27 and 194 passed, 6 ignored; "being shutdown" printed 0 times. `screen_drift` passed on its own twice more.
- `python3 tools/docs_audit.py`: no findings. `tools/test_docs_audit.py`, `tools/progress.py --check`, `tools/contracts.py check`, `tools/agent_packages.py --check`, `tools/versions.py --check`, `tools/package_pages.py --check`, and both client generators' `--check`: clean.

## Learned

- A door that needs the runs a call waits for can be told them as they start, by the call; reading them from the caller's runs would mix in another call's.
- A future that only reads can be raced against others and dropped; a small poll over several reads is enough, with no new dependency.

## Changed in the design

Decisions 0547 to 0550; the designs of [`a2m-pack-web-ui`](../architecture/crates/a2m-pack-web-ui.md), [`a2m-actions`](../architecture/crates/a2m-actions.md), and [`a2m-mcp`](../architecture/crates/a2m-mcp.md); spec sections 220, 221, and 222 on long-running actions; the architecture page's texts; changelog lines. No roadmap package is this work, so the roadmap is unchanged.

## Noticed, not acted on

- The watch tests (`checked` in `screen_drift`, and `watch.rs`) still wait at most `CHECK_WAIT`, 180 seconds. A watch's check steps the clock between passes for its budget, and `watch get` does not name its running check's run, so the canary's way does not carry over as it is.
- The scout's trials, and `draft.try`'s, are runs a call waits for that do not go through `submit_discovery`, so the door says nothing of them with progress.
- The canary's wait was not run under load in this session.

## Decided without the owner having read it

Decisions 0547, 0548, 0549, and 0550, all design decisions.

## For the owner

Nothing.

## Next

Run CI on this branch; then, if wanted, follow a watch's check by its run as the canary's is.
