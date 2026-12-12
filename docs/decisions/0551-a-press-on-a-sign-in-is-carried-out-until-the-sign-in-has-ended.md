# 0551. A press on a sign-in is carried out until the sign-in has ended

**Status:** Accepted. Design decision, made by the worker who looked into the product test `expired_session` failing on macOS on the branch of decisions 0547 to 0550, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

**Changes:** how long the handler of `session.login` waits for the sign-in it starts when the call is a person's press of Carry out (`src/handlers/sessions.rs` in `a2m-actions`); the sentence on `sessions.login_wait_minutes` in [spec section 226](../spec/2-kernel/226-configuration.md); the designs of [`a2m-actions`](../architecture/crates/a2m-actions.md) and [`a2m-local`](../architecture/crates/a2m-local.md). It builds on [decision 0205](0205-a-sign-in-an-agent-asks-for-is-carried-out-by-its-person-on-the-engines-page.md), which it leaves as it is: a sign-in reaches its person only through the page of that person's press, while the press is carried out.

## Context

A sign-in in a window (`window_login`, [decision 0254](0254-a-person-signs-in-in-a-window-of-the-engines-own-browser-and-the-web-pack-stops-on-every-declared-sign-of-expiry.md)) first asks whether its person is there (`PersonAsk::Notify`). The local surface answers `Done` only while a press of Carry out on a sign-in by that person is being carried out, and `Unreachable` otherwise; a one-time code (`PersonAsk::EnterCode`) is asked the same way. The press is carried out for as long as the handler of `session.login` runs, and the handler waited for the sign-in it started as long as `sessions.login_wait_minutes` says, the time an interactive call waits for a sign-in. With that setting at 0, the press ended as soon as the keeper had started the sign-in on a task of its own. Whether the window opened then depended on which came first: the sign-in's question, or the end of the press. When the press ended first, the question was answered `Unreachable`, the sign-in ended `needs_login`, and the keeper left the session `absent`, since a person's own sign-in that was not completed is abandoned.

The product test `expired_session` sets the setting to 0 and waited up to 180 seconds for the session to leave `absent` or `signing_in`. On macOS CI (PR #54, the job "Tests 2 of 3 on macos-latest") it failed with "the sign-in in the window did not end" after 182 seconds. On Linux, delaying the surface's answer to the question by 300 milliseconds gives the same failure, after 180.7 seconds, with the session `absent` at every one of 335 looks after the first; with no delay the test passes in 2 to 6 seconds, alone, under twelve busy processes, and in the whole product suite run two tests at a time. None of the code on that path differs between `main` and the branch, so the race is older than the branch; an earlier worker saw the same test exceed 180 seconds on `main` on a loaded Linux machine.

## Decision

1. **A person's press of Carry out on a sign-in is carried out until the sign-in it started has ended,** however `sessions.login_wait_minutes` is set, and at most ten minutes, the longest any call waits for a sign-in (`SIGN_IN_WAIT_LONGEST`). While it is carried out, every question the sign-in asks its person reaches the press's page, as decision 0205 has it. The press's page then says how the sign-in ended, or `signing_in` when the ten minutes ran out.
2. **Every other call waits as the setting says.** An agent's call, or a command run by a person, that starts a sign-in with a stored credential waits `sessions.login_wait_minutes`, as before.
3. **The product test reads `absent` after the press as a sign-in that ended without a session,** and stops there, saying what `session status` showed, instead of waiting for a sign-in that is no longer on its way.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise the test's 180 seconds, or set the setting to 5 minutes in the test | The sign-in had ended within a second; the wait was not what failed. A product with the setting at 0 would still lose the race |
| Answer `Notify` from the sign-in's origin: a sign-in the person started is one the person is there for | It moves the question who is there from the person surface to the keeper, changes decision 0205, and does nothing for a one-time code asked after the press has ended |
| Keep the press only until the sign-in has asked its first question | The handler cannot know whether a provider will ask anything more, such as a code after a password; only the end of the sign-in says that no question is left |
| Ask the person once, as the press starts the sign-in, and hand the answer to the provider | It answers a question before the provider asks it, for every provider, and a provider that asks twice would get an answer from the wrong moment |

## Proof

- `a_press_on_a_sign_in_lasts_until_the_sign_in_has_asked_its_person_and_ended` (`a2m-local`, `src/tests/surface.rs`): a test provider that asks whether its person is there only once the test lets it, under `login_wait_minutes = 0`. Before: the press was answered within 0.11 seconds of the test, while the sign-in still waited to ask, and the test failed by that name. After: the press is still carried out two seconds later, the sign-in asks, is answered `Done`, and the session is `valid`.
- The product's `an_expired_session_returns_needs_login`, on Linux with a virtual display: passes with the surface's answer delayed by 0, 300, and 2000 milliseconds (a temporary delay, since removed), where it failed at 300 before.

## Revisit if

A sign-in can ask its person through something other than a press of Carry out, such as a notification or a status page of `ask_sign_in`; or a press must answer before its sign-in has ended, for a page that shows a sign-in's progress.
