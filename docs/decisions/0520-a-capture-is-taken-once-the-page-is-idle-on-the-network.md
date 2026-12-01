# 0520. A capture is taken once the page is idle on the network

**Status:** Accepted. Design decision, taken on 2026-12-01 by the lead. Any agent may supersede it with evidence.

**Date:** 2026-12-01

**Changes:** `ObserveTab::exchanges` in `a2m-pack-web-browser`, and through it the web probe's traffic capture and the web pack's capture during discovery; the crate design of `a2m-pack-web-browser`.

## Context

A take of an observing tab's exchanges waited only until no request already heard was awaiting its answer. A `goto` returns once the document is parsed (`DOMContentLoaded`, from the renderer), and the browser reports a request the page's script made while parsing through `Fetch.requestPaused`, from its network process, in no order guaranteed against the lifecycle event. When the lifecycle event came first, a take found nothing heard, nothing awaited, and returned at once with no requests. The web probe's capture test failed so on Windows twice (runs 46503577241 and 46623622600), and the same failure was reproduced on Linux by delaying the page's fetches past parsing.

## Decision

1. `ObserveTab::exchanges` first waits until the tab's last parsed document is idle on the network (Chrome's `networkIdle` lifecycle event, which the tab already records), or the deadline passes, and then takes the exchanges as before. It waits on a named condition; nothing sleeps.
2. A page that never goes quiet, such as one that polls, holds a take until its deadline rather than returning as soon as nothing is pending.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Lengthen the test's deadline | The take returned at once, not late; a longer deadline changes nothing |
| Wait a fixed time after `goto` | A fixed sleep as a wait, which the project forbids, and either too short on a slow machine or slow everywhere |
| Wait for the page's `load` event | A script can send its requests after `load`; `networkIdle` is the browser's own word that they have ended |
