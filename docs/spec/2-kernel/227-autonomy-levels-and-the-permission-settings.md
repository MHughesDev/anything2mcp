# 227. Autonomy levels and the permission settings

How much an agent may do without asking is set by a person, up to everything, and never by the agent ([decision 0505](../../decisions/0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md)). This section designs the levels, how a level is granted, what stays on at every level, and the whole catalogue of permission settings. It extends [section 212](212-policy-and-approvals.md), whose policy engine decides with the level as one more fact, and [section 226](226-configuration.md), whose layers hold the settings that are not grants. Built today: see the column **Built** in each table below; a setting that is not built is refused by name, as `config show` says of every key.

## The principle

A person sets the level. The agent can never raise its own. Text from a wrapped system reaches the agent, and [section 502](../5-security/502-defending-against-a-manipulated-agent.md) assumes the agent may be steered, so a level the agent could set would hand a poisoned page full control. A coding agent has a shell and edits files: a grant is therefore never something the agent can do by running `anything2mcp`, or by editing a file its account can write.

## The levels

| Level | What it allows |
| --- | --- |
| `read-only` | No write at all, even with approval |
| `ask` | Every write and every publish waits for a person. The default |
| `trusted` | A reversible write runs without approval; an irreversible write, a write whose hazard is above `none`, and a publish ask |
| `full` | Writes and publishes run without approval |
| `dry-run` | Everything is planned and previewed; nothing that writes is sent |

The level is one more fact the policy engine reads ([section 212](212-policy-and-approvals.md)). It only decides whether a person's approval is still needed: grants, toolsets, effect ceilings, limits, and the kill switch all apply at every level, and a level never lets anything through that policy forbids.

## Scope

A grant names its scope: the default, a project, a target, an environment (`test`, `staging`, `production`), a toolset, an operation, or a caller connection, with an optional record filter. The narrowest scope that matches a call wins; between two grants of the same narrowness, the lower level wins. "Full everywhere except production" is two grants: `full` at the default scope, and `ask` for the environment `production`.

## How a grant is made

- **On an interactive machine,** a grant is a person's act, proved as an approval is proved ([section 503](../5-security/503-approval-and-sign-in-surfaces.md)): the operating system's presence prompt in the solo shape, or a passkey on the home server ([decision 0497](../../decisions/0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md)). It is stored in the engine's ledger with its level, its scope, its expiry, who granted it, and when. `anything2mcp autonomy grant` may start a grant and prints the page's link; no command, tool, route, or file completes one.
- **On a headless run** (CI, a container, a cloud agent), a grant may also come from the installation's `autonomy.toml`, a file that no account but an administrator can change, held by the check of decision 0241's protected settings. Each of its grants carries a scope and an expiry like any other. **The limit:** where the agent runs as the administrator, as root in a container usually does, it can write that file and grant itself any level. `doctor` and the publish page say when the engine runs as the administrator and a grant came from the file.
- **An agent can ask.** `autonomy.request` takes a level, a scope, a reason, and an optional expiry, and returns the person's link; it changes nothing by itself. The settings `autonomy.requests` (allowed or not) and `autonomy.request_ceiling` (the highest level that may be asked for) bound it.
- **Every elevated grant expires** (24 hours by default for `full`), and its person can revoke it at any time. After expiry or revocation, the next write asks again.
- **Seeing why.** `autonomy.status` (`anything2mcp autonomy status [tool]`) shows the effective level for a tool, or for every scope, and the grant that set it.

## As built

Built by [decision 0510](../../decisions/0510-the-autonomy-decision-core-orders-scopes-with-the-environment-above-the-target-and-keeps-the-guardrails-under-full.md) and [decision 0512](../../decisions/0512-autonomy-grants-are-stored-by-the-actions-completed-only-on-the-page-and-counted-per-start.md):

- **Order of narrowness:** operation, environment, target, toolset, caller connection, project, default; then the lower level; then the earlier grant. A caller-connection grant matches nothing yet, because no connection name is verified; a grant with a record filter is refused by name (`autonomy_record_filter_not_built`).
- **Rule 3 at every level:** an `irreversible` write, or one whose hazard is above `none`, waits for a person even at `full`, as rule 3 says; the decision core keeps that answer in one place.
- **No command completes a grant,** not even a person's at a terminal: `anything2mcp autonomy grant` answers the page's link, and the page proves presence. `autonomy.revoke` is a person's act. `autonomy.request` answers the same link and grants nothing; `autonomy.status [tool]` gives the level, the grant, its source and expiry, the resolution, and what a write would come to now.
- **The installation's `autonomy.toml`** is read only when decision 0241's check passes, else refused by name (`autonomy_file_refused`) while the engine starts. It holds `[[grant]]` entries, each a `level` with at most one scope key and `lasts_minutes`, or a `preset`; file grants count from the engine's start and last at most the level's default lifetime. `doctor`, `autonomy.status`, and the publish page, first among its lines, say when the engine runs as the administrator and a grant came from the file.
- **Limits:** `writes_per_run` counts from the engine's start. Each write autonomy clears is counted, and written to the audit log with the grant.
- **Publishing:** at `full`, `publish.request` runs the gates and publishes without the press; below `full` it asks on the page; at `read-only` and `dry-run` it is refused by name. A `dry-run` write ends `previewed`, with its diff.

## What stays on at every level

None of these can be set off by any person, setting, level, or grant. Each has a rule test.

| Guarantee | Rule |
| --- | --- |
| A secret is never returned to a caller | 4 |
| Every write is recorded first and read back; nothing is sent again before reconciliation | 3 |
| The audit log cannot be turned off | Decision 0505 |
| Nothing gets past a sign-in, a licence check, or a bot defence | 5 |
| No level, tool, input, setting, or variable lets an agent change its own level or settings | Decision 0505 |
| The kill switch always works | Decision 0505 |

## The catalogue

Each row is a setting or a family of settings. **Built** is `built` or `not built`; a key that is not built is refused by name with what happens instead.

### 1. Level and scope

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| The level at each scope | As above | `ask` | built |
| Record filter | A grant applies only to records that match an expression | None | not built |

### 2. By effect

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `autonomy.effects.<class>` | `allow`, `ask`, or `never` for each effect class (`read`, `create`, `update`, `delete`, `irreversible`) | From the level | not built |
| `autonomy.outside.<effect>` | The same for each outside effect: send a message, move money, publish publicly, act on a device | `ask` | not built |
| `autonomy.hazards.<level>` | The same for each hazard level | `ask` above `none` | not built |

### 3. Limits

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `autonomy.limits.writes_per_run`, `writes_per_hour`, `writes_per_day` | Counted for writes that run without approval | 100, 500, 2,000 | built |
| `autonomy.limits.records_per_pipeline` | Records one pipeline run may write without approval | 100 | built |
| `autonomy.limits.field_change` | The largest change of a numeric field, as a percentage or an amount | None | not built |
| `autonomy.limits.money_per_day` | A cap on declared money movement | 0 | not built |
| `autonomy.limits.runs_at_once`, `rate_per_surface` | Concurrency and rate | As section 211 | not built |
| `autonomy.limits.at_limit` | `stop`, `ask`, or `drop_to_ask` | `drop_to_ask` | built |

### 4. Approval style

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `approval.style` | `per_call`; `batch` (once for a whole batch's diff); `first_n` then automatic; `standing` for one operation (decision 0215's case) | `per_call` | not built |
| `approval.where` | The local page, a passkey, or the command line starting the page | The local page | not built |
| `approval.on_timeout` | `deny`, `wait`, or `expire` | `expire` | not built |
| Two-person approval | A server's; held ([decision 0495](../../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)) | | not built |

### 5. Building and publishing

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `publish.by` | `person`; `agent_at_trusted`; or `gates`, once the required gates pass | `person` | not built |
| `publish.required_gates` | Which gates must pass | The built gates | not built |
| `authoring.agent_may` | Draft writes; accept a drift's repair; create watches or canaries without confirmation; roll back a version | Draft writes only | not built |

### 6. Sign-in

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `signin.agent_may_request` | Whether the agent may start a sign-in request | Yes | not built |
| `signin.auto_per_hour` | Sign-ins without the person (decision 0269) | 4 | not built |
| `signin.drafts_use_stored` | Whether drafts may use stored credentials | No | not built |
| `signin.session_lifetime` | The longest a session is kept | The system's | not built |

### 7. Network reach

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `network.allow`, `network.block` | Hosts and origins | The target's declarations | not built |
| `network.look_around` | Looking around the local network | Off | not built |
| `network.agent_may_add` | Whether the agent may add a destination | No | not built |
| `network.plain_on_local` | Unencrypted links on local networks | Ask | not built |
| `network.proxy` | The proxy | The system's | not built |

### 8. Programs and files

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `programs.allow` | Which programs and interpreters may start | The target's declarations | not built |
| `files.folders` | Allowed folders, each `read`, `write`, or `delete` | The target's declarations | not built |
| `programs.admin` | Administrator rights | Never | not built |

### 9. What the agent sees

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `results.hide_personal` | Hide personal data in results | Off | not built |
| `results.fields` | Which output fields reach the agent | All declared | not built |
| `tools.result_cap_bytes` | The largest result | 262,144 | built (section 221) |

### 10. Time

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| Expiry of a grant | Every elevated grant expires | 24 hours for `full`; 7 days for `trusted` | built |
| `autonomy.hours`, `autonomy.quiet` | Working-hours windows and quiet hours | None | not built |
| `autonomy.idle_drop` | Drop back to `ask` after a period idle | None | not built |

### 11. Elevation requests

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `autonomy.requests` | Whether `autonomy.request` is allowed | Yes | built |
| `autonomy.request_ceiling` | The highest level that may be asked for | `full` | built |

### 12. Safety nets

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| Kill switch | Global and per target, through `killswitch.set` ([section 212](212-policy-and-approvals.md)) | Off | built |
| Shadow mode | Run without sending | Off | not built (`dry-run` is the level) |
| `safety.snapshot_before_write` | A snapshot where a pack can take one | Off | not built |
| `safety.alerts` | On unusual activity, such as a spike of writes or deletes | On | not built |
| `safety.undo` | Undo where a system offers a compensating action | Off | not built |

### 13. Notifications and audit

| Setting | What it does | Default | Built |
| --- | --- | --- | --- |
| `notify.writes` | In `trusted` and `full`: every write, a digest, or nothing | Every write | not built |
| `notify.channels` | The local page; phone and email are held until the home server | The local page | not built |
| `audit.keep`, `audit.export` | How long the audit log is kept, and exporting it | For ever | not built |

### 14. Presets

An autonomy preset is a named bundle of the settings above, shown in full before it is granted. One that loosens anything is a grant and is made as a grant is made.

| Preset | What it sets | Built |
| --- | --- | --- |
| `locked-down` | `read-only` everywhere | built |
| `supervised` | `ask` everywhere: the default | built |
| `trusted-helper` | `trusted` by default, `ask` for `production` | built |
| `full-autonomy` | `full` by default, `ask` for `production`, 24 hours | built |
| `ci-headless` | `trusted` in `test`, `ask` elsewhere, from the administrator's file | built |
| `read-only-reporting` | `read-only`, with every read allowed | built |

## Open points

- Whether `trusted` should treat an `update` whose read-back cannot restore the old value as irreversible.
- Whether the alerts of group 12 can be told from a person's own busy day without a model.
