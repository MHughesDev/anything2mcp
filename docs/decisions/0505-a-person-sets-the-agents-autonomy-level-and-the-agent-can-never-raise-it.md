# 0505. A person sets the agent's autonomy level, and the agent can never raise it

**Status:** Accepted. Owner decision, taken on 2026-11-28. The owner gave the lead authority over every decision of this direction, and said of this one: "I want full capability and access, set by the human." The rest of the wording is the lead's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)); the owner asked that the words above be quoted. It **narrows rule 2** of AGENTS.md, by the owner's direction, as point 8 says. It **sharpens** [decision 0215](0215-whether-a-person-may-pre-approve-an-action-that-leaves-nothing-to-read-back.md): standing approval becomes one case of the `trusted` level. It **supersedes in part** [decision 0066](0066-configuration-in-layers-that-may-only-tighten-and-a-bar-that-is-measured.md): its rule that layers only tighten now has one exception, a grant a person makes as point 3 says. It leaves [decision 0241](0241-protected-settings-loosen-only-from-an-administrators-file-and-every-key-says-whether-it-is-built.md) in force and uses its check. It builds on [decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md) and, for the home server, [decision 0497](0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md).

**Date:** 2026-11-28

**Changes:** rule 2's wording in AGENTS.md; [spec section 227](../spec/2-kernel/227-autonomy-levels-and-the-permission-settings.md) (new); sections [212](../spec/2-kernel/212-policy-and-approvals.md), [226](../spec/2-kernel/226-configuration.md), [502](../spec/5-security/502-defending-against-a-manipulated-agent.md), and [503](../spec/5-security/503-approval-and-sign-in-surfaces.md); SCOPE.md's "People and agents" and "Configuration" tables; the roadmap.

## Context

Until now every write and every publish waited for a person at the machine. That is safe, and it is slow for a person who wants their agent to do real work on their own systems without stopping at every step. The owner directed that the person, and only the person, choose how much the agent may do without asking, up to everything.

The danger is the agent itself. Text from a wrapped system reaches the agent, and [section 502](../spec/5-security/502-defending-against-a-manipulated-agent.md) assumes the agent may be steered. A level the agent could set would give a poisoned page full control. A coding agent has a shell and can edit files, so a grant cannot be a command the agent can run or a file it can write.

## Decision

1. **Five levels.**

   | Level | What it allows |
   | --- | --- |
   | `read-only` | No write at all, even with approval |
   | `ask` | Every write and every publish waits for a person. The default |
   | `trusted` | A reversible write runs without approval; an irreversible write and a publish ask |
   | `full` | Writes and publishes run without approval |
   | `dry-run` | Everything is planned and previewed; nothing that writes is sent |

2. **Scope.** A level applies at a scope: the default, a project, a target, an environment (`test`, `staging`, `production`), a toolset, an operation, or a caller connection, with a record filter. The narrowest scope wins, so "full everywhere except production" is two grants: `full` by default and `ask` for `production`.
3. **A grant is a person's act.**
   - **On an interactive machine,** a grant is proved as an approval is proved: the operating system's presence prompt in the solo shape, or a passkey on the home server. It is stored in the engine's ledger with its scope, its level, its expiry, who granted it, and when. A command may start a grant and hand back the page's link; no command, tool, route, or file completes one.
   - **On a headless run** (CI, a container, a cloud agent), a grant may also come from an installation file that no account but an administrator can change, held by the same check as decision 0241's protected settings. **The limit, stated plainly:** where the agent itself runs as the administrator, as root in a container usually does, it can write that file and so grant itself any level. `doctor` and the publish page say when this is the case.
4. **An agent can ask, and never grant.** `autonomy.request`, whose MCP tool is generated from that name, takes a level, a scope, a reason, and an optional expiry; it returns the person's link and changes nothing by itself. A setting says whether requests are allowed at all and the highest level that may be requested.
5. **Every elevated grant expires.** The default expiry of `full` is 24 hours. A grant can be revoked at any time by its person, and after expiry or revocation the next write asks again.
6. **What stays on at every level, `full` included.** None of these can be set off by any person, setting, level, or grant, and each has a rule test:
   - a secret is never returned to a caller (rule 4);
   - every write is recorded first and read back, and nothing is sent again before reconciliation (rule 3);
   - the audit log cannot be turned off;
   - nothing gets past a sign-in, a licence check, or a bot defence (rule 5);
   - no level, tool, input, setting, or variable lets an agent change its own level or settings;
   - the kill switch always works.
7. **The catalogue of permission settings** is [section 227](../spec/2-kernel/227-autonomy-levels-and-the-permission-settings.md). Each setting is marked built or not built, as `config show` already does, and an unbuilt one is refused by name.
8. **Rule 2 is narrowed.** It read: "**Safe, then correct, then fast, then easy.** In that order when they conflict." It now reads: "**Safe, then correct, then fast, then easy.** In that order when they conflict. A person may choose how much an agent does without asking, up to everything (a link to this record); that choice is the person's alone, never the agent's, and it never switches off rules 3, 4, and 5, the audit log, or the kill switch." Nothing else in the ten rules changes.

## What was inferred

- `trusted` decides reversibility from the operation's declared effect class: `irreversible` asks; every other write class runs. A write whose hazard is above `none` is treated as irreversible for this purpose, because a hazard is a claim that harm cannot be taken back.
- **Rule 3 still decides an irreversible write.** Rule 3 says an operation declared `irreversible` is approved by a person as that. So at every level, `full` included, an irreversible write, and a write whose hazard is above `none`, waits for a person; `full` runs every other write and publishes without asking. The decision core keeps that answer in one place, so that if the owner rules that a scoped, expiring `full` grant is the approval "as that", it changes there and nowhere else.
- `dry-run` is a level, not a mode of the engine: what it sends is what `ask` would send before approval, and nothing after.
- A grant from the administrator's file is scoped and expires like any other; the file may name no grant longer than its own expiry setting allows.
- The decision does not loosen rule 10: autonomy is never a go-ahead to write against a real business application from this repository's tests.

## Alternatives

| Alternative | Why not |
| --- | --- |
| A level in the person's settings file | The agent can edit it |
| A command that sets the level | The agent can run it |
| No levels: every write asks for ever | The owner directed full capability, set by the person |
| Let the agent raise the level and log it | A steered agent would grant itself everything; a log says so too late |

## Revisit if

A system is found where the presence prompt cannot tell a person from a program, or an agent finds any door that raises its level.
