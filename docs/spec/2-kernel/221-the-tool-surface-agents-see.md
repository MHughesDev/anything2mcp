# 221. The tool surface agents see

Every tool is generated from published files, so names, descriptions, and results are consistent across targets, and an agent needs no prior knowledge of the system. This section designs that surface. Built today: partly; [section 704](../7-project/704-readiness.md) gives the detail.

**No client is special.** Any client that speaks the protocol is served alike, whoever made it, a home-built runtime included. Nothing in the kernel knows which make of agent is calling, and conformance is tested against the protocol with at least two unrelated clients. A client's quirk, where one must be handled, is data in a profile ([decision 0058](../../decisions/0058-a-toolkit-for-developers-with-no-catalog-and-no-preferred-agent.md)). The guidance on list sizes below is cited from client makers' published advice and applies to every client.

**Three built-in toolsets.** `use` holds the control tools for everyday agents; `build` adds the authoring tools; `agent`, the combined toolset the agent plugins start, lists twenty built-in tools, the nine task-shaped tools, then the control tools of `use` not among them, then the three `a2m_action_*`, and then published tools, operations and pipelines alike, up to `tools.agent_published_max` (50), counted apart from the twenty ([decision 0513](../../decisions/0513-the-agent-toolset-lists-twenty-built-in-tools-and-up-to-fifty-published-of-every-kind.md)). A caller sees only what its role allows. Every built-in tool is an action in the [action catalog](../../reference/action-catalog.md).

**Prompts.** The server offers four MCP prompts on every endpoint ([decision 0496](../../decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md)): `wrap_a_system` (`address` required, a URL or a path; `kind` and `name` optional), `add_a_write` (`target` required), `fix_drift` (`target` optional), and `use_published_tools` (none). `prompts/get` answers one user message of text, written for the endpoint's toolset. Each argument is checked first (an address of at most 2,048 characters with no control character; a target's name and a kind of surface in the kernel's grammar) and written into the text only as one quoted value; a required argument left out, an argument the prompt does not take, a refused value, or an unknown name is invalid params (-32602), and the refusal never repeats the caller's text. A prompt holds nothing a system said ([section 502](../5-security/502-defending-against-a-manipulated-agent.md)). So a client with no plugin or skill can still learn how to wrap a system and add a write.

**One server in the client** ([decision 0506](../../decisions/0506-tools-live-in-the-engine-and-the-product-adds-nothing-to-a-client-but-its-own-entry.md)). A client sees one server, `anything2mcp`, whose list grows as tools are published; the product creates no connector or server in any client, and the only change to a client's configuration is its one entry. The agent plugins serve a combined toolset, `agent`: the authoring tools, the control tools, and the published tools up to a setting (50), the rest through `a2m_tool_search` and `a2m_tool_call` ([decision 0508](../../decisions/0508-every-door-gets-every-change-and-the-agent-plugin-serves-one-combined-toolset.md)); `build` and `use` stay.

**The instructions and prompts on the command line.** They are also topics of `docs.get` (`anything2mcp guide [topic] [--toolset] [--arguments]`), in the same words for the toolset named, `build` by default; a required argument left out shows as `<name>`.

**Toolsets shape the list.** On a shared server each toolset has its own endpoint and its own list, so an agent connected to `/mcp/orders` sees only that toolset's tools. Per-user rights are checked at call time.

**What is listed up front.** Agents choose tools less accurately past roughly 30 to 50 ([Anthropic](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool)), and OpenAI's soft target is under 20 at the start of a turn ([OpenAI](https://developers.openai.com/api/docs/guides/function-calling)). So:

- **Listed:** pipelines and the control tools, kept under 20 in total, configurable per caller.
- **Found on demand:** single operations, through `a2m_tool_search` and `a2m_tool_call`; each operation's own schema is still enforced.
- **Full listing:** a setting, or a client profile, for clients with built-in tool search.

| Control tool | Purpose |
| --- | --- |
| `a2m_tool_search` | Search operations and pipelines by plain words or module; returns names, descriptions, and schemas |
| `a2m_tool_call` | Run one operation or pipeline by name |
| `a2m_run_get` | Status, progress, result, and trace link of a run |
| `a2m_run_resume` | Continue a stopped run from its checkpoint |
| `a2m_run_cancel` | Stop a running or waiting run |
| `a2m_session_status` | Whether each target is signed in, without exposing anything |
| `a2m_session_login` | Ask the person to sign in to a target |
| `a2m_net_standing` | What kind of place each of this machine's addresses is, and which interface carries each address family's preferred default route, read from the operating system; it sends nothing ([decision 0260](../../decisions/0260-the-machines-network-facts-are-served-as-reads-of-the-local-user-one-listed.md)) |

The `use` toolset lists these eight, `a2m_tool_describe`, and the three `a2m_action_*` tools: twelve, which is its cap. Every other action is reached through `a2m_action_run`, and the list's limit `tools.listed_limit` (19 by default) leaves the rest of its places to a target's pipelines ([decision 0280](../../decisions/0280-the-use-toolset-lists-at-most-twelve-tools.md)).

**The `build` toolset lists task-shaped tools first** ([decision 0496](../../decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md), point 3; [decision 0500](../../decisions/0500-the-build-toolset-lists-the-task-tools-first-and-a-secret-is-typed-on-the-page.md)). Each is the face of one action, and each new action is a composition of actions that exist; every answer ends with its `next`. In order:

| Tool | What it does | Input | Annotations |
| --- | --- | --- | --- |
| `a2m_target_wrap` | Wrap a system in one call: make the folder a project where it is not one yet (only if it passes every other rule of a project folder), register the target at the address, scout it, and answer the report's summary and counts with the next step. Resumable; never writes to the system | `address` (required), `kind`, `name` (derived from the address's host or a path's last part when left out) | Not read-only, not destructive, not idempotent, open-world |
| `a2m_scout_report` | The scout's report, one list read whole in pages | `target`, `scout`, `part`, `limit`, `offset` | Read-only |
| `a2m_draft_lint` | Compile the drafts and report every problem | As in the catalog | Read-only |
| `a2m_draft_try` | A sandboxed trial of a drafted read | As in the catalog | Open-world |
| `a2m_draft_ready` | Make the tried reads ready and ask a person to publish; answers `needs_person` with the link | As in the catalog | A write |
| `a2m_target_status` | With a target, its state and next step; with none, every target of the project, what waits, and on whom | `target` (optional) | Read-only |
| `a2m_session_login` | Ask the person to sign in; a sign-in the person must do answers `needs_person` with the link | As in the catalog | A write |
| `a2m_secret_request` | Ask the person to type a named secret on the engine's page, where it is sealed for them alone; takes no value | `target`, `name` | Not read-only, not destructive |
| `a2m_drift_report` | The drift marks of one target or every target, what each stops, and the repairs waiting for a person | `target` (optional) | Read-only |

Then `a2m_action_search`, `a2m_action_describe`, and `a2m_action_run`, then the toolset's other actions in catalog order up to its cap of 15; the rest are reached through `a2m_action_run`. **No tool takes a secret's value from an agent:** `secret.set` refuses a value through the MCP door, `a2m_action_run` included, with `secret_value_not_taken`, and keeps it on the command line, REST, and the SDK, which are the person's own programs.

**Autonomy.** `autonomy.request` and `autonomy.status` are reached through `a2m_action_run`; the `build` instructions name them. No tool completes a grant ([decision 0512](../../decisions/0512-autonomy-grants-are-stored-by-the-actions-completed-only-on-the-page-and-counted-per-start.md)).

**Names.** `{target}_{module}_{object}_{verb}` in lowercase with underscores, at most 64 characters (`OperationName` in `a2m-core`); pipelines are named for their outcome. The build fails on duplicates or near-duplicates, and on two names that differ only by a suffix such as `_v2`. A name never carries a version: it stays the tool's name in every version of its target, and a breaking change is shown to the person who publishes it ([decision 0439](../../decisions/0439-a-tools-name-carries-no-version-and-a-breaking-change-is-named-at-publish.md)).

**Descriptions** are the biggest factor in correct use ([Anthropic](https://platform.claude.com/docs/en/agents-and-tools/tool-use/define-tools)) and are generated from a required template: purpose in the user's words; when to use it and what to prefer instead; preconditions; side effects; what it returns; limits. A tool's whole definition is bounded text: the description and every free-text field of its schemas, at most 1,024 characters each and 8,192 in all, with no character that can reorder, hide, or restyle text ([decision 0325](../../decisions/0325-what-a-browser-can-reach-and-what-a-tools-definition-may-hold.md)).

**Schemas.** Flat, about 10 parameters or fewer, enums from declared options, defaults, no extra properties, and one to three examples from recorded tests. Example inputs raised accuracy on complex parameters from 72% to 90% in Anthropic's testing ([Anthropic](https://www.anthropic.com/engineering/advanced-tool-use)). Values the system already knows, such as the session or mode, are never asked for.

**Annotations.** `readOnlyHint`, `destructiveHint`, `idempotentHint`, and `openWorldHint` are set from the effect class and key, and mean what the protocol says they mean: a published tool is read-only only as a read, destructive as every write and irreversible operation (a write may overwrite, and `false` would say it only adds), idempotent as a read or a write matched by its key, and open-world always, since it reaches a system outside the engine. A built-in tool is open-world only when it calls a published tool or observes a system, and destructive for every change but one its action declares additive. A published tool's effect class and hazard themselves are in its `_meta`, as `anything2mcp/effect` and `anything2mcp/hazard` ([decision 0523](../../decisions/0523-a-tool-list-carries-each-tools-output-schema-and-hints-true-in-mcps-sense.md)).

**A repeated call.** A call that may write can carry an idempotency key of the caller's own, in its `_meta` as `anything2mcp/idempotency_key` or as the `idempotency_key` argument of `a2m_tool_call`. Made again with the same key, it gives back the run the first call started and starts no other; this is what an agent does after a lost answer. Without a key, it lists its runs since the call was sent with `run.list` first ([section 222](222-front-doors-and-the-local-engine.md)).

**Results.** Structured content that fits the output schema the tool list gives for the tool ([decision 0523](../../decisions/0523-a-tool-list-carries-each-tools-output-schema-and-hints-true-in-mcps-sense.md)), plus a one-line summary. Concise by default. A result larger than the setting `tools.result_cap_bytes` (262,144 bytes by default) is not returned: in its place the caller gets a result that says it was truncated, which limit cut it, and its size, and a warning says to ask for less. Lists are paged by `limit` and `offset` (`tool.search`) or by `after` (`run.list`); there is no cursor, and the MCP tool list is one page; a target's own result is neither paged nor cut to a part: it is returned whole or not at all. A cursor over a target's results, and a cut that keeps part of a result, are not built yet. Every non-success names the next call:

```json
{
  "run_id": "r_8f21",
  "tool": "example_order_sheet_enter",
  "status": "needs_approval",
  "summary": "12 line items: 9 to create, 3 to update. Waiting for approval.",
  "mode": "ui",
  "diff": {"create": 9, "update": 3, "unchanged": 0, "detail": "resource://runs/r_8f21/diff"},
  "next": {"tool": "a2m_run_get", "args": {"run_id": "r_8f21"}, "when": "after the person approves"}
}
```

Over MCP the `next` hint of a success is carried inside the structured content, as above, with the action's name beside the tool's: every output schema admits `next`. Warnings go in the result's `_meta`, under `anything2mcp/warnings`. Each published tool in a list carries its target and version in its own `_meta`, under `anything2mcp/target` and `anything2mcp/version`, who wrote its description under `anything2mcp/description_by`, and its effect class and hazard under `anything2mcp/effect` and `anything2mcp/hazard`. The engine adds nothing to the description, with one exception: a tool a drift stopped is listed with one fixed sentence of the product's own before its description, and `anything2mcp/unavailable` in its `_meta` ([decision 0396](../../decisions/0396-a-tool-stopped-by-a-drift-is-listed-and-marked-never-left-out.md)). Each also carries its digest under `anything2mcp/digest`, and `tool.describe` and a full `tool.search` give the same value as `digest`: the SHA-256 of one canonical JSON object holding the tool's `name`, `description`, `input_schema`, `output_schema`, and `annotations` (`read_only`, `destructive`, `idempotent`, `open_world`) as published, so that a client can pin a tool and notice when it changes ([decision 0325](../../decisions/0325-what-a-browser-can-reach-and-what-a-tools-definition-may-hold.md), [decision 0439](../../decisions/0439-a-tools-name-carries-no-version-and-a-breaking-change-is-named-at-publish.md), [decision 0460](../../decisions/0460-a-tools-digest-is-of-its-definition-as-published-and-the-untrusted-mark-sits-on-the-output-field.md)). The version, the target, and the title are not in it, so the same definition published again keeps its digest; the sentence a drift puts first is not in it either. In the output schema, which `tool.describe` returns, each output whose field type the compiled target marks untrusted carries `x-anything2mcp-untrusted: true` on its own property, so that a client can treat those fields as data ([section 502](../5-security/502-defending-against-a-manipulated-agent.md)); an output not marked carries no such key. These keys are a contract with clients: a key is added in any release, and removed or renamed only as decision 0437 allows a break. A failure carries its next step as `fix` ([decision 0132](../../decisions/0132-the-action-registrys-second-pass-a-decline-ends-the-run-and-a-wait-reads-the-schedulers-own-table.md), [decision 0151](../../decisions/0151-the-doors-take-up-the-action-registrys-second-pass.md)).

`status` is the run's state from [section 208](208-runs-the-ledger-and-resume.md): `queued`, `validating`, `rejected`, `needs_approval`, `expired`, `running`, `needs_input`, `needs_login`, `stopped`, `completed`, `failed`, or `cancelled`. A call that could not be queued returns `busy` with a retry time and no run. Long jobs return a `run_id` at once; clients that support MCP progress notifications or long-running tasks also receive progress: a rising count and a sentence of the server's own for each event of the run that matters, never text a system gave. Traces, screenshots, files, and diffs are MCP resources linked from results, never inlined.
