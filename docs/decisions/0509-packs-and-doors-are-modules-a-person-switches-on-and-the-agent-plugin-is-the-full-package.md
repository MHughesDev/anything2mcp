# 0509. Packs and doors are modules a person switches on, and the agent plugin is the full package

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner directed that the system be modular, so that a person can bring in what they want, with the agent plugin as the full, entirely packaged system. The wording is the lead's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It sharpens [decision 0498](0498-one-binary-and-pip-and-npm-are-launchers-of-it.md): the one binary stays the full build, and the person chooses what is on.

**Date:** 2026-11-28

**Changes:** spec sections [202](../spec/2-kernel/202-kernel-and-packs.md), [226](../spec/2-kernel/226-configuration.md), and [605](../spec/6-running-it/605-packaging-and-release.md); SCOPE.md; the README's "Installing" and a section "Choosing what's on"; the roadmap; `crates/anything2mcp/Cargo.toml`; CI.

## Context

The kernel and the packs are separate crates already, but the product crate links every pack unconditionally: its only feature is `tls`. So the product is all or nothing.

## Decision

1. **At run time, which everyone gets.** Three settings, `packs.enabled`, `doors.enabled`, and `toolsets.enabled`, each on for everything by default. A pack that is off registers no file kinds, drafts nothing, lists no tools, and refuses a call by name, `pack_disabled`, with the setting that changes it. `config show` and `doctor` list what is on. `anything2mcp setup` asks which kinds of system the person wants and writes the setting after showing it.
2. **At build time, for slim builds.** Each pack crate and each network door is an optional dependency of `crates/anything2mcp` behind a feature: `pack-web`, `pack-http`, `pack-mcp`, `pack-command`, `pack-data`, `pack-file`, `pack-stream`, `pack-device`, `pack-desktop`, `door-http`, and `door-rest`, with `full` the default beside `tls`. The kernel crates stay unconditional. A setting that names a pack the build lacks is refused as `pack_not_built`. A CI matrix builds and tests the kernel alone and each pack alone, so none depends on another in secret; the layering stays as the technical reference sets it.
3. **Distribution.**
   - The wheel, the npm packages, and the standalone archive stay the full build, and the agent plugins use them: the plugin is the full package, every pack on.
   - An `anything2mcp-lite` build, with no web or desktop pack, is a roadmap row held until someone asks.
   - Client-only packages, `anything2mcp-client` for Python and Node, with no binary, for calling an engine on a home server once the HTTP door exists, come from the same trimmed generator ([decision 0508](0508-every-door-gets-every-change-and-the-agent-plugin-serves-one-combined-toolset.md), point 6). They are a roadmap row, held on the HTTP door.
4. **Never optional:** the vault, the ledger, policy, the autonomy levels, the audit, and the redactor. A test holds that no combination of features builds without them.
5. **Later:** packs from outside, as separate programs through the provider contract ([section 203](../spec/2-kernel/203-the-provider-contract.md)), are a held roadmap row.

## What was inferred

- "Doors" at run time are the network doors and the command line's MCP bridge; the local channel the command line itself uses is never off, since without it nothing could turn anything back on.
- The `full` feature is the default so that `cargo build` gives what the plugin ships.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Separate binaries per pack | Many downloads to keep; a person who wraps a database and later a website would reinstall |
| Run-time selection only | A build from source could not shed the browser engine |
| Build-time selection only | A person with the released binary could not switch a pack off |
