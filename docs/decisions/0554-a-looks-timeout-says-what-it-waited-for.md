# 0554. A look's timeout says what it waited for

**Status:** Accepted. Design decision, made by the worker who looked into the benchmark's macOS failures of 2026-12-12, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

**Changes:** [`a2m-pack-web-browser`](../architecture/crates/a2m-pack-web-browser.md): `BrowserError::Timeout` gains `waited`, a `Waited` (`error.rs`), which `looked()` and `after_sent()` (`tab.rs`) keep; the failure and the text of a `Timeout` with `NotSent`. It keeps [decision 0110](0110-the-browser-engines-interface-as-building-it-settled-it.md), point 3, as it is: a method that only looks says `NotSent`.

## Context

A method that only looks (`goto`, `locate`, `read`, `wait`, `holds`, `snapshot`) sends no input to the page, so its errors say `Dispatch::NotSent` whatever was written to the browser on its way (decision 0110). That is what keeps the doubt of a committing step honest: a `locate` before a click that timed out changed nothing on the page, and must not put the record in doubt. The engine retries a transient failure of a step that does not commit whatever it says it sent (`run.rs`, the transient retries), and a committing step only when nothing was sent; the web drivers make a `NotSent` failure `StepFailure::not_sent` (`driver.rs`, `sent`; `page_http.rs`).

But the failure of every `Timeout` with `NotSent` said "The deadline passed before the request was sent to the browser." For a look the browser had and did not answer, that is false, and it sent the reader looking in the wrong place. The benchmark's macOS job showed it on 2026-12-12 (job 150451488745, scenario `promotion_speedup`): a UI read failed `transient`/`timeout` with that text after a look waited its whole 30 s for a browser that did not answer, and its retries were refused at once by a tab declared hung after its probe, with the same text again.

## Decision

1. **A `Timeout` says what its deadline was waiting for,** in `waited`:
   - `Unwritten`: the request's turn to be written; nothing of it reached the browser.
   - `Answer`: the browser's answer to a request written to it, or an event of the page (a document parsed, the helper's world).
   - `Unknown`: whether the request was written whole cannot be told.
   - `Hung`: nothing; the tab had stopped answering, and the request was not written to it.
   - `Condition`: a condition of the page that did not come to hold, the browser answering each look.

   A call's own timeout takes it from whether its request was written (`Waited::of`). A call refused, or interrupted, by a hung tab says `Hung` when nothing was written and `Answer` when it was.
2. **`looked()` keeps `waited` and makes `dispatch` `NotSent`,** as before; `after_sent()` keeps it and makes `dispatch` `Sent`. So whether a step is retried, whether it is in doubt, and its class and code (`transient`/`timeout`) are unchanged.
3. **The failure of a `Timeout` with `NotSent` says which,** and never that a request the browser had was not sent: "The deadline passed before the request was sent to the browser." for `Unwritten` alone; "The browser did not answer by the deadline. Nothing that changes the page was sent." for `Answer`; the others in their own words (`error.rs`). Its text as an error says the same.

4. **A page stops waiting for a condition before the engine's deadline, by half of what is left and at most one second (`page_wait`, `REPLY_ROOM_MOST`, `tab.rs`).** Before, `wait` told the page to wait for exactly what was left of the engine's deadline, so the page's "not yet" and the engine's deadline came at the same moment, and which was seen first was chance: `Condition` or `Answer` for the same page. CI's Windows job showed it on this branch's first run (job 150500565081): a 300 ms wait for an element that never comes said `Answer`. With the room, a condition that did not hold says `Condition`, and `Answer` means the browser gave no answer within the room. A wait now ends up to a second before its deadline; a deadline is the most a wait may take, never a promise to take all of it.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Make a look's timeout `Sent` when its request was written | A committing step's look (the `locate` before its click) would put the record in doubt though nothing reached the page, and decision 0110's rule, that a look says `NotSent`, would be broken for a wording |
| A new error for a look the browser did not answer | Every crate above matches `Timeout { .. }` for its own meaning (a wait that ran out, a `holds` with no answer, a window's limit); a second variant would have to be matched beside it everywhere, and one left out would change what a step means |
| Report a wait's `Answer` as `Condition` | It would hide a browser that stopped answering in the middle of a wait, which is what this record is for |
| Change the text only, to say nothing of whether the request was sent | The reader loses the one thing the text can tell: whether the browser had the request |

## Proof

`a_look_that_times_out_says_what_it_waited_for_and_that_it_sent_no_input` (`tab.rs`) passes each call's timeout through `looked()` and checks that it says `NotSent`, `transient`/`timeout`, and the text of what it waited for, and that a hung tab's refusal and an act's timeout after its input keep theirs. Against a real browser, `a_hung_tab_ends_its_step_as_a_timeout_is_closed_and_repeated_hangs_recycle_the_browser_between_runs` (`tests/hanging.rs`) now checks that a `goto` to a page that never answers says `Answer` with "The browser did not answer by the deadline…", and that the next look on the hung tab says `Hung`; `tests/looking.rs` checks that a wait for a condition that never holds says `Condition`. `a_page_stops_waiting_for_a_condition_in_time_to_say_so` (`tab.rs`) holds the room. Point 4 was proven on a Linux machine with every core busy: without the room, `tests/looking.rs`'s wait failed 2 runs in 15 as on Windows; with it, none in 15. On CI's Windows runner, a room of 150 ms (half of the test's former 300 ms deadline) was still not always enough for the page's answer to arrive, so the test's wait now has a deadline of 2 s and the full second of room: the test asks for what a loaded machine can give, and a wait that still says `Answer` with a second to spare would be a browser that truly did not answer. Before this change the first two said "The deadline passed before the request was sent to the browser."

## Revisit if

A crate above needs to act differently on what a look waited for, beyond telling the reader: then `waited` becomes part of what a driver classes.
