# Schemas of the agent packages

The schemas `tools/agent_packages.py` holds the generated agent packages to.
None of them is a copy of a published schema file, and each says so in its
`$comment`, with what it was written from.

| File | Holds | Written from, on 2026-11-28 |
| --- | --- | --- |
| `agent-plugins-1.0.0-plugin.schema.json` | `agent/agent-plugin/plugin.json` | The Agent Plugins 1.0 reference package, `github.com/agentplugins/agent-plugins-example`: its `plugin.json`, its migration guide, and its validation checklist. The canonical file, `https://agent-plugins.org/schemas/1.0.0/plugin.schema.json`, could not be reached from the session that wrote this one |
| `agent-plugins-1.0.0-mcp.schema.json` | `agent/agent-plugin/mcp.json` | The same reference package. The canonical file, `https://agent-plugins.org/schemas/1.0.0/mcp.schema.json`, could not be reached |
| `claude-code-plugin.schema.json` | `agent/claude-code/.claude-plugin/plugin.json` | The client's plugin manifest reference, `https://code.claude.com/docs/en/plugins-reference`, which publishes no schema file |
| `claude-code-mcp.schema.json` | `agent/claude-code/.mcp.json` | The client's MCP documentation, `https://code.claude.com/docs/en/mcp` |
| `claude-code-marketplace.schema.json` | `.claude-plugin/marketplace.json` | The client's marketplace reference, `https://code.claude.com/docs/en/plugins/marketplace-reference.md`, and its guide `https://code.claude.com/docs/en/plugin-marketplaces` |

The checker in `tools/agent_packages.py` reads a small part of JSON Schema:
`type`, `required`, `properties`, `additionalProperties`, `items`, `const`,
`enum`, `pattern`, `minLength`, `maxLength`, `minItems`, and
`minProperties`, and ignores `$comment`, `$schema`, `$id`, `title`, and
`description`. A schema that uses any other keyword is refused by name, so
that replacing a reconstructed file with the canonical one, once it can be
fetched, is noticed if the canonical one needs more.

The client's own validator, `claude plugin validate`, is the authority for
its two files; run it on the repository root and on `agent/claude-code`
before a release.
