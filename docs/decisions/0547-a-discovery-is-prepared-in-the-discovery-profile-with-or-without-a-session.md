# 0547. A discovery is prepared in the discovery profile, with or without a session

**Status:** Accepted. Design decision, made by the worker who took up the follow-ups of the sessions on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-pack-web-ui`](../architecture/crates/a2m-pack-web-ui.md), the profile a tab of the `ui` and `page_http` drivers opens in during a discovery (`tab_setup` in `driver.rs`). It extends [decision 0544](0544-a-discovery-with-no-session-is-prepared-in-the-discovery-profile.md) to a discovery under a session. It leaves the engine, which still asks for the surface's session in a discovery, the discoverers, and every other posture as they are, and changes no public contract.

## Context

A discovery prepares the surface's driver within its prepare time, then runs each discoverer within the seconds its manifest declares. Decision 0544 had a discovery with no session prepare the `ui` driver's tab in the profile `discovery`, the one the web pack's discoverers look through, so that the one browser the discovery needs is started while the driver is prepared. A discovery of a surface whose sign-in the files declare runs under the person's session (the engine leases it), and there the driver's tab was still opened in the session's own profile, with the session's state placed into it. The discovery then started two browsers: the session's, inside the prepare time, and `discovery`'s, inside the first discoverer's seconds, where a start that waits for others ([decision 0134](0134-one-browser-starts-at-a-time-and-a-silent-start-is-slow-not-foreign.md)) is a wait counted before what it waits for ([decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md)): `web_auth` declares 30 seconds for one page.

Nothing of a discovery reads through the session's browser. The discoverers' scope carries no session, and they look as nobody, through the profile `discovery`; the web pack's discoverers do not use the sandbox port at all, and no other pack's discoverer is chosen for a web surface.

## Decision

1. **A discovery's tab is opened in the profile `discovery`, with or without a session.** In the discovery posture the `ui` and `page_http` drivers take no state from the lease and place none: the one browser the discovery needs is the discoverers', started while the driver is prepared, and each discoverer's seconds go to its pages.
2. **The prepare time keeps the one start.** A driver's prepare is declared to include a browser start: the web pack states three minutes for it, the launch deadline and the calls that open the tab ([decision 0427](0427-a-mode-states-how-long-its-prepare-may-take-and-the-engine-honours-it-under-a-ceiling.md)). That is what the prepare waits for, and it is counted from there; it is not the fault 0543 forbids. What the start itself waits for, the gate of other starts, is held by each other start only to its first answer since that gate was put back to decision 0134's words.
3. A tab of a discovery is kept warm, if at all, as a tab of no session, as one of a discovery with no session is.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep the tab in the session's profile, and also start the `discovery` browser while the driver is prepared | Two starts in a prepare whose time is set for one (0427), and the person's state placed into a browser that nothing of the discovery reads through |
| Raise the discoverers' declared seconds | A manifest's bound says what a page load may take; a start that waits for others has no fixed bound (0544) |
| Have the engine ask for no session in a discovery | The engine's design runs a discovery under the surface's session for every kind of surface; an HTTP surface's discovery may need it. That is the engine's choice, not the web pack's |
| Have the discoverers look through the session | A discovery's scope carries no session, by design; whether one should is an open question of the probe's design, not this fault's fix |

## Proof

`a_discovery_under_a_session_is_prepared_in_the_profile_its_discoverers_look_through` (`crates/a2m-pack-web-ui/tests/sign_in.rs`) signs in through `form_login`, then prepares the `ui` driver in the discovery posture under the session's lease. Before this change the tab opened in the session's browser and no browser of `discovery` was started (`left: 0, right: 1`); after it, the one browser started is `discovery`'s, its tab is the driver's, and the session's browser holds none.

## Revisit if

A discoverer comes to read a web surface through the sandbox port under the person's session, or the probe's design settles that a discovery looks through a session marked for it: then the driver's tab follows the session again, and the discoverers' browser is started with it.
