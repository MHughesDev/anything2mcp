# Connecting agents

Any agent that speaks MCP over standard input and output can use Anything2MCP. No make of agent is preferred.

## With `connect`

From your project folder (`anything2mcp init` makes one):

```sh
anything2mcp connect claude-code --toolset agent
```

`connect` shows the change to the client's configuration file and writes it when you say yes. Profiles ship for:

| Profile | Client |
| --- | --- |
| `claude-code` | Claude Code |
| `cursor` | Cursor |
| `codex` | Codex |
| `claude-desktop` | Claude Desktop (Windows and macOS) |
| `vscode` | VS Code |

`--print` shows the entry without writing it, and `connect` with no client prints a block for any other client. A profile you keep under the same name, in the `clients` folder of your settings folder, wins over the shipped one. Restart the client after connecting.

## By hand

Most clients take a block of this shape; use full paths:

```json
{ "mcpServers": { "anything2mcp": {
    "command": "/full/path/to/anything2mcp",
    "args": ["--project", "/full/path/to/my-tools", "stdio", "--toolset", "agent"],
    "env": { "A2M_HOME": "/full/path/to/home" }
} } }
```

`A2M_HOME` is optional; it places the engine's own folder somewhere other than the default for your user.

## In a cloud agent's container

An agent that runs in a cloud container, such as a Claude Code cloud session on this repository, gets the server from the repository's `.mcp.json`, which the session reads when it starts. It runs `agent/cloud/start.sh`, which, in a cloud container only, makes a project in `~/a2m-cloud`, a vault passphrase of that container's own, and starts `uvx anything2mcp stdio --toolset agent`. Use an environment whose setup script fetches the package ahead of time (`uvx --quiet anything2mcp --version`), so the server starts at once ([decision 0528](../decisions/0528-cloud-sessions-get-the-server-from-the-repositorys-mcp-json.md)).

There, the agent wraps a system, drafts and tries reads, and makes them ready. Nothing can be published or written: a container has no person at a prompt, so the answer is `needs_person`, by design. It reaches only what the container's network allows, not your own machine. On your own machine, `connect` is the way; the launcher does nothing there.

## Choosing a toolset

| Toolset | Give it to an agent that should |
| --- | --- |
| `agent` | Build tools and use them. The usual choice |
| `build` | Build tools only |
| `use` | Only call tools that are already published. The default when no toolset is named |

A tool published after your agent connected is found with `a2m_tool_search` and called with `a2m_tool_call`; the `agent` toolset also lists up to 50 published tools by name.

## The plugin

The repository carries a Claude Code plugin with four skills (wrap a system, add a write, fix drift, use published tools) and an Agent Plugins 1.0 package for other clients; both start the server with `uvx`, so they need [uv](https://docs.astral.sh/uv/); see [agent/README.md](../../agent/README.md). A client without the plugin gets the same guidance from the server itself, through its instructions and four prompts: `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`. `anything2mcp guide` shows them at a terminal.

## Secrets and the engine

The engine runs as you, on your machine. A client's configuration file never holds a password or token: sign-ins and secrets are typed by you on the engine's own page, when your agent asks for them with `a2m_session_login` or `a2m_secret_request`. On Linux with a vault passphrase, start the engine from a terminal first (any command does it) so the passphrase stays out of the client's configuration.
