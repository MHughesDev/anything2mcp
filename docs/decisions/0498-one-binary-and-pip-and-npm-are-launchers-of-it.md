# 0498. One binary, and pip and npm are launchers of it

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this session's direction, and this record states the install and release shape the owner's direction set, in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It restates [decision 0135](0135-the-wheel-carries-the-binary-and-a-thin-client-and-npm-uses-platform-packages.md) and [decision 0025](0025-pip-and-npm-packages-ship-the-binary-with-a-thin-sdk-no-in-process-bindings-yet.md) for the release, and removes the embedded library from the product.

**Date:** 2026-11-28

**Changes:** [spec section 605](../spec/6-running-it/605-packaging-and-release.md), the README's "Installing", [SCOPE.md](../../SCOPE.md).

## Decision

1. **One binary.** Every way of installing delivers the same program, `anything2mcp` (also `a2m`), for each platform.
2. **pip and npm are launchers.** The wheel and the npm packages carry the binary and start it; `uvx anything2mcp` and `npx -y anything2mcp` are how an agent's MCP entry starts it. The thin Python and Node clients ride on those packages, with the surface [decision 0495](0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md) gives them: search, call, get a run, resume, and cancel.
3. **No embedded-library product.** The `anything2mcp` crate keeps its library facade for the workspace's own tests and tools, and is not offered to anyone as a library; crates.io stays off. The embedded shape of section 601 is held.
4. **The README's install paths, in order:** the agent plugin ([decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md), point 6); then `npx` or `uvx`; then a manual download of the binary from a release.

## What was inferred

- The library facade stays in the code because many of the workspace's tests start an engine through it. Removing it would remove those tests' way in, and the owner's direction is about what is offered, not about the code's shape.

## Alternatives

| Alternative | Why not |
| --- | --- |
| A separate small launcher program that downloads the binary | A second program to keep; the wheel and the npm packages already carry the binary |
| Offer the library on crates.io | Held by decision 0495; nothing asks for it |

## Revisit if

A packaging route cannot carry the binary for a platform the release claims.
