# 0548. `long_running` says an action may take long, and only a run's answer names its `run_id`

**Status:** Accepted. Design decision, made by the worker who took up the follow-ups of the sessions on the tests under load, under the lead's brief. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [`a2m-actions`](../architecture/crates/a2m-actions.md), what `ActionDef::long_running` means, `ActionDef::answers_with_its_run` and `ActionDef::follow_note`, and the command face's `follow_note`; the command help of every long-running action (`anything2mcp`, `cli/parse.rs`); [`a2m-mcp`](../architecture/crates/a2m-mcp.md), which reads its test of the calls it follows from the registry ([decision 0545](0545-the-mcp-door-follows-only-a-call-whose-answer-is-its-run.md)) instead of making it itself; the text of spec sections [220](../spec/2-kernel/220-actions-and-the-authoring-interface.md), [221](../spec/2-kernel/221-the-tool-surface-agents-see.md), and [222](../spec/2-kernel/222-front-doors-and-the-local-engine.md). It changes no action's input or output, and `action.describe` still gives `long_running`.

## Context

The registry said of `long_running` that the action "returns a `run_id` at once", and the command help of each such action ended "It returns a `run_id` at once; follow it with `run get`." Thirteen actions are marked. Two of them, `tool.call` and `run.resume`, answer with their run as `run.get` gives it, and even they answer at once only when the call says `wait_seconds` 0: left out, they wait up to 60 seconds for the run to rest or end. The other eleven answer with no top-level `run_id`. `target.probe`, `auth.detect`, and `discover.run` wait for each discovery to its end ([decision 0543](0543-a-wait-is-counted-from-what-it-waits-for-and-a-discovery-is-answered-once-it-has-ended.md)) and answer from what the discoveries found, with the runs listed by surface; `scout.run`, `spec.import`, `endpoints.infer`, and `capture.stop` wait for their runs as `wait_seconds` says and answer with the scout's state and the call to make next; `draft.try` and `fixture.record` wait for a trial; `test.run` runs the publish gates; `draft.ready` does several of these in turn. What they share is that the call waits for work of the engine before it answers, and may take long. A client that took the help at its word would expect an answer at once and a `run_id` it never gets.

## Decision

1. **`long_running` means that an action may take long:** it waits for the work it starts, its runs or its gates, before it answers, as long as its `wait_seconds` or its own rule says, and an answer given before that work has ended says so. It does not say that the action answers at once.
2. **The registry tells apart the actions whose answer is their run,** by its own data: an action whose output is `run.get`'s, as every definition is finished with it, and whose input takes `wait_seconds` (`ActionDef::answers_with_its_run`; today `tool.call` and `run.resume`). The MCP door follows a call by the same test, now the registry's.
3. **The help says how the answer is followed,** from the registry (`ActionDef::follow_note`): for an action whose answer is its run, that it waits for its run as long as `--wait-seconds` says and returns the run with its `run_id`, to be followed with `run get` while it works; for every other long-running action, that it may take long, waits for the work it starts before it answers, and says so when it answers before that work has ended.
4. The spec's sections say the same, and a test holds the help to it.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Remove the mark from the actions that do not answer with a run | Each of them does wait, often for minutes; the mark is the one place a client learns that a call is not quick |
| Make every long-running action answer at once with a `run_id` | The actions that answer from several runs have no one run to name, and decision 0543 has them wait so that their answer says something about the surface |
| Write the sentence by hand into each action's summary | The summaries would say it thirteen times and drift; the registry's output schema already tells the two kinds apart |

## Proof

`a_long_running_actions_help_names_a_run_id_only_where_its_answer_is_its_run` (`crates/anything2mcp/src/cli/parse.rs`) reads every action's help: none says "at once;"; the actions whose output is `run.get`'s and that take `wait_seconds` are exactly `tool.call` and `run.resume`, and each says it returns the run with its `run_id`; every other long-running action says it may take long and names no `run_id`. Before this change it failed at `tool.call`, whose help said "It returns a `run_id` at once".

## Revisit if

A client needs to tell from the registry alone how long an action may take, or an action comes to answer with a run that is not `run.get`'s.
