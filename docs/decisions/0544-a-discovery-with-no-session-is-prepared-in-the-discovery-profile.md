# 0544. A discovery with no session is prepared in the discovery profile

**Status:** Accepted. Design decision, made by the worker who looked into the nightly tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-pack-web-ui`](../architecture/crates/a2m-pack-web-ui.md), the profile a tab of the `ui` driver opens in (`tab_setup` in `driver.rs`). It changes no public contract.

## Context

A discovery of a web surface prepares the surface's driver, within the sandbox's prepare time, and then runs each discoverer within the seconds its manifest declares. With no session, the driver's tab was opened in the profile `anonymous`, and the web pack's discoverers look through the profile `discovery`. A discovery so started two browsers: one while it was prepared, and the second inside the first discoverer's own seconds. `web_auth` declares 30 seconds for one page. Browsers start one at a time in the process ([decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)); on a busy machine the second start waited for others and `web_auth` was cut at its bound, with no finding, so that `auth.detect` named the surface's sign-in method `unknown` even once [decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md) had it wait for the discovery's end.

## Decision

In the discovery posture, a tab of the `ui` driver with no session opens in the profile `discovery`, the one the discoverers use. The one browser a discovery needs is started while the driver is prepared, and each discoverer's seconds are spent on its pages. `discovery`, like `anonymous`, is a reserved profile no session may lease. Every other posture with no session browses as `anonymous`, as before.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Raise `web_auth`'s declared seconds | A manifest's bound says what a page load may take; a start waiting on others has no fixed bound |
| Have the discoverers look through `anonymous` | `anonymous` is the profile of every run with no session, in every posture; the discoverers' profile is kept apart from the reads and tries a person's tools make |

## Proof

With every browser start held 10 seconds longer and four busy processes, `sign_in_detect::each_sign_in_variant_of_case_13_is_classified_and_recommended_and_nothing_is_sent` still failed with level `unknown` after decision 0543 alone (three in three), because `web_auth` was cut at 30 seconds; with this decision as well it passed three in three, and two in two at 20 seconds.

## Revisit if

A discoverer comes to need a profile of its own; then the driver is prepared in that one.
