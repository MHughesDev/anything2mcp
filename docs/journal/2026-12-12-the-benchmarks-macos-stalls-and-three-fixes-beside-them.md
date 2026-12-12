# The benchmark's macOS stalls, and three fixes beside them

**Date:** 2026-12-12
**Session:** a worker under the lead's brief, looking into the two failures of the benchmark's macOS job.

## What happened

- **The failures.** The benchmark job on `macos-latest` failed twice in scenario `promotion_speedup`, on branches that touch neither the browser nor the engine. In job 150445661947 a UI read came back after the 60 s wait as `running`, with seven events and its result; in job 150451488745 a UI read failed `transient`/`timeout`, "The deadline passed before the request was sent to the browser.", with seven events. In both, one read through the engine's browser stalled for 30 to 60 s where it takes 0.2 to 0.5 s.
- **The runner image is what sets them apart.** Both failures ran on `macos-26-arm64` image 20261207.0551.1 (macOS 26.7.3, Google Chrome 158.0.8127.108): 2 failures in 5 runs. On the image before it, 20261130.0538.1 (macOS 26.7.2, Chrome 158.0.8127.89), 13 runs and none failed. On macOS the engine drives the image's own Chrome, so the image changed the system and the browser together.
- **Not reproduced on Linux.** About 45 runs of the scenario under CPU load pinned to one core, a build that timed each phase of a run from the engine's tail to the browser's protocol writes, and 21 runs with the browser's and its renderers' processes stopped by signal for 0.5 to 45 s at a time: no failure, no stall of the engine's runtime, store, or writes, and every stopped browser ended its wait at the engine's own deadline (5 s for keeping a tab warm), with no growth. The cause of the stall is not known.
- **Three fixes, at the faults the failures showed:**
  - A wait that gives up reads the run once more, so its status agrees with the events and result read after it (decision 0553). The first failure's `running` beside a result was that.
  - A look's timeout says what it waited for (`Waited`), and the text "before the request was sent to the browser" is kept for a request that was not written; a look the browser had and did not answer says so. Dispatch, retries and doubt are unchanged (decision 0554). The second failure's text was false in this way.
  - Every browser starts with `--disable-background-timer-throttling`, `--disable-renderer-backgrounding` and `--disable-backgrounding-occluded-windows`, as Playwright 1.58.2 and Puppeteer 26.1.0 start Chromium (read from their sources). Taken as hardening, and the record says plainly that they are not proved to cure the stall (decision 0555).
- **Tested:** `a2m-actions` and `a2m-pack-web-browser`, the latter against Chromium 1243 on Linux; the new wait test fails without its fix.

## Not done

- A timed run of the benchmark on the macOS image that failed, which would show where the 30 to 60 s went (in the engine's tail, a step, or the browser's answers). Its instrumentation was built and not run, since it needed a temporary workflow on a shared branch.

## For the owner

Nothing.

## Next

Watch the benchmark's macOS job on the new image with decision 0555's flags. If a read stalls again, the flags did not cure it: run the timed benchmark on that image and follow the phase that stalls.
