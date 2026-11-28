# 0499. Proposed: rule 9 says that it is about wrapped systems, not the agents that call the product

**Status:** Proposed. Written on 2026-11-28 by the lead; the owner has not read it. The ten rules are the owner's alone, and the owner's authority for this session excluded them, so this record changes nothing until the owner accepts it.

**Date:** 2026-11-28

## Context

Rule 9 of [AGENTS.md](../../AGENTS.md) reads: "Name no real application. Examples, tests, fixtures, file names, and commit messages use the imaginary `example` target or the built-in test application. Target files for real applications live outside this repository, and the project publishes no catalog of them."

[Decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md) ships client profiles and plugin packages for named agent clients, because an install has to write into a particular client's configuration file. Every sentence of rule 9 after its first is about targets, the systems tools are built over, and AGENTS.md and CLAUDE.md already name the agent this repository is developed with. The lead read rule 9 that way and went on. The first sentence, read alone, is wider.

## Proposal

Rule 9's first sentence becomes: "Name no real application as a target." The rest is unchanged. The agents that call the product are named only where an install needs them: a client profile, a plugin manifest, and the lines of the README that say how to install into each.

## If the owner declines

The client profiles move out of the repository into a separate one the project does not publish from, the plugin manifests name no client in their text, and `connect` keeps only `generic` shipped.
