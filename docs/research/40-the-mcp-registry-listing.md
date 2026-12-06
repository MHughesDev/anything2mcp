# Research: what a listing in the MCP Registry needs

**Status:** completed on 2026-12-06, and **Partial**. Four pages of the registry's own documentation were read from its repository on GitHub, through a summarizing model, so quotes are as that model returned them and should be re-read before they are relied on. The registry's site, `modelcontextprotocol.io`, did not resolve from the research session. The registry was in preview. Nothing was published. Answers the brief of package AD5 in [adoption](../plan/adoption.md), and feeds [publishing setup](../plan/publishing-setup.md) and [decision 0531](../decisions/0531-the-server-is-listed-in-the-mcp-registry-from-its-pip-package.md). Extends [note 27](27-the-public-landscape-of-agent-tools.md), which found the registry and its publisher command but did not read the listing format.

Tags: **[read]** the text was opened (through the summarizer). **[memory]** not opened.

## Question

What file does a listing in the official MCP Registry need, how does the registry decide that a package on PyPI or npm belongs to a listing, which names may this project's owner use, and how is a listing published?

## Answer in short

- **The listing is one file, `server.json`, of metadata only.** The registry holds no package; it points at one on PyPI, npm, NuGet, crates.io, an OCI registry, or as an MCPB file **[read]**. The schema of the pages read is `https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json` **[read]**. A package names its `registryType`, `identifier`, `version`, and `transport` (`stdio` here) **[read]**.
- **The `description` is at most 100 characters**, and a longer one fails validation **[read]**.
- **A package proves it belongs to the listing by naming it.** A PyPI package carries the text `mcp-name: <name>` in its README, which becomes its page on PyPI; an HTML comment may hold it, and it must end at a space, a tag, the end of the comment, or the end of a line, so a full stop after the name defeats it **[read]**. An npm package carries `"mcpName": "<name>"` at the top of its `package.json` **[read]**. A package published without the marker cannot be listed at that version.
- **A name under `io.github.<account>/` is granted to that GitHub account.** Signing in with GitHub grants the account's own namespace; an organization's namespace needs an owner of it, and the interactive sign-in cannot reach one **[read]**. Whether the account's letters must match in case is not said in the pages read; this project writes the account as GitHub shows it, `MHughesDev`.
- **Publishing is a command,** `mcp-publisher`: `login github` by a device code for a person, or `login github-oidc` from a workflow with `id-token: write`, then `publish` **[read]**. The documentation pins the command's version and checks its release with `cosign`, and says not to take `latest` **[read]**. The package must be on its own registry first **[read]**.
- **Packages' launch arguments** are given as `packageArguments`, positional or named, and the runner as `runtimeHint` **[memory]**: not in the pages read, and to be confirmed by the registry's validation at the first publish.

## What it means here

The project's pip package, at 0.1.0, carries no marker, so 0.1.0 cannot be listed; the first version that can is the next one published to PyPI. The npm packages are not published, so the entry lists the PyPI package alone. A version check holds the entry's versions and the two markers together ([decision 0531](../decisions/0531-the-server-is-listed-in-the-mcp-registry-from-its-pip-package.md)).

## Sources

- `docs/modelcontextprotocol-io/quickstart.mdx`, `package-types.mdx`, `authentication.mdx`, and `github-actions.mdx` in the repository `modelcontextprotocol/registry`, branch `main`, read on 2026-12-06.
