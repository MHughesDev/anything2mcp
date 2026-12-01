# 0523. A tool list carries each tool's output schema, and hints that are true in MCP's sense

**Status:** Accepted. Design decision, taken on 2026-12-01 by a builder, on an audit of the MCP endpoint against revisions 2025-11-25 and 2026-07-28. The owner had not read this record when it was written. Any agent may supersede it with evidence.

**Date:** 2026-12-01

**Changes:** [section 220](../spec/2-kernel/220-actions-and-the-authoring-interface.md) ("Schemas": output schemas are now sent in a tool list); [section 221](../spec/2-kernel/221-the-tool-surface-agents-see.md) ("Results"); `tools/list` in `a2m-mcp`; the crate design of `a2m-mcp`.

## Context

The MCP tools page (revision 2026-07-28, "Tool" and "Structured Content"; the same text in 2025-11-25) makes `outputSchema` optional, and says that when a tool declares one, the structured content of its results conforms to it, and a client may validate it. The endpoint returned `structuredContent` for every success and listed no `outputSchema`, following section 220: output schemas were published through `tool.describe` and left out of the list because REA measured them at about 92% of its list by size. So no client could check a result, and the only way to learn a tool's output was a second call that a client does not know to make.

A published tool is called through `tool.call`. What a call of it carries as structured content is therefore that action's run: `run_id`, `tool`, `status`, `summary`, the values under `result`, and the rest of the run's fields. The tool's own output schema, the one `tool.describe` returns and the digest covers, describes `result` alone.

## Decision

1. **Every tool in a list carries `outputSchema`,** in both revisions. A built-in tool's is its action's output schema, the one the registry publishes. A published tool's is the schema of `tool.call`'s run with `result` held to the tool's own output schema as `tool.describe` gives it; a tool whose compiled target gives no output schema keeps `result` as the run's schema has it. Every structured content a call returns fits the listed schema; a failure carries none, as before.
2. **The list carries the compact form** that section 220 already allows for input schemas, every difference exact or wider: no `$schema` (2020-12 is the protocol's default), no empty `required`, `properties`, or `additionalProperties`, and each action's `next` said to be an object, its shape given by `tool.describe` and `action.describe`. The top of every output schema says `"type": "object"`, which the 2025-11-25 schema requires.
3. **A pipeline's `result` stays an object with no declared fields.** A compiled pipeline declares no outputs; what its run returns is whichever step's values it ends with. Its listed schema still promises the whole run around that result. A pipeline that declares its outputs is not built.
4. **The digest does not change.** It is of the tool's definition as published (decision 0460), which `result` in the listed schema carries unchanged; the run's fields around it are the action's, the same for every tool.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep output schemas out of the list, as section 220 said | A client cannot validate structured content, and no client asks `tool.describe` before calling. The protocol puts the schema in the list; leaving it out makes the structured content a promise nobody can check |
| List a published tool's own output schema as `outputSchema` | The structured content is the run, not the values: every success would fail the schema the list gave |
| Return only the values as a published tool's structured content | Drops the run's identifier, its state, and the approval and failure fields the agent acts on, and splits one action into two shapes |
| Give a pipeline `{"type": "object"}` as its whole output schema | Promises nothing. The run's schema around an open `result` is a real promise |
| A setting to leave output schemas out | No client is known to need it; it can be added if the list's size is shown to hurt |

## What the work showed

Measured on the test world's lists: with the full schemas the lists grew by about 150% (the `agent` toolset from 20,170 to 49,541 bytes); in the compact form by about 80% (to 36,705 bytes; `use` from 10,076 to 19,099). The output schemas are about 45% of a list. That cost is taken for a result a client can check.

## Proof

`a_calls_structured_content_fits_the_output_schema_its_list_gave` in `a2m-mcp`: a full listing in each revision, then a call of a published operation by its own name, of `a2m_tool_search`, and of `a2m_tool_call`, each of whose structured content fits the schema its list gave; the operation's listed `result` is the output schema `tool.describe` gives. The checklist holds every listed tool to an `outputSchema` of type object, and each built-in one to its action's schema in the compact form.

## What would reopen it

A client that fails on a list's size, or a budget for the list (section 220 leaves it open) that these schemas break; then a setting, or a smaller shared form of the run's fields, is the next step.
