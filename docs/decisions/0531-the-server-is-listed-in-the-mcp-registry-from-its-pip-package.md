# 0531. The server is listed in the MCP Registry from its pip package

**Status:** Accepted. A design decision any agent may supersede with evidence. Submitting the listing is the owner's act, under the owner's GitHub account. The owner had not read this record when it was merged.

**Date:** 2026-12-06

**Changes:** `server.json` (new, at the repository's root), `bindings/python/README.md` (the `mcp-name` line), `bindings/npm/anything2mcp/package.json` (`mcpName`), `tools/versions.py` and its test, [publishing setup](../plan/publishing-setup.md), and [RELEASING.md](../../RELEASING.md).

## Context

Package AD5 of [adoption](../plan/adoption.md) is a listing in the public MCP Registry, where people and clients look for servers. It needed a short brief on the registry's current requirements; [note 40](../research/40-the-mcp-registry-listing.md) is that brief. The registry takes a package as a server's only when the package names the listing, and 0.1.0 on PyPI does not, so the earliest version that can be listed is the next one published.

**Alternatives weighed.**

- *A name under a domain the project owns,* proved by DNS or HTTP. The project owns no domain; a GitHub namespace needs nothing new.
- *List the npm package as well.* The npm packages are not published, and the registry checks each package it is given; the entry would fail. It is added when they are.
- *Publish the listing from the release workflow* with GitHub's OIDC. It is the better end state, since the listing then follows every release, but it adds a job that writes outside the repository, which [decision 0484](0484-a-release-is-gated-by-its-environments-and-a-person-approves-every-publish.md) puts behind an environment and a person. The first listing is done by hand; the job can come later.

## Decision

1. **The listing's name is `io.github.MHughesDev/anything2mcp`,** the repository's own account and name.
2. **The entry is `server.json` at the repository's root.** It lists the PyPI package `anything2mcp`, started with `uvx` over stdio, with the arguments `stdio --toolset agent`, as the agent packages start it. Its description is under the registry's 100 characters.
3. **Both packages name the listing.** The pip package's page carries `mcp-name: io.github.MHughesDev/anything2mcp` in an HTML comment, and the npm launcher carries it as `mcpName`, ready for its first publish.
4. **One check holds them together.** `tools/versions.py --check`, which CI already runs, fails when the entry's version or its package's version is not the product's, when the pip page lacks the marker in a form the registry reads, or when the npm launcher names another listing.
5. **The owner publishes the listing** with `mcp-publisher`, after the next version is on PyPI, as [publishing setup](../plan/publishing-setup.md) says.

## Consequences

- Each release sets the version in `server.json` with the others; the check names it if it is missed.
- The listing exists only once the owner publishes it. Until then the entry is a file in the repository.
- Whether the registry compares the account's letters in case, and whether it accepts the `packageArguments` and `runtimeHint` fields as written, is learned at the first publish; note 40 says what was not read.
