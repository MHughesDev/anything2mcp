# 0500. The build toolset lists the task tools first, and a secret is typed on the page

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it.

**Date:** 2026-11-28

**Builds** packages B2 and D2.4 of decision 0496 (points 2 and 4). It **keeps** decision 0094's cap and `action.run`, decision 0306's rule that only a built action is listed up front, decision 0163's person's acts on the engine's page, and decision 0205's typed credential unchanged.

**Changes** the registry (`target.wrap`, `secret.request`, `drift.report`, new and listed `build`; `target.status` takes no target; `session.login` listed `use and build`); `BuiltInToolset::first` and `ActionRegistry::toolset`; `secret.set`, which refuses a value at the MCP door (`policy`/`secret_value_not_taken`); the project folder check (`check_unmade`); the person surface's page for a secret; the [action catalog](../reference/action-catalog.md) and the [technical reference](../reference/technical-reference.md)'s table of failure codes; the saved API description and both generated clients.

## Decision

1. **The order is data on the toolset, not a mark on each action.** `BuiltInToolset::first` names, for `build`, the nine task-shaped tools of decision 0496 (`target.wrap`, `scout.report`, `draft.lint`, `draft.try`, `draft.ready`, `target.status`, `session.login`, `secret.request`, `drift.report`), then `action.search`, `action.describe`, `action.run`. The list is those, in that order, each where it is marked for the toolset and built, then every other marked action in catalog order, `use and build` ones always kept, until the cap. For `use` the list names nothing, and the `use` toolset is listed as before. The cap stays 15: the twelve leave three places, taken by `target.probe`, `auth.detect`, and `capture.start`; `capture.stop` and the rest are reached through `action.run`.
   - *Rejected:* a new `Listed` variant with a rank on each action. It would put the order in a hundred and twenty catalog entries and the document's column, where one list says it once.
   - *Rejected:* raising the cap. Nothing the task tools' answers name as `next` is out of reach: every `next` carries its tool's name, and an unlisted one is called through `action.run`, as the server's instructions say.

2. **`target.wrap` is the `add` shortcut's steps, read from the shortcut.** It runs the steps of `SHORTCUTS["add"]` (`target.add`, `scout.run`, `scout.report`) with the shortcut's own flags, each dispatched for the same caller, so the composition is written once. It adds two things the shortcut leaves to its person:
   - **A folder that is no project yet is made one**, as `init` makes it, and only when it passes every rule of a project folder but the project file (`project::check_unmade`: on one machine, a full path, not the engine's own folders, not the home folder or a hidden folder in it, not another program's data folder, changeable by nobody but the person, inside `files.allowed_roots`), and nothing is at the project file's name. A folder refused for any other reason stays refused, with that reason. The dispatcher hands the stated folder, unchecked, beside its refusal (`Call::stated_project`, crate-private), and only `target.wrap` reads it. *Rejected:* making the stdio proxy run `init`; it is a thin client and holds no engine logic.
   - **A name left out is derived from the address by a fixed rule** (`derived_name`): the host of a URL, its first label that is not `www`; `host_` and the numbers of an address of numbers; or a path's last part without its extension; lowercased, every run of other characters one `_`, `t_` before a leading digit, at most 24 characters. It reads the address's text and nothing else.
   A target already in the project is not added again, and the scout goes on as `scout.run` goes on, so a call again resumes. It takes no `wait_seconds`: the MCP door sets a wait of zero on a call whose input has one and follows the run it names, and a scout names no run, so the field would have cut every scout short at that door; the scout waits as `scout.run` waits by default. Its answer's `next` is the report's where that is `draft.ready` or `session.login`, else `scout.report`.

3. **`secret.request` is a person's act of `secret.set`, on the page the sign-in already uses.** It takes a target and a name and no value, and asks the caller's person for `secret.set` of that name as a person's act (decision 0163): the page shows the name, where it is sealed, and one field, as a sign-in's page asks for a credential (decision 0205), under the legend "Secret". The press carries what the person typed beside the call, never in it; the desk registers it with the redactor first, and `secret.set` seals it for that person under the name. The agent is told `needs_person` and the link. *Rejected:* answering only with the command `anything2mcp secret set <name> --stdin`; the page was a small addition to what the sign-in page does already, and keeps the person in the browser the agent sent them to.

4. **`secret.set` takes no value at the MCP door.** A call through the MCP door that carries `value`, by the tool's own name or through `action.run`, has the value registered with the redactor, overwritten, and refused with `policy`/`secret_value_not_taken`, whose fix is `secret.request` or the command line; nothing is stored. The command line, the REST route, and the SDK method keep it: they are the person's own programs on the local channel, not an agent toolset, and the REST tests and the clients use them. *Rejected:* refusing it on every door but the command line; the SDK's `secret_set` is how a person's own script stores a secret, and an agent reaches an engine through the MCP door.
   No other action takes a secret's value: the catalog's fields named for a value or a key are a setting's (`config.set`), an idempotency key, and a tool's own input, whose properties named as a secret's the scout leaves out of every draft. `target.add`'s `fields` are held to the fields the surface kind's pack declares; this record did not check every pack's declared fields for one that names a secret.

## Proof

| Claim | Test |
| --- | --- |
| The build toolset's first twelve are the task tools and the three `action.*`, in order; no toolset lists `secret.set`; what the cap leaves out is built and reached by name | `no_action_without_a_handler_is_listed_up_front_and_the_trial_is` in `crates/a2m-actions/tests/catalog.rs` |
| `target.wrap` makes an empty folder a project, adds the target under the derived name, scouts, and adds and makes nothing when called again; a folder inside the engine's own is refused and nothing is written there | `target_wrap_makes_the_folder_a_project_adds_and_scouts_and_goes_on_when_called_again` in `crates/a2m-actions/tests/build.rs` |
| The name rule | `a_name_is_derived_from_the_text_of_the_address_by_its_rule` |
| `target.status` with no target names the agent's step, and a publish that waits on the person | `target_status_with_no_target_names_what_waits_on_the_person_and_on_the_agent` |
| A secret asked for is typed on the page and sealed: the vault holds it when the sign-in that names it asks | `a_secret_an_agent_asks_for_is_typed_by_its_person_on_the_page_and_sealed` |
| `drift.report` names the mark, what it stops, and its next step, and agrees with the tool list | `a_canary_that_passes_again_lifts_the_mark_and_a_version_that_kept_the_screen_stays_stopped` in `crates/a2m-actions/src/tests/drift.rs` |
| No secret's value from the MCP door, by name or through `action.run`, and nothing stored; every person's act an agent asks for waits or is refused, and the store holds no version | `an_agent_hands_over_no_secret_and_carries_out_no_persons_act` |
| The README's quickstart, through the real stdio door, with the task tools alone | `crates/anything2mcp/tests/quickstart.rs` |

## What would reopen it

A task tool whose answer names as `next` an action an agent cannot find from the list and the instructions; a pack whose surface takes a secret as a field of `target.add`; a client that orders tools by name rather than by the list.
