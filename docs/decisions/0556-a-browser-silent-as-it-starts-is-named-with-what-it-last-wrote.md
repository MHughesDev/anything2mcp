# 0556. A browser silent as it starts is named with what it last wrote

**Status:** Accepted. Design decision, made by the worker who counted the macOS failures of the CI workflow on 2026-12-12, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written. It extends [decision 0450](0450-a-browser-that-stops-as-it-starts-is-named-with-what-it-wrote.md) and supersedes its point 2 in part: the browser's log file is no longer removed once the browser has answered.

**Date:** 2026-12-12

**Changes:** [`a2m-pack-web-browser`](../architecture/crates/a2m-pack-web-browser.md): `src/launch.rs` (`what_it_last_wrote`, `last_lines_shown`), `src/browsers.rs` (the launch's silences, the lock step's error, the end of a browser), the test program `examples/stops_as_it_starts.rs` (two new ways to go silent), and three tests in `src/tests/launching.rs`. No failure code, no class of an existing code, and no public interface changes; `LaunchReason::NoAnswer` covers one case it did not before.

## Context

The CI workflow's macOS jobs fail now and then because the system Chrome of the hosted runner (`macos-26-arm64`, three cores, 7 GB; the engine drives `/Applications/Google Chrome.app`) stops answering the engine for 30 s or more. Counted over the 60 newest runs of the workflow (2026-12-01 to 2026-12-12), 132 macOS test shard jobs ran to an end and 5 failed; 39 macOS benchmark jobs ran and 2 failed:

| Job | Image | Chrome | Failure |
| --- | --- | --- | --- |
| 142848874855, Tests 2 of 3 | 20261123.0526.1 | 158.0.8127.37 | `browser_not_owned`: "it did not take the refusal of permissions: it did not answer over its pipe within 30 s, and its pipe stayed open" (`a2m-pack-web-browser`, `a_profile_folder_is_private_...`) |
| 150492657008, Tests 1 of 3 (main 713749a5) | 20261130.0538.1 | 158.0.8127.89 | `browser_not_owned`: "it did not take the refusal of downloads: it did not answer over its pipe within 30 s, and its pipe stayed open" (`a2m-pack-web-ui` `page_http.rs:238`) |
| 150492867384, Tests 1 of 3 (pull request 51) | 20261130.0538.1 | 158.0.8127.89 | `browser_not_owned`: "its pipe ended ... before it answered; the first request was never written to it" (`a2m-pack-web-ui` `later.rs:52`) |
| 142805113140 and 150446419704, Tests 2 of 3 | 0526.1 and 0538.1 | .37 and .89 | the sign-in in a window did not end within 180 s (`anything2mcp` `expired_session.rs:167`); no detail |
| 150445661947 and 150451488745, Benchmark | 20261207.0551.1 | 158.0.8127.108 | a UI read stalled 55 to 60 s; a look waited its full 30 s |

The Chrome versions are the runner images' own lists; the CI log names none. A Windows job (148543402609, 2026-12-09) had the same silence once, before the first answer, for 120 s.

In the two failures of the launch's lock step, the browser had answered `Browser.getVersion` and `Target.createBrowserContext`, then gave no answer to a browser-level call for 30 s with its pipe open. The engine read the browser's log file only when the pipe ended (decision 0450), and it had already removed the file once the browser answered, which on Linux and macOS leaves the browser writing to a file nobody can open. So each failure said that the browser was silent and nothing of why. It was also classed `unknown_variant`/`browser_not_owned`, "not a browser the engine can own", although [decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md) and decision 0450's point 4 hold a silent start with its pipe open to be slow, `transient`/`timeout`: the lock step's silence had been left out of that rule.

The cause of the silence was looked for and not found (the session's journal entry lists what was ruled out). It is not the runner image: the shards failed on all three images, and passed 27 of 27 times on the newest. It is not a first launch: two of the three failing launches came 8 and 12 minutes into their jobs, after other test programs had started dozens of browsers, and the third inside the browser crate's own tests, about 100 of them. It is not starts at once: one start at a time runs in the process ([decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)), with at most two tests at a time on macOS (`tools/gate.py`). And it is not the engine's deadline, which the browser met for its first answer.

## Decision

1. **The browser's log file is kept for the browser's whole life.** It is removed before each start, as before, and after the engine has ended the browser (`Shared::end`, which every close, recycle, and shutdown goes through); where the system keeps a file a process still holds from being removed, the next start removes it, as on Windows before. It holds only errors and worse, of a browser whose data directory already holds its cookies, so it holds nothing more sensitive than the folder around it (decision 0450, point 1).
2. **A browser silent while it starts is named with what it last wrote.** Where the launch waited for an answer and none came with the pipe still open, at the first request, at the context, or at any of the three locks, the engine reads the end of the log file (its last 64 KiB) while the browser still runs, and adds to the failure's sentence "the last it wrote in its log:" and its last lines at error or fatal level, at most two, in the order written, each without its bracket, with every known secret replaced and then cut to 200 characters: the same lines, redaction, and bounds as decision 0450, taken from the end of the file in place of its start. A log with no such line says "it wrote no error in its log", so that the next reader knows it was read.
3. **Every such silence is `LaunchReason::NoAnswer`,** `transient`/`timeout`, which passes by itself, as decision 0134 said of a silent start. A lock or a context the browser refused, or a reply of another shape, stays `browser_not_owned`.
4. **A program whose pipe ended with no error in its log says so.** It stays `browser_not_owned`; its sentence gains "it wrote no error in its log".
5. **A tab the hang probe declares hung during a run carries no lines yet.** Its failure is `BrowserError::Timeout`, which holds no text and which pull request 59 (decisions 0553 to 0555) is reshaping; the browser's last lines are added there once that change has merged, by a decision of its own.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise the launch's call deadline | It hides a silence of 30 s or more in a start that takes about a second, and teaches nothing |
| Bound the browsers that start at once in the tests | One start at a time already runs in the process, and the failing launches had no other start beside them |
| Raise the log level to warnings | More lines to read past, and a change of decision 0450's point 1 that no evidence asks for yet; this record first shows what errors say |
| Keep a bounded tail of the browser's standard error in the supervisor | Decision 0450 weighed it: it changes the provider contract's supervisor, a kernel crate. A browser's exit status, which would tell a crash from a clean exit when its pipe ends early (job 150492867384), needs the same change and is left with it |
| Show the lines in the failure's `said` and not its sentence | Decision 0450 puts the browser's words in the sentence, redacted and cut; one launch failure should not show them two ways |

## Proof

- `a_browser_silent_as_it_starts_is_named_with_what_it_last_wrote`: the crate's test program writes its log, with a planted secret, and answers nothing; the failure is `transient`/`timeout` and ends with its two lines, the secret replaced.
- `a_browser_silent_after_it_answered_is_a_slow_start_named_with_what_it_last_wrote` (Linux and macOS): the test program answers the version and the context as a browser does, writes one more line after it answered, and does not take the refusal of downloads; the failure is `transient`/`timeout`, names the lock, and shows the line written after the answer. With the old removal after the answer put back, it says "it wrote no error in its log" and fails.
- `a_browser_keeps_its_log_while_it_runs_and_the_engine_removes_it_once_ended`, against a real browser: the file is there while the browser runs and gone once the engine has closed it. With the old removal put back, it fails.
- `a_silent_browsers_log_shows_its_last_lines_in_order_redacted_and_bounded` and `only_the_end_of_a_long_log_is_read_and_from_a_whole_line` (`launch.rs`).

On CI's Windows runner, Chromium had no log file once it had answered: it opens the file when it first writes at the level it is given, and it had written nothing. So the test with a real browser places a line itself on Windows when there is no file, and there holds only the removal once the browser has ended; on Linux and macOS it holds the browser's own file, and the keeping across the answer is also held by the fake browser's test.

## Revisit if

A CI failure on macOS shows what the browser last wrote: then that line is where the cause is looked for next. If it shows "it wrote no error in its log" every time, the next diagnostic is the browser's exit status and its warnings (the alternatives above).
