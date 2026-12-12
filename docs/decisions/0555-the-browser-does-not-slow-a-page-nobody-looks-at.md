# 0555. The browser does not slow a page nobody looks at

**Status:** Accepted. Design decision, made by the worker who looked into the benchmark's macOS failures of 2026-12-12, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

**Changes:** [`a2m-pack-web-browser`](../architecture/crates/a2m-pack-web-browser.md), `FIXED_ARGUMENTS` (`launch.rs`), which gains `--disable-background-timer-throttling`, `--disable-renderer-backgrounding` and `--disable-backgrounding-occluded-windows`. It keeps the rule of the list: no flag that switches the sandbox off, hides that the browser is automated, or alters what the browser reports about itself.

## Context

**These flags are not proved to cure anything.** They are taken as standard hardening for a browser that automation drives, and this record says so first because the failures that led to them are not explained.

On 2026-12-12 the benchmark's job on `macos-latest` failed twice in scenario `promotion_speedup`, on two branches that touch neither the browser nor the engine, after 24 passes before that day; the Ubuntu and Windows jobs passed every time. In both, one UI read through the engine's own browser stalled for 30 to 60 s where it takes 0.2 to 0.5 s ([decision 0553](0553-a-wait-that-gives-up-shows-the-run-as-it-stands-then.md) and [decision 0554](0554-a-looks-timeout-says-what-it-waited-for.md) are the two answers' own faults). The one thing that sets the failing runs apart is the runner's image:

| macOS runner image | macOS | Google Chrome | Runs | Failed |
| --- | --- | --- | --- | --- |
| `macos-26-arm64` 20261130.0538.1 | 26.7.2 | 158.0.8127.89 | 13 | 0 |
| `macos-26-arm64` 20261207.0551.1 | 26.7.3 | 158.0.8127.108 | 5 | 2 (jobs 150445661947, 150451488745) |

On macOS the engine drives the image's `Google Chrome.app`, so the new image changed both the system and the browser under the benchmark. On Linux the scenario did not fail once in about 45 runs, under CPU load pinned to one core, with the steps of a run timed from the engine's tail to the browser's protocol; nor in 21 runs with the browser's and its renderers' processes stopped by signal for 0.5 to 45 s at a time, where the engine ended each wait at its own deadline (5 s for keeping a tab warm) and went on. No stall of the engine's runtime, its store, or its writes to the browser was seen. So something on that runner kept the browser from answering for 30 s or more, and what it was is not known. A diagnostic run of the benchmark on that image, timing each phase, was prepared and not run.

A headless browser's tab, and a window behind others, is what Chrome takes for a page in the background: it may throttle its timers, lower its renderer's priority, and treat a covered window as hidden. The launch arguments switched none of that off, and no decision had looked at them. Playwright and Puppeteer launch Chromium with all three flags by default (read from their sources: Playwright 1.58.2, `lib/server/chromium/chromiumSwitches.js`; Puppeteer 26.1.0, `ChromeLauncher.defaultArgs` in `src/node/ChromeLauncher.ts`).

## Decision

1. **Every browser the engine starts takes the three flags,** each with its reason beside it in `FIXED_ARGUMENTS`: a background page's timers keep their pace, its renderer keeps its priority, and a covered window is not taken for hidden.
2. **They change nothing a page or a person can see of the browser:** not the sandbox, not `--enable-automation`, not the user agent or what the browser reports about itself. They change only how the browser schedules work in a page nobody is looking at, which for the engine is every page.
3. Nothing is claimed for them beyond that. The macOS stalls stay unexplained until a run on the image that failed shows where the time went.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise the benchmark's waits, or retry the scenario | It would hide a stall of 30 s or more in a read that takes half a second, and the stall would be met by people as well |
| Wait for a diagnosis before changing the launch | The flags are what the two common automation libraries start Chromium with, for the same reason; holding back hardening the rule of the list allows, until a diagnosis that needs runs on a shared runner, gains nothing |
| Pin the runner to the older image | The image is GitHub's to retire, and people run the engine on the new system and browser too |

## Proof

`a_page_nobody_looks_at_is_not_slowed_by_the_browser` (`launch.rs`) checks that every launch, with and without a window, holds the three flags, and `the_launch_arguments_never_switch_the_sandbox_off_or_hide_automation` still passes over the longer list. The crate's tests against a real browser (Chromium 1243 on Linux) all pass with them. Whether they cure the macOS stall is not proved.

## Revisit if

The benchmark's macOS job stalls again on a read with these flags in place: then they did not cure it, and the cause is looked for elsewhere, starting with a timed run on that image. Or a run shows a flag doing harm: a page that behaves differently, or a browser that uses noticeably more power or memory.
