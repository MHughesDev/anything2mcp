# 0999. Packs, doors, and toolsets are switched by three ordinary settings, beside the kept `providers.disabled`

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it. It carries out point 1 of [decision 0509](0509-packs-and-doors-are-modules-a-person-switches-on-and-the-agent-plugin-is-the-full-package.md) (roadmap packages MD1 and MD2).

**Date:** 2026-11-28

**Changes:** `a2m-actions` (the settings `packs.enabled`, `doors.enabled`, `toolsets.enabled`; the code `pack_disabled`; the check `switched_on` of `doctor.run`; the action `setup.run` and the shortcut `setup`); `a2m-files` (the lint `kernel.pack_disabled`, `CompilerSetBuilder::switched_off`, `switched_off_folder`, `CompilerSet::switched_off_pack`); `a2m-provider` (the registry states each pack switched off to the compiler; a manifest's `provider.description` and `provider.part_of`); every first-party pack's manifest (a description, and `part_of` for `web_probe` and `device_firmware`); `anything2mcp` (`src/switches.rs`, the codes `door_disabled` and `toolset_disabled`); spec section [226](../spec/2-kernel/226-configuration.md); the designs of [`a2m-actions`](../architecture/crates/a2m-actions.md) and [`anything2mcp`](../architecture/crates/anything2mcp.md).

## Context

Decision 0509 names three settings that choose what is on, each on for everything by default. The schema already had `providers.disabled`, a list of first-party packs switched off, read by the registry builder, of installation scope; and `providers.enabled`, not built, for optional providers (plug-ins). Two keys that switch the same packs, one a list of what is on and one of what is off, would each need the other's rule in every message.

## Decision

1. **`packs.enabled` is the switch of a first-party pack, and `providers.disabled` is kept beside it.** `packs.enabled` names packs by the provider name each manifest gives (`web`, `web_probe`, `http`, `mcp`, `command`, `data`, `file`, `stream`, `device`, `device_firmware`, `desktop`). Its default is every pack manifest the loader is given, which is every pack of the build; a pack is switched off when a layer set the key and left the pack out. `providers.disabled`, a list of packs switched off of the installation's scope, is in the contract release 0.1.0 kept (`contracts/0.1.0/settings.json`), so it stays and is still read: a pack either key leaves off is off, and every refusal names both. `providers.enabled` keeps its meaning, the optional providers, and stays not built.
2. **All three are ordinary settings of the project scope.** Switching a pack, a door, or a toolset off only tightens; switching on one the defaults have on is the default. An administrator who wants one held for everyone locks the key in the installation's file, which no layer above can then change. A name in `packs.enabled` that is no first-party pack is `input`/`settings_invalid`; one of a pack the build lacks is `pack_not_built` (decision 0511). `doors.enabled` takes `mcp` and `rest`, and `toolsets.enabled` the built-in toolsets, by the schema's closed lists.
3. **A pack switched off registers nothing**, as `providers.disabled` did, and the registry now states its surface kinds and the folders of its file kinds to the compiler, which refuses a target of them as the lint `kernel.pack_disabled`, naming the pack and the setting. The kernel names no pack: the names come from the manifests.
4. **A published tool of a pack switched off** is refused where the published targets are read, in `Kernel::current_compiled_targets`: a compiled target with a surface whose kind only a pack switched off serves, or a pack section of such a pack, is left out with `policy`/`pack_disabled`. So `tool.search` does not list its tools and warns with the pack's name, and `tool.call`, `tool.describe`, watches, and canaries are refused by that name. The alternative, refusing when the engine loads the compiled target to run it, would have listed the tool and refused it only once run.
5. **The doors are the MCP endpoints and the REST routes as clients other than the command line reach them.** `mcp` is the stdio proxy and the MCP endpoints; `rest` is the REST routes for any client whose label is not the command line's. The command line's own channel is never off. The layer in front of the front doors refuses a request through a door or to a toolset that is off, `policy`/`door_disabled` or `policy`/`toolset_disabled`; `anything2mcp stdio` reads the settings as it starts and does not start for either.
6. **`setup` groups providers into packs, from the manifests.** It is the action `setup.run`, a local person's act listed in no toolset, behind the shortcut `setup`. A manifest's `[provider]` section gains two optional fields, a change to the public manifest contract: `description`, one line of at most 160 characters, and `part_of`, the provider whose pack this one is part of. Every first-party manifest gives a description, and `web_probe` and `device_firmware` give `part_of`. `setup` offers one choice for each pack provider with no `part_of`, with its description, and writes it and its parts (`web` brings `web_probe`, `device` brings `device_firmware`) into `packs.enabled` in the user's settings file, editing that key alone with `toml_edit` and proving the rest unchanged in meaning, only after `yes`; without `yes`, or from an agent, nothing is written. The question is part of the answer, not read from the terminal: `setup` with no `--packs` lists the packs and asks, and the person answers with `--packs` and then `--yes`, so an agent and a person read the same answer.

## What was inferred

- That "the doors" at run time are the two the local engine has, as decision 0509's "What was inferred" says, and that `rest` means the routes as an SDK or another program reaches them, since the command line's REST calls are the local channel that is never off.
- That a pack is named by its provider name in the setting, so that the kernel needs no table of which providers make a pack; only `setup`, in the product crate, groups them.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Remove `providers.disabled` | Release 0.1.0 kept it; the contract check refuses a setting a kept release has |
| Make `packs.enabled` protected, `fewer` safer | Switching a pack on is never more than the default; the installation's lock already holds a value for everyone |
| Name packs, not providers, in the setting | The kernel would need a grouping to read it, and a person could not switch a part off alone |
| A table of packs in the product crate for `setup` | The kernel's action would need it handed over; the manifest already describes each provider |
| Ask the question at the terminal, reading a line | An agent calling `setup` would see another answer than a person; `client.connect` answers the same way |
| Refuse a disabled pack's tool only when it runs | The tool would be listed and then fail; decision 0509 says it is not listed |
