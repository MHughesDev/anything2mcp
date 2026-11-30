# Schemas of the agent packages

The schemas `tools/agent_packages.py` holds the generated agent packages to.
The two Agent Plugins files are the canonical schemas, copied unchanged; the
three Claude Code files are written here, because the client publishes no
schema file, and each says so in its `$comment`, with what it was written from.

| File | Holds | Written from, on 2026-11-28 |
| --- | --- | --- |
| `agent-plugins-1.0.0-plugin.schema.json` | `agent/agent-plugin/plugin.json` | The canonical file, `https://agent-plugins.org/schemas/1.0.0/plugin.schema.json`, copied unchanged on 2026-11-30 from `schemas/1.0.0/plugin.schema.json` of `github.com/agentplugins/agent-plugins-spec` at commit `6395e890` (2026-11-13). Apache License 2.0, whose text is `LICENSE-agent-plugins-schemas.txt` |
| `agent-plugins-1.0.0-mcp.schema.json` | `agent/agent-plugin/mcp.json` | The canonical file, `https://agent-plugins.org/schemas/1.0.0/mcp.schema.json`, copied unchanged the same way from `schemas/1.0.0/mcp.schema.json`. Apache License 2.0 |
| `claude-code-plugin.schema.json` | `agent/claude-code/.claude-plugin/plugin.json` | The client's plugin manifest reference, `https://code.claude.com/docs/en/plugins-reference`, which publishes no schema file |
| `claude-code-mcp.schema.json` | `agent/claude-code/.mcp.json` | The client's MCP documentation, `https://code.claude.com/docs/en/mcp` |
| `claude-code-marketplace.schema.json` | `.claude-plugin/marketplace.json` | The client's marketplace reference, `https://code.claude.com/docs/en/plugins/marketplace-reference.md`, and its guide `https://code.claude.com/docs/en/plugin-marketplaces` |

The checker in `tools/agent_packages.py` reads a small part of JSON Schema:
`type`, `required`, `properties`, `additionalProperties`, `items`, `const`,
`enum`, `pattern`, `minLength`, `maxLength`, `minItems`, `minProperties`,
`oneOf`, `not`, `propertyNames`, and `$ref` as a pointer into the same file's
`$defs`, and ignores `$comment`, `$schema`, `$id`, `$defs`, `title`, and
`description`. A schema that uses any other keyword is refused by name, so a
later canonical file that needs more is noticed. The canonical files were also
checked with the `jsonschema` library (draft 2020-12): both generated files
pass.

The specification has a version 1.1.0 as well, which adds a hooks schema. The
package targets 1.0.0, as decision 0496 says; moving to 1.1.0 is a choice for
a later record.

The client's own validator, `claude plugin validate`, is the authority for
its two files; run it on the repository root and on `agent/claude-code`
before a release. On 2026-11-30, with Claude Code 2.1.332, both passed.
