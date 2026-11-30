# 0999. Packs, doors, and toolsets are switched by three ordinary settings, and `packs.enabled` replaces `providers.disabled`

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it. It carries out point 1 of [decision 0509](0509-packs-and-doors-are-modules-a-person-switches-on-and-the-agent-plugin-is-the-full-package.md) (roadmap packages MD1 and MD2).

**Date:** 2026-11-28

**Changes:** `a2m-actions` (the settings `packs.enabled`, `doors.enabled`, `toolsets.enabled`; `providers.disabled` removed; the code `pack_disabled`; the check `switched_on` of `doctor.run`; the action `setup.run` and the shortcut `setup`); `a2m-files` (the lint `kernel.pack_disabled`, `CompilerSetBuilder::switched_off`, `switched_off_folder`, `CompilerSet::switched_off_pack`); `a2m-provider` (the registry states each pack switched off to the compiler); `anything2mcp` (`src/switches.rs`, the codes `door_disabled` and `toolset_disabled`); spec section [226](../spec/2-kernel/226-configuration.md); the designs of [`a2m-actions`](../architecture/crates/a2m-actions.md) and [`anything2mcp`](../architecture/crates/anything2mcp.md).

## Context

Decision 0509 names three settings that choose what is on, each on for everything by default. The schema already had `providers.disabled`, a list of first-party packs switched off, read by the registry builder, of installation scope; and `providers.enabled`, not built, for optional providers (plug-ins). Two keys that switch the same packs, one a list of what is on and one of what is off, would each need the other's rule in every message.

## Decision

1. **`packs.enabled` replaces `providers.disabled`.** It is the one switch of a first-party pack, by the provider name its manifest gives (`web`, `web_probe`, `http`, `mcp`, `command`, `data`, `file`, `stream`, `device`, `device_firmware`, `desktop`). Its default is every pack manifest the loader is given, which is every pack of the build; a pack is switched off only when a layer set the key and left the pack out. `providers.disabled` is removed from the schema; a file that still names it is refused as an unknown key. `providers.enabled` keeps its meaning, the optional providers, and stays not built.
2. **All three are ordinary settings of the project scope.** Switching a pack, a door, or a toolset off only tightens; switching on one the defaults have on is the default. An administrator who wants one held for everyone locks the key in the installation's file, which no layer above can then change. A name in `packs.enabled` that is no first-party pack is `input`/`settings_invalid`; one of a pack the build lacks is `pack_not_built` (decision 0511). `doors.enabled` takes `mcp` and `rest`, and `toolsets.enabled` the built-in toolsets, by the schema's closed lists.
3. **A pack switched off registers nothing**, as `providers.disabled` did, and the registry now states its surface kinds and the folders of its file kinds to the compiler, which refuses a target of them as the lint `kernel.pack_disabled`, naming the pack and the setting. The kernel names no pack: the names come from the manifests.
4. **A published tool of a pack switched off** is refused where the published targets are read, in `Kernel::current_compiled_targets`: a compiled target with a surface whose kind only a pack switched off serves, or a pack section of such a pack, is left out with `policy`/`pack_disabled`. So `tool.search` does not list its tools and warns with the pack's name, and `tool.call`, `tool.describe`, watches, and canaries are refused by that name. The alternative, refusing when the engine loads the compiled target to run it, would have listed the tool and refused it only once run.
5. **The doors are the MCP endpoints and the REST routes as clients other than the command line reach them.** `mcp` is the stdio proxy and the MCP endpoints; `rest` is the REST routes for any client whose label is not the command line's. The command line's own channel is never off. The layer in front of the front doors refuses a request through a door or to a toolset that is off, `policy`/`door_disabled` or `policy`/`toolset_disabled`; `anything2mcp stdio` reads the settings as it starts and does not start for either.
6. **`setup` groups providers into packs.** It is the action `setup.run`, a person's local act listed in no toolset, behind the shortcut `setup`. It lists one choice per pack of the build, each with its manifest's description, and writes every provider of the packs chosen (`web` brings `web_probe`, `device` brings `device_firmware`) into `packs.enabled` in the user's settings file, keeping every other key, only after `yes`.

## What was inferred

- That "the doors" at run time are the two the local engine has, as decision 0509's "What was inferred" says, and that `rest` means the routes as an SDK or another program reaches them, since the command line's REST calls are the local channel that is never off.
- That a pack is named by its provider name in the setting, so that the kernel needs no table of which providers make a pack; only `setup`, in the product crate, groups them.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep `providers.disabled` beside `packs.enabled` | Two keys for one switch; each refusal would have to name both |
| Make `packs.enabled` protected, `fewer` safer | Switching a pack on is never more than the default; the installation's lock already holds a value for everyone |
| Name packs, not providers, in the setting | The kernel would need the product's grouping to read it |
| Refuse a disabled pack's tool only when it runs | The tool would be listed and then fail; decision 0509 says it is not listed |
