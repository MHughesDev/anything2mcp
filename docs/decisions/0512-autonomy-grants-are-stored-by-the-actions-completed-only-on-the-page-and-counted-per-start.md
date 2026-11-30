# 0512. Autonomy grants are stored by the actions, completed only on the page, and counted from the engine's start

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it.

**Date:** 2026-11-28

**Builds** roadmap packages AU5 to AU11 and CA2 over [decision 0505](0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md), [decision 0507](0507-in-a-cloud-agents-container-the-engine-builds-and-tries-and-writes-only-at-a-granted-level.md), and the decision core of [decision 0510](0510-the-autonomy-decision-core-orders-scopes-with-the-environment-above-the-target-and-keeps-the-guardrails-under-full.md).

**Changes** `a2m-actions` (the module `autonomy`, the actions `autonomy.grant`, `autonomy.revoke`, `autonomy.request`, `autonomy.status`, the write gate, `publish.request`, `doctor.run`, the settings `autonomy.requests`, `autonomy.request_ceiling`, and `autonomy.limits.*`, four failure codes); `a2m-ledger` (migration `0031`, the tables `actions_autonomy_grants` and `actions_autonomy_writes`); the [action catalog](../reference/action-catalog.md), the [ledger schema](../reference/ledger-schema.md), and the design of [`a2m-actions`](../architecture/crates/a2m-actions.md).

## Context

Section 227 and decision 0505 say what a grant is and who may make one. Building it left several choices the documents do not settle.

## Decision

1. **A grant is completed only on the engine's page, whoever asks.** The dispatcher hands every call of `autonomy.grant` to the page, the person's own call at a terminal too; the handler stores a grant only when the call carries a proof of presence given for that act on the page. `autonomy.revoke` is an ordinary person's act: the person at a terminal revokes with the presence prompt, an agent's call is handed to the page.
2. **Grants live in a table of `a2m-actions`** (`actions_autonomy_grants`, migration `0031`), never deleted: a revoked grant keeps who revoked it and when. Each grant, each revocation, and each write a level let run without a person is written into the audit log in the transaction that makes it (`autonomy.grant`, `autonomy.revoke`, `autonomy.write`).
3. **The installation's `autonomy.toml` is read at each start**, beside `settings.toml`, with the check of decision 0241, and never stored. Its grants count from the engine's start and last `lasts_minutes`, at most the level's default lifetime (24 hours for `full`, 7 days for `trusted`). A file another account can change, or one that is not well formed, grants nothing and is named (`autonomy_file_refused`) by `autonomy.status` and `doctor.run`; the engine still starts. Its grants cannot be revoked by an action (`autonomy_grant_of_file`).
4. **No level is a setting.** A key of the group `autonomy` that is not a declared setting, from any file or variable, is refused by name, `settings_invalid`, and grants nothing. The declared keys only bound requests and limits, and each is protected.
5. **"A run" in `autonomy.limits.writes_per_run` is one run of the engine**, counted from its start; a write is one tool run whose writes began without a person. The counts are kept in `actions_autonomy_writes`, so the hour and the day survive a restart.
6. **A level lets a write begin whatever `policy.pre_approval` says**: that setting governs pre-approval rules, and a grant is a person's own act. The guardrails still decide first (decision 0510, point 2).
7. **At `full`, `publish.request` publishes without the press**, through `version.publish`'s own handler and gates, decided for the caller; an address no person registered is still refused outside the page. A direct `version.publish` from an agent still goes to the page.
8. **`dry-run` ends a write's run as `failed` with `autonomy_dry_run` in the ledger**, and the run's answer shows it as `previewed`, `ok`, with its diff: no change to the engine's run states was needed.
9. **A grant at the scope `caller_connection` never covers a call yet**: the kernel has no verified connection name to match it against, and a client's label is the caller's own claim.
10. **The scope of a project** is the project folder's last part, in lowercase, with every other character put as `_`.
11. **`autonomy.request` is not listed in the `build` toolset**: it is reached through `action.run`, and the instructions name it, so the task tools keep their places under the cap.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Let the person at a terminal complete a grant with the presence prompt | Section 227 says no command completes a grant; an agent with a shell runs commands as the person |
| Store the file's grants in the table | The file is the administrator's; a copy in the store would outlive the file's change |
| Count "a run" as one tool run | Each tool run begins its writes once, so the limit would never bind |
| A new run state `previewed` | Touches the engine and the ledger's run states for what the answer can say |

## Revisit if

Caller connections gain a verified name, or the owner answers decision 0510's question about irreversible writes under `full`.
