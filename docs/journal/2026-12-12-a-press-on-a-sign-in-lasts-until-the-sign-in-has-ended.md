# 2026-12-12: A press on a sign-in lasts until the sign-in has ended

**Session:** one worker, under the lead's brief to find why the product test `expired_session` failed on macOS on PR #54 (branch `claude/starting-and-long-running`, head `290634c9`, `main` merged in) and to fix it at its root. The job "Tests 2 of 3 on macos-latest" failed: the child test panicked at "the sign-in in the window did not end" after 182 seconds, and its parent then failed.

## State at the end

The cause is a race in the product that is older than the branch, and it is fixed, with a test that fails before the fix. The branch's own changes (decisions 0547 to 0550, the start gate) do not touch the path. Only macOS CI can show that the job now passes there.

## What happened

- **Not the branch.** Within one engine every browser start already waits on `Shared::launching` for the whole of `Browsers::open_for`, so holding `STARTING` only to a first answer changes nothing inside one process; no discovery runs in this test, so decision 0547 is not on its path; and `git diff origin/main...HEAD` is empty for `a2m-local`, `a2m-auth`, `window.rs`, the `session.login` handler, and the test. Run here, on Linux with `Xvfb`, the test passes in 2 to 6 seconds alone, under twelve busy processes, with every browser start held 20 seconds, and in the whole product suite run two tests at a time (195 passed).
- **The race.** A sign-in in a window asks whether its person is there (`PersonAsk::Notify`); the local surface answers `Done` only while that person's press of Carry out on a sign-in is being carried out. The press lasts as long as the handler of `session.login`, which waited for the sign-in only as long as `sessions.login_wait_minutes` says. The test sets it to 0, so the press ended as soon as the keeper had started the sign-in on a task of its own. When the press ended before the sign-in asked, the answer was `Unreachable`, the sign-in ended `needs_login`, and the keeper left the session `absent`.
- **Why it looked like a slow sign-in.** The test's wait treated `absent` as "not signed in yet", so it looked for 180 seconds at a sign-in that had ended within a second, and said only that it did not end. With the surface's answer delayed 300 milliseconds (a temporary change, since removed), the test failed here exactly as on macOS: after 180.7 seconds, the session `absent` at 335 looks in a row. On macOS CI the test runs two at a time on a slower machine, where the sign-in's task can come second.
- **The fix** ([decision 0551](../decisions/0551-a-press-on-a-sign-in-is-carried-out-until-the-sign-in-has-ended.md)). A person's press of Carry out on a sign-in now waits for the sign-in it started to end, at most ten minutes, whatever the setting says; every other call waits as the setting says. `crates/a2m-actions/src/handlers/sessions.rs`.
- **The test.** `expired_session` now stops at `absent` after the press, and says what `session status` showed; its 180 seconds are unchanged and only count a sign-in still `signing_in`.
- Tests, each seen to fail before the fix:
  - `a_press_on_a_sign_in_lasts_until_the_sign_in_has_asked_its_person_and_ended` (`a2m-local`, `src/tests/surface.rs`), with a new test provider, `example_late`, that asks whether its person is there only once the test lets it. Before: "the press was answered while its sign-in had not yet asked its person", after 0.11 seconds. After: passes.
  - The product's `an_expired_session_returns_needs_login`: with the surface's answer delayed 0, 300, and 2000 milliseconds, it passes in 2 to 6 seconds; before the fix it failed at 300.

## Proof run here, on Linux

- `cargo fmt --all --check`: clean. `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test -p a2m-actions -p a2m-local --locked --no-fail-fast`: 357 passed, 0 failed.
- `A2M_REQUIRE_DESKTOP=1 cargo test -p anything2mcp --locked --test product` for `expired_session`, `first_hour_signed_in`, `local_engine`, `renewal`, `shared_session`, `sign_in_detect`, `sign_in_signature`, `signed_in_read`, and `signed_in_web_read`: 27 passed, 0 failed (the two child halves are run by their parents).
- Before the fix, the whole product suite run two tests at a time: 195 passed.
- `python3 tools/docs_audit.py`: no findings.

## Learned

- A wait that counts a final state as "not yet" turns a failure of one second into a timeout of three minutes, and hides its cause. A test's wait should name the states that are on their way, not the ones that are not done.
- A question a provider asks of its person through the press is only answered while the press lasts; anything that shortens the press, a setting included, has to keep it as long as the sign-in can still ask.

## Changed in the design

Decision 0551; spec section 226's line on `sessions.login_wait_minutes`; the designs of [`a2m-actions`](../architecture/crates/a2m-actions.md) and [`a2m-local`](../architecture/crates/a2m-local.md); a changelog line. No roadmap package is this work.

## Noticed, not acted on

- A person who runs `session login` at the command line starts a sign-in as the person, but no press is carried out, so a sign-in in a window started that way is answered `Unreachable` and opens no window.
- `a2m-local`'s design says `ask_sign_in` returns words and no link; that is still so.

## Not done

The macOS and Windows legs were not run here. Nothing was pushed.

## Decided without the owner having read it

Decision 0551, a design decision.

## For the owner

Nothing.

## Next

Run CI on this branch, and see "Tests 2 of 3 on macos-latest" pass.
