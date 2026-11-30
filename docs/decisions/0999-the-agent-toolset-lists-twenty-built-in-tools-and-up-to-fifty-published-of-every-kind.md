# 0999. The agent toolset lists twenty built-in tools, and up to fifty published tools of every kind

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it.

**Date:** 2026-11-28

**Builds** point 5 of [decision 0508](0508-every-door-gets-every-change-and-the-agent-plugin-serves-one-combined-toolset.md). It **keeps** the `use` and `build` toolsets, their caps ([decision 0280](0280-the-use-toolset-lists-at-most-twelve-tools.md), [decision 0500](0500-the-build-toolset-lists-the-task-tools-first-and-a-secret-is-typed-on-the-page.md)), and `tools.listed_limit` unchanged.

**Changes** `BuiltInToolset` (a third variant, `Agent`, and `BuiltInToolset::lists_others`); `ActionRegistry::toolset`; the setting `tools.agent_published_max` ([section 226](../spec/2-kernel/226-configuration.md)); `a2m-mcp`'s tool list; a guide of instructions for the toolset.

## Decision

1. **The built-in part is exactly a named list of twenty.** `AGENT_FIRST` names the nine task-shaped tools of `build`, then the eight control tools of `use` not among them (`tool.search`, `tool.describe`, `tool.call`, `run.get`, `run.resume`, `run.cancel`, `session.status`, `net.standing`; `session.login` is already in the first nine), then `action.search`, `action.describe`, `action.run`. Unlike `build`, the toolset adds no other action marked for `use` or `build` under a cap: its cap is the length of its list. Section 221's guidance is under 20 tools at the start of a turn; this part is twenty, at that line and not over it.
   - *Rejected:* `build`'s rule, the named list then other marked actions to a cap. Every place past the twenty would hold an authoring action an agent reaches through `action.run` anyway, and would push the list further past the guidance.
2. **Up to fifty published tools follow, operations and pipelines alike,** in the order `tool.search` gives them, counted by `tools.agent_published_max` (50 by default, 0 to 200), apart from the twenty. The rest are found with `a2m_tool_search` and called with `a2m_tool_call`. With `tools.full_listing`, every published tool is listed, to the ceiling of 200, as on the other toolsets. So the list up front can reach seventy, past section 221's line of 20 to 50: decision 0508 chose that count for the plugin, so that the tools a person published are seen by name; a person who wants fewer sets the setting lower.
   - *Rejected:* pipelines only, as `use` lists them. A first target has operations and rarely a pipeline, so the plugin's agent would see none of the tools its person just published.
   - *Rejected:* counting the twenty inside one limit, as `tools.listed_limit` counts them. Decision 0508 names the cap as a count of published tools.
3. **Its instructions are a guide of their own,** `guides/instructions/agent.md`, served for the toolset as the other two are and as `docs.get` serves them. One source still holds each text; the three guides share sentences, and a test holds that every tool each names is one its toolset lists.
   - *Rejected:* rendering `build`'s guide with `use`'s appended. `build`'s first paragraph says published tools are called from the `use` toolset, which is false here.

## Proof

| Claim | Test |
| --- | --- |
| The list is the task tools, then the control tools, then `action.*`, at most twenty | `a2m-actions` `tests/catalog.rs`: `the_agent_toolset_lists_the_task_tools_then_the_control_tools_then_the_three_that_reach_the_rest` |
| Every tool listed in every toolset resolves to its action | `a2m-actions` `tests/catalog.rs`: `every_tool_listed_in_every_toolset_resolves_to_its_action` |
| The door lists the twenty, then published tools of every kind up to the setting | `a2m-mcp` `tests/checklist.rs`: `a_list_holds_the_control_tools_and_the_pipelines_and_a_setting_widens_or_narrows_it` |
| The instructions and prompts on `agent` name only tools it lists | `a2m-mcp` `tests/prompts.rs`, both doors; `a2m-actions` `prompts.rs` |

## Revisit if

A client's tool choice is seen to degrade with the plugin's list; then the default count comes down, or published tools move behind search as `use` does.
