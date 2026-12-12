# 0549. A call tells the door the runs it waits for, and the door follows them

**Status:** Accepted. Design decision, made by the worker who took up the follow-ups of the sessions on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-actions`](../architecture/crates/a2m-actions.md): `RunTap`, `Request::telling_runs_to`, the call's tap that a step or `action.run` hands on, and `submit_discovery`, which tells it each discovery it starts or is given back; [`a2m-mcp`](../architecture/crates/a2m-mcp.md): what the door follows for a call whose answer is not its run (`with_progress` in `protocol.rs`, `Following::of_the_call` and `Core::caught_up` in `tools.rs`). It extends [decision 0545](0545-the-mcp-door-follows-only-a-call-whose-answer-is-its-run.md): such a call is still dispatched as it was written and answered as the same call without progress is. It changes no action's input, output, or wait, and no other door.

## Context

With progress, `target.probe` and `auth.detect` said "The call was handed to the engine." and then nothing until "The call was answered.", while their discoveries ran for up to the bound of their discoverers' manifests ([decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md)). The same held for `discover.run`, `scout.run`, and `spec.import`. Each discovery is a run of its own, with events a caller may read with `run.events`, but the door could not know which: the call names its runs only in its answer, and the door may not guess them from the runs of the same caller, since another call of that caller may start runs at the same time.

## Decision

1. **A request may carry a tap** (`Request::telling_runs_to`). The dispatcher hands it to the call. A call tells it the identifier of each run it starts, or is given back, and waits for before it answers: today every discovery, in `submit_discovery`, the one place each of these actions starts one. A step dispatched for the call, and `action.run`, hand the call's tap on. Only identifiers are told; nothing is told when no tap was given, and a tap nobody reads any more is let be.
2. **The door gives a tap to every call it dispatches as written for a caller that asked for progress,** and follows each run the tap tells it from its first event, as the caller, through `Kernel::next_events_from`, beside a run the call continues. It says "The call waits for the run `<id>`." once for each run, and names the run in each change of state, since one call may wait for several runs at once. Notes are the same sentences of the crate's own as for any followed run: nothing a system said is passed on.
3. **What a run said before the call answered is told before the answer,** read once more without a wait when the dispatch has ended. A run the call no longer waits for, such as a discovery past the `wait_seconds` of `auth.detect`, is not waited for by the door either.
4. The call's answer, its wait, and the number of dispatches are as before.

## Alternatives

| Alternative | Why not |
| --- | --- |
| The door finds the runs by listing the caller's runs that began after the call | Another call of the same caller may start runs at the same time, and the door would tell what they do as if they were this call's |
| The action answers at once with its runs, and the door follows them and makes the call again | Decision 0545 has a call with progress answered as the same call without it; a second dispatch would be a second probe |
| The kernel streams progress notes of its own to the door | The door already reads a run's events and makes its sentences from them; a second kind of note would be a second vocabulary for the same events |
| Leave the probe silent | A caller that asked for progress is told nothing for up to minutes, and a client that ends a call it hears nothing from ends it |

## Proof

`a_probe_and_a_sign_in_detection_with_progress_are_answered_once_their_discovery_has_ended` (`crates/a2m-mcp/src/tests/door.rs`), the test of decision 0545 extended, reads the stream of a probe and of a sign-in detection while each discovery's read is held in the driver: the door has said that the call waits for the run, and that the run is `running`, before the read is let go. Once answered, each run the answer lists was named first in the note that the call waits for it and last in its final state, every note between the first and the last is of one of them, and the answer is complete. Before this change it failed at its 60-second wait for a note after "The call was handed to the engine.".

## Revisit if

An action comes to wait for runs it does not start through `submit_discovery`, such as the scout's trials, and a caller needs to hear of them; or the notes of many runs at once prove too many for a client.
