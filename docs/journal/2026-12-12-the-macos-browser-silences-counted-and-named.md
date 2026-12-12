# The macOS browser silences, counted and named

**Date:** 2026-12-12
**Session:** a worker under the lead's brief: count the macOS CI failures of the browser, find their cause if the evidence allows, and make the next one say why.

## What happened

- **Counted.** Over the 60 newest runs of the CI workflow (2026-12-01 to 2026-12-12, main and pull request branches), every macOS job that failed was read. 132 macOS test shard jobs ran to an end, and 5 failed (3.8 %); 39 macOS benchmark jobs ran, and 2 failed. Of 148 macOS jobs cancelled, 126 never had a runner and the rest were in runs a newer push replaced; none was stopped by its time limit. The browser's failures fall in three kinds:
  - **Silent after its first answers, while it starts** (2): the browser answered its version and made its context, then gave no answer to its first lock for 30 s with its pipe open (jobs 142848874855 and 150492657008, main at 713749a5). Classed `browser_not_owned`.
  - **Gone at once, with nothing in its log** (1): the pipe ended before the first request could be written (job 150492867384, pull request 51). Classed `browser_not_owned`.
  - **A stall during a run** (2 benchmark jobs, 150445661947 and 150451488745), and **a sign-in in a window that did not end** within 180 s (2 shard jobs, 142805113140 and 150446419704), which says nothing more.
  - The other macOS failures were not the browser: two compile errors of a Dependabot branch, the desktop pack's accessibility grant, and a race in a data-write test.
  - The same silence happened once on Windows (job 148543402609), before the first answer, for 120 s.
- **Looked for a pattern, and found none that points to a cause.** Failures came on all three runner images (20261123.0526.1, 20261130.0538.1, 20261207.0551.1; Chrome 158.0.8127.37, .89, .108 by the images' lists, since the CI log names no version), and the shards passed 27 of 27 times on the newest image. So the image is not the factor that pull request 59's journal entry suspected. Two of the three failing launches came 8 and 12 minutes into their jobs, after other test programs had started dozens of browsers; the third came inside the job's first program that starts browsers (the browser crate's own, about 100 tests, two at a time), where it is not known to be the first start. So a first launch is not what they share. One browser starts at a time in the process (decision 0134), and on macOS two tests run at a time (`tools/gate.py` runs one test program at a time), so no other start was beside it. The crates were `a2m-pack-web-ui` (2), `a2m-pack-web-browser` (1), and the product's window test (2). The CI workflow does nothing to the runner's Chrome; it is the one the runner image installs.
- **Ruled out, or left unproven:** many browsers at once (one start at a time, at most two tests); the launch deadline (the first answer came in time); the image; a first launch's work (not what the failures share). The browser's log at error level writes almost nothing, so it is an unlikely cause. Not ruled out, for want of anything on the runner that records it: the system's own scanning or update services, memory pressure, and a crash at start (the supervisor does not hand the pack a foreign program's exit status).
- **Made the next failure say why ([decision 0556](../decisions/0556-a-browser-silent-as-it-starts-is-named-with-what-it-last-wrote.md)).** The engine removed the browser's log once it answered, so what it wrote before a later silence was lost. The log is now kept while the browser runs and removed once the engine has ended it. A browser silent while it starts, at its first request, its context, or its locks, is `transient`/`timeout`, as decision 0134 meant for every silent start, and its sentence ends with the last two error lines of its log, redacted and cut as decision 0450 cuts them, or says it wrote none. A program whose pipe ended with no error in its log says that too.
- Three tests drive the crate's test program as a browser silent at start and one silent after it answered, and a real browser for the log's life; two unit tests read the end of a log. The two that touch the log's life fail with the old removal put back.

## Not done

- **No fix at the cause.** It is not known, so nothing else was changed: no deadline, no test, no assertion.
- **A tab hung during a run carries no log lines yet.** Its failure, `BrowserError::Timeout`, holds no text, and pull request 59 is reshaping it; the lines are to be added on top of that change.
- **The browser's exit status** when its pipe ends early would tell a crash from a clean exit; it needs the provider contract's supervisor to hand it over, a kernel change left for its own decision.
- Nothing was run on macOS.

## Next

Read the next macOS failure of a browser start: its last lines are where the cause is looked for. If it says the browser wrote no error, take up the exit status and the browser's warnings.
