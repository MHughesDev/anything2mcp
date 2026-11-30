# 0511. A missing pack is refused as `pack_not_built`, and the doors become features with a network door

**Status:** Accepted. Design decision, taken on 2026-11-30 by an agent while building packages MD3 to MD5; the owner has not read it. It carries out point 2 of [decision 0509](0509-packs-and-doors-are-modules-a-person-switches-on-and-the-agent-plugin-is-the-full-package.md) and defers its door features.

**Date:** 2026-11-30

## Decision

1. **Each pack is a feature** of `crates/anything2mcp`: `pack-web` (the browser, probe, and ui crates), `pack-http`, `pack-mcp`, `pack-command`, `pack-data`, `pack-file`, `pack-stream`, `pack-device`, and `pack-desktop`; `full` is every one, and `default = ["tls", "full"]`. `tls` switches HTTPS on without pulling a pack in.
2. **A target that needs a pack the build lacks** is refused by the compiler as the lint `kernel.pack_not_built`, for a surface of the pack's kind and for a file in one of its folders, naming the pack. The product states the packs it lacks through the compiler's and the registry's builders; the kernel names no pack. Before, these were `unknown_surface_kind` and `unknown_file`, which said nothing of the cause.
3. **A setting that names a pack the build lacks** is refused at load as `input`/`pack_not_built`, but only in a layer a person wrote, never in the defaults.
4. **The doors are not features yet.** The REST router and the MCP endpoints are what the local channel serves to the program's own command line and stdio proxy; there is no network door apart from it. `door-http` and `door-rest` become features when a network door exists (package 6.2); an empty feature would claim what it does not do.
5. **Held by tests and CI:** `tests/never_optional.rs`, gated on no feature, proves the vault, the redactor, policy, the audit, and the ledger store in every build; CI's job `packs` builds, lints, and tests the product with no pack and with each pack alone.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep `unknown_surface_kind` for a missing pack | The person would not learn that the full build has it |
| Add `door-*` features that gate nothing | A feature that removes nothing is a false statement |
