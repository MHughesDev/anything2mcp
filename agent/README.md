# Anything2MCP for agents

This folder packages Anything2MCP for the agents that build and use its
tools (decision 0496). It is separate from `.claude/skills/`, which holds
this repository's own development procedures, and from the engine's
plug-ins, which speak the plug-in protocol: an agent plugin here is a package
an agent client installs, not a plug-in of the engine.

| Path | What it is | Written by |
| --- | --- | --- |
| `skills/` | The four portable skills, `wrap-a-system`, `add-a-write`, `fix-drift`, and `use-published-tools`, each a folder with `SKILL.md` in the open Agent Skills form | Hand |
| `mcp-entry.json` | The one MCP server entry both packages carry | Hand |
| `plugin-source.json` | The packages' description, keywords, author, homepage, and marketplace | Hand |
| `schemas/` | The schemas the generated manifests are held to, with where each was written from | Hand |
| `claude-code/` | The Claude Code plugin: `.claude-plugin/plugin.json`, `.mcp.json`, and a copy of `skills/` | `tools/agent_packages.py` |
| `agent-plugin/` | The Agent Plugins 1.0 package: `plugin.json`, `mcp.json`, and a copy of `skills/` | `tools/agent_packages.py` |
| `../.claude-plugin/marketplace.json` | The marketplace that lists the Claude Code plugin, at the repository root | `tools/agent_packages.py` |

Change only the hand-written files, then run `python3 tools/agent_packages.py`.
CI runs it with `--check`, which fails when a generated file is stale, missing,
or does not meet its schema.

The skills are build-time help for an agent. They tell it which tools to call
and when to hand a link to the person; nothing in them runs a model when a
published tool is called. Every skill points at the server's MCP prompt of the
same name, which is the guidance for the version the server runs.

## Install the Claude Code plugin

In Claude Code:

```text
/plugin marketplace add MHughesDev/anything2mcp
/plugin install anything2mcp@anything2mcp
```

## The MCP server entry

Both packages start the server as:

```json
{"command": "npx", "args": ["-y", "anything2mcp", "stdio", "--toolset", "agent"]}
```

The same program is on PyPI; with `uv` the entry is:

```json
{"command": "uvx", "args": ["anything2mcp", "stdio", "--toolset", "agent"]}
```

**Until the packages are published**, neither form finds the program: the npm
and PyPI packages are not published yet. Build or install the binary, and
point the entry at it, with the project folder the tools are for:

```json
{"command": "/full/path/to/anything2mcp", "args": ["--project", "/full/path/to/project", "stdio", "--toolset", "agent"]}
```

`anything2mcp connect <client>` writes that entry into a client's own
configuration file for you, after showing the change; `--print` shows it
without writing. The stdio server serves the `use` toolset unless it is
given `--toolset build` or `--toolset agent`. The packages give
`--toolset agent`, the combined toolset of decision 0508: the task-shaped
tools for building tools, then the control tools for calling published ones
(`a2m_tool_search`, `a2m_tool_call`, `a2m_run_get`, and the rest), then
`a2m_action_search`, `a2m_action_describe`, and `a2m_action_run`, then the
published tools themselves, up to the setting `tools.agent_published_max`
(50 by default). A published tool past that count is found with
`a2m_tool_search` and called with `a2m_tool_call`. One entry serves it all,
so the client sees one server whose list grows as tools are published
(decision 0506). The `build` and `use` toolsets stay, for a person who wants
either alone.
