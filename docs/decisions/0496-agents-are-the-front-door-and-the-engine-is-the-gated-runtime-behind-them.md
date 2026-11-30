# 0496. Agents are the front door, and the engine is the gated runtime behind them

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this session's direction, and this record states the direction in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It narrows two lines of [SCOPE.md](../../SCOPE.md): that prompts are not served, and that no client profile is shipped. It leaves [decision 0058](0058-a-toolkit-for-developers-with-no-catalog-and-no-preferred-agent.md), point 3 (no preferred agent), and rule 1 as they are.

**Date:** 2026-11-28

**Changes:** what the MCP door serves (spec sections [221](../spec/2-kernel/221-the-tool-surface-agents-see.md) and [222](../spec/2-kernel/222-front-doors-and-the-local-engine.md)); who drafts a write ([section 402](../spec/4-building-tools/402-the-scout-and-who-does-what.md)); the order of the `build` toolset's list; which faces take a secret's value; what ships beside the binary for agents ([section 404](../spec/4-building-tools/404-setup-and-ease-of-use.md), [section 605](../spec/6-running-it/605-packaging-and-release.md)); SCOPE.md; the README.

## Context

A person reaches the product through an agent they already use: a coding agent, a desktop chat client, or one they built. That agent already reads files, writes files, and judges what a field means. The engine is what such an agent lacks: a deterministic runtime that records a write before it acts, proves it after, waits for a person to approve, and keeps every secret out of what it answers. The review of 2026-11-28 ([section 701](../spec/7-project/701-prior-art.md)) found that the projects nearest to this one either generate a separate server per system or replay a recording with no gate, and none puts the agent's build-time judgment in front of a gated runtime. The owner directed that the product be built around that split.

## Decision

1. **Anything2MCP is one MCP server that builds tools and serves them.** It does not generate a separate server per system. The `build` toolset authors tools; the `use` toolset serves the published ones. A target folder kept in git is the portable unit a person makes and moves.
2. **The server describes itself.** On connection it sends MCP `instructions` that say what the two toolsets are for, the order in which a tool is built, and what an agent never does. It serves four MCP prompts: `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`. Their text has one source, the guides in `crates/a2m-actions/guides/`, and holds nothing from a wrapped system. So any MCP client can build and use tools with no skill or plugin installed; a skill or a plugin is an optional extra.
3. **The `build` toolset lists task-shaped tools first.** In this order, the MCP faces (`a2m_<noun>_<verb>`) of the actions `target.wrap`, `scout.report`, `draft.lint`, `draft.try`, `draft.ready`, `target.status`, `session.login`, `secret.request`, and `drift.report`. Each is the face of one action, and each new action is a thin composition of actions that exist: nothing new lives in a front door. `a2m_action_search`, `a2m_action_describe`, and `a2m_action_run` stay listed, after them. Every answer ends with its `next` step.
4. **The developer's agent may draft writes.** It writes them as plain target files, with its own file tools or `draft.write`, and declares each write's effect class, hazard, and read-back. Compiling, linting, the publish gates, and approval by a person are unchanged. The agent never approves and never publishes: those stay a person's acts on the engine's page ([decision 0012](0012-approvals-happen-out-of-reach-of-the-agent-and-bind-to-the-diff.md)). Section 402 says "the developer or the developer's agent drafts writes", and the judgment stays with the person who approves.
5. **No tool in an agent's toolset takes a secret's value.** A secret or credential is typed by the person: on the engine's own page, reached through a link an action returns (`session.login` for a sign-in, `secret.request` for a named secret), or on the command line (`anything2mcp secret set <name> --stdin`). `secret.set` refuses a call through the MCP door, `a2m_action_run` included. Rule 4 already kept secrets out of what a caller receives; this keeps them out of what an agent sends.
6. **Packaging for agents.** Beside the binary the project ships, generated from one source of skills (`agent/skills/`) and one MCP entry: a Claude Code plugin with its marketplace file at the repository's root; an Agent Plugins 1.0 package, for the clients that read that format; and, later, an `.mcpb` bundle for a desktop chat client. The MCP entry starts `anything2mcp stdio` through `npx`, with `uvx` as the alternative, and the local binary until the packages are published.
7. **Client profiles ship for the common clients.** `client.connect` ships profiles, as data, for `claude-code`, `cursor`, `codex`, `claude-desktop`, and `vscode`, all treated alike, so that `anything2mcp connect <client>` writes that client's file after showing the change. No client is special: a profile is data that says where a client keeps its configuration and in what shape, nothing in the kernel branches on it, and a profile the person keeps under the same name wins over the shipped one.

## What was inferred

- The direction named the task tools by short names: wrap, ready, status, sign-in request, and drift report. A tool's name is generated from its action's name (`a2m_<noun>_<verb>`, AGENTS.md "One registry"), so the names above are the generated ones: `target.wrap`, `draft.ready`, `target.status`, `session.login`, and `drift.report`. Three of the actions existed already and are reused.
- Rule 9 is read as naming the systems tools are built over. The agent clients a profile or a plugin installs into are named where an install needs them, as AGENTS.md and CLAUDE.md already do. [Decision 0499](0499-proposed-rule-9-says-it-names-wrapped-systems-and-not-the-agents-that-call-the-product.md) proposes that rule 9 say so in its words; until the owner answers, the profiles are named for their clients, and nothing else is.
- The REST and SDK faces of `secret.set` are not agent toolsets. Whether they keep it is the builder's choice, recorded with the code.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Generate one MCP server per wrapped system | Each would carry its own runtime, gate, and vault; the guarantees would be copied instead of held in one place |
| Make the plugin the only way in | A client with no plugin support would get a bare tool list; the server's own instructions and prompts reach every client |
| Let the agent pass a secret it was given | The agent's context is the place a manipulated agent leaks from ([section 502](../spec/5-security/502-defending-against-a-manipulated-agent.md)) |
| Keep no client profile, only the generic block | Every person would write their client's file by hand; a profile is data and makes no client special |

## Revisit if

A common client cannot use the instructions or prompts; or a client's configuration cannot be written from data.
