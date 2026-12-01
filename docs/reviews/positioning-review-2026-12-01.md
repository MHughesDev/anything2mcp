# Positioning review, 2026-12-01

The owner asked that the README stop reading as a rulebook and say plainly what the product is: an MCP server that serves the tools that build tools to a person's agent, so the agent can make MCP tools over software the person already has access to, which the same server then serves. Two read-only audits checked the documents and the running system against that statement, the second by driving the MCP door alone against the test application.

## What the product precisely is

One local MCP server (`anything2mcp stdio --toolset use|build|agent`, a proxy to the engine of the machine). It serves its own tools (12 in `use`, 15 in `build`, 20 in `agent`, with `a2m_action_run` reaching every other action) and the tools a person has published, from the same endpoint. It does not produce a separate MCP server per target or version. Over MCP alone, an agent goes from an address to a publish link for reads with no terminal step; the person's approval, through the operating system's prompt, is the one step left, as designed.

## Findings and where each went

| # | Finding | Severity | State |
| --- | --- | --- | --- |
| 1 | The served instructions and prompts told the agent never to write to a real business application, a builders' rule (rule 10) leaking into product text; it contradicts published write tools | Contradicts the positioning | Closed: the text now says a drafted write is tried only against declared test records, and a published write changes the person's system after their approval |
| 2 | The served guidance told the agent not to name a real application in a file name (rule 9, a builders' rule) | Contradicts | Closed: removed from `guidance.md` |
| 3 | The README led with rule-like statements, decision numbers, and internal words | Weakens | Closed: the README and both package pages rewritten around the positioning, with the guarantees stated as benefits |
| 4 | The README garbled "plan" as "compiled target" in places | Cosmetic | Closed with 3 |
| 5 | A drafted write cannot be tried before publish (`draft.try` refuses it), and the `write_round_trip` gate is not built; a write's fixture is written by the agent and its first real run is a call under approval | Blocks the positioning for writes | Open: the README says so. Roadmap: build `draft.try` for writes against declared test records, and the `write_round_trip` gate |
| 6 | `a2m_target_wrap` without `kind` fails, while the instructions said to wrap with the address only; the failure's fix names `target.add` | Weakens | Instructions closed (they name `kind`); the fix text is part of 7 |
| 7 | A failure's `fix` names a terminal command (`anything2mcp binding promote`, `scout run --files`) to an agent on MCP | Weakens | Open: render each `fix` by the face the caller came through |
| 8 | The file, command, and data packs stop on a first wrap until a protected setting is changed by hand (`allowed_roots`, `program.digests`, `store`), and some `not_looked_at` entries carry no fix | Weakens | Open |
| 9 | `draft.ready` refuses the whole version when one read failed, and its fix says to delete drafts rather than to name `tools` | Weakens | Open |
| 10 | A client already connected does not hear of newly published tools (no `tools.listChanged`); the `use` toolset lists pipelines up front and finds operations by search | Weakens | Open: the README says how tools are found. SCOPE.md already records the missing change notice |
| 11 | The page for a publish said "nothing here can approve this write" when no prompt is available | Cosmetic | Closed |
| 12 | The served `agent` instructions did not mention autonomy levels; `use` named only `build` as where tools are made | Weakens | Closed |
| 13 | The design summary (section 101) still called the product a toolkit a developer points at a system, without the agent front door | Weakens | Closed: 101 now says it is an MCP server that serves the building tools to the agent |
| 14 | SCOPE.md is written for contributors | Cosmetic | Closed: it opens with a plain summary |
| 15 | `connect` refuses outside a project, and `a2m_target_wrap` makes a project only when the server was started with `--project`, so a person runs `init` before connecting | Weakens | Open: the README and the guide say to run `init` first; PS2 is to let `connect` make the project |
