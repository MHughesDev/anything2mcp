# 0527. The agent packages start the server with uvx, from PyPI

**Status:** Accepted. Design decision, taken on 2026-12-01 by the lead. Any agent may supersede it with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-01

**Changes:** `agent/mcp-entry.json`, and the files `tools/agent_packages.py` generates from it: the Claude Code plugin's `.mcp.json` and the Agent Plugins package's `mcp.json`. Also the README, `agent/README.md`, and the guide's notes on installing and on the plugin.

## Context

0.1.0 was published to PyPI on 2026-12-01 and not to npm: npm's organisation and the nine packages' first publish are the owner's (row 0.2p). The plugin started the server with `npx -y anything2mcp`. A person who installed the plugin from the marketplace got its four skills, and a server that could not start, because npm had no such package. The README said the plugin needs the npm package; the guide said pip and npm both deliver the program.

## Decision

The one server entry is `{"command": "uvx", "args": ["anything2mcp", "stdio", "--toolset", "agent"]}`. `uvx` fetches the wheel for the machine from PyPI and runs the program it carries, with nothing installed by hand.

On 2026-12-01 this was checked against the published 0.1.0. That entry, given MCP's `initialize` and `tools/list` on its standard input, downloaded the wheel and answered as `anything2mcp 0.1.0`. It listed the `agent` toolset's 20 tools.

The npm entry stays documented in `agent/README.md`, for when the npm packages are published.

## Consequences

- The plugin works with what is published. A person needs [uv](https://docs.astral.sh/uv/) instead of Node.js; the README and the guide say so.
- When the npm packages are published, either entry works. Choosing between them again is a matter of which runtime the people who use the plugin more often have.
- `tools/agent_packages.py --check` holds the generated files to the entry, as before. `tools/versions.py` already accepts a `uvx` entry, with or without a pinned version.

## Alternatives

- **Keep `npx` and wait for npm.** Rejected: the plugin is broken until the owner sets up npm, and nothing in the plugin's install says so.
- **Pin the version (`anything2mcp==0.1.0`).** Not taken. The entry was unpinned under `npx` as well, and a pin would need bumping with every release. `tools/versions.py` would hold a pin to the version if one were added.
- **Have the plugin call a program installed with pip.** Rejected: the plugin cannot know where pip put it. `anything2mcp connect claude-code` already writes an entry with the full path, for people who install with pip.
