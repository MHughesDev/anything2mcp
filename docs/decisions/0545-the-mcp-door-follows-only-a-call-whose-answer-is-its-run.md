# 0545. The MCP door follows only a call whose answer is its run

**Status:** Accepted. Design decision, made by the worker who took up two of the follow-ups of the session on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-mcp`](../architecture/crates/a2m-mcp.md), which calls it follows for a caller that asked for progress (`Core::route` in `tools.rs`). It extends [decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md), point 2, to the MCP door: a caller that asks for progress gets the answer the same call without progress gets. It leaves how `tool.call` and `run.resume` are followed ([decision 0151](0151-the-doors-take-up-the-action-registrys-second-pass.md)), the actions themselves, and every other door as they are.

## Context

The MCP door says what a call's run does to a caller that asked for progress. For a call that starts a run and waits for it, it dispatches the call with `wait_seconds` 0, takes the run's identifier from the answer, follows the run's events, and answers with `run.get` once the run ends, or with the call made once more when the run comes to rest. The crate's design names `tool.call` as such a call, and the code took every action whose input has `wait_seconds` for one.

`target.probe` and `auth.detect` take `wait_seconds` too, but they start one discovery for each surface and answer from what those discoveries found, with the runs under `runs` and no top-level `run_id`. Started with `wait_seconds` 0 they answer at once, from discoveries that have barely begun; the door then found no run to follow and passed that answer on. Since decision 0543 the same call without progress waits for each discovery to its end. The new test below showed the door's answer: `complete` false, each surface `working`, no findings. `scout.run`, `capture.stop`, `endpoints.infer`, and `spec.import`, on the `build` toolset, take `wait_seconds` and answer with no top-level `run_id` too, and with progress they too were started with `wait_seconds` 0 and answered without the wait their caller asked for, or the one the action takes when it is not said.

## Decision

1. **The door follows a call while it waits only when the action's answer is its run:** when its output is `run.get`'s, the run as the registry gives it, and its input takes `wait_seconds`. Today that is `tool.call`, by the control tool or by a published tool's own name, which starts a run, and `run.resume`, which names one. Only such a call, started without its wait, names its run at once, and only for such a call is `run.get` the answer.
2. **Every other call is dispatched as it was written,** its `wait_seconds` or its absence untouched, and the action waits as it says: `target.probe` and `auth.detect` for each discovery to its end when the call does not say, as decision 0543 has them. The caller is told two things, that the call was handed to the engine and that it was answered.
3. The test is the registry's own data, the output schema, and no list of names in the door: an action added later whose answer is a run is followed, and one whose answer is made from its runs is not.

## Alternatives

| Alternative | Why not |
| --- | --- |
| A top-level `run_id` in the answers of `target.probe` and `auth.detect` | They start one run for each surface, and the door follows one. Followed to its end, a call is answered with `run.get`, a discovery's run, not the surfaces and the sign-in claims the action makes from all its runs |
| Name `target.probe` and `auth.detect` in the door as calls not to start without their wait | A list in the door goes stale: `scout.run`, `capture.stop`, `endpoints.infer`, and `spec.import` had the same fault |
| Follow every run under `runs`, then make the call once more | The second call would answer only once each discovery had ended, which the first call, made as written, already does; and the door would have to know which actions name their runs that way |
| Mark such actions with a flag in the registry | The output schema says it already; `long_running`, which says "returns a `run_id` at once", is set on actions that do not, and is not this |

## Proof

`a_probe_and_a_sign_in_detection_with_progress_are_answered_once_their_discovery_has_ended` (`crates/a2m-mcp/src/tests/door.rs`) holds each discovery's read in the driver until one has begun, then lets it go, and calls `a2m_target_probe` with no wait and `a2m_auth_detect` with `wait_seconds` 600, each with a progress token. Before this change it failed at the probe: `complete` false, both surfaces `working`, no findings. After it, each answer is complete, the probe's with the finding its discoverer made, each was dispatched once, and its notes are the two. `progress_says_what_the_run_does_for_a_read_a_write_that_rests_and_its_resume` still passes unchanged: `tool.call` and `run.resume` are followed as before.

## Revisit if

A caller wants to be told what a discovery does while `target.probe` or `auth.detect` waits for it: then the door needs the runs before the answer, from an action that names them at once and is answered from them again.
