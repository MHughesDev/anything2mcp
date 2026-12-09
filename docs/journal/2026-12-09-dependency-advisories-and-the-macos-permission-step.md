# Dependency advisories and the macOS permission step

**Date:** 2026-12-09
**Session:** one agent, keeping `main`'s checks green while other pull requests wait on them.

## What happened

- **Three advisories and a yanked release.** `cargo deny` began failing on every branch: three new advisories against `serde_json` 1.0.154 and the yank of `serde` 1.0.229. The lock file moves to `serde_json` 1.0.157 and `serde`, `serde_core` and `serde_derive` 1.0.230, and both third-party notices files are written again with `tools/notices.py write`. Nothing else changes.
- **The macOS permission step.** On this pull request's first run, the desktop pack's macOS job failed every test that reads through the accessibility interface, although the grant step wrote each test program into the permission database and the database held them. It was the job's first failure in sixteen runs on the same runner image (macos-15-arm64 20261130.0572), so the grant itself did not change. The permission service had kept what it read before the grant. The step had tried `launchctl kickstart -k system/com.apple.tccd`, which on these images always answers that there is no such service, and then `killall tccd` with its result hidden. The step now stops every copy of the service by process, waits for them to exit, logs the copies before and after, and pauses before the tests ask again. The next failure of this kind shows in the log whether the stop took.

## Not done

Nothing was learned about why the cached answer survived once in sixteen runs. If it happens again with the stop shown in the log, the next step is to check the program's trust after the grant and fail the step there, naming the program, rather than in the tests.

## Next

Merge `main` into the open pull requests 50 and 51 and take them to green on all three systems.
