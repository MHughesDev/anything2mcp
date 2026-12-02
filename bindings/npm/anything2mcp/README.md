# anything2mcp

<!-- Generated from the repository's README.md by tools/package_pages.py: do not edit between these markers. -->

Anything2MCP is an MCP server that gives your AI agent the tools to build MCP tools over the software and systems you already have access to: web applications, HTTP APIs, command-line programs, databases, files, and other MCP servers. It works from your side, through what you can already see and do in that software, so its maker does not have to build anything. Your agent explores the system and drafts the tools; Anything2MCP tests them, serves them to any MCP client, and runs them the same way every time. Nothing goes live, and nothing changes your data, until you approve it.

## Use it from your agent

Anything2MCP is one MCP server: it serves the building tools to your agent, and then serves the tools your agent builds. This flow runs end to end in CI as `crates/anything2mcp/tests/quickstart.rs`.

1. **Install and connect.** `pip install anything2mcp` (or run it with `uvx anything2mcp`). With Rust, from version 0.1.1, `cargo install anything2mcp` builds it from crates.io, and `cargo binstall anything2mcp --bin anything2mcp` takes the prebuilt program from the release page. In a folder for your tools, `anything2mcp init` makes a project, and `anything2mcp connect claude-code --toolset agent` adds it to your agent. Profiles ship for `claude-code`, `cursor`, `codex`, `claude-desktop`, and `vscode`; `--print` shows the entry for any other client. In Claude Code you can instead install the plugin, which adds four skills (wrap a system, add a write, fix drift, use published tools): `/plugin marketplace add MHughesDev/anything2mcp`, then `/plugin install anything2mcp@anything2mcp`; it starts the server with `uvx`, so it needs [uv](https://docs.astral.sh/uv/). Other clients: [agent/](https://github.com/MHughesDev/anything2mcp/blob/main/agent/README.md).
2. **Ask your agent** to wrap a system: "Use anything2mcp to make tools for the order system at http://127.0.0.1:4010". To try this safely, run the built-in test application, `example-app` (see [Try it from source](https://github.com/MHughesDev/anything2mcp#try-it-from-source)).
3. **The agent explores, drafts, and tests.** It wraps the system (`a2m_target_wrap`), reads what was found (`a2m_scout_report`), tries reads (`a2m_draft_try`), and prepares them for publishing (`a2m_draft_ready`), which hands you a link.
4. **You review and approve.** The link opens a page on your machine that shows exactly what will be published. You approve with your operating system's prompt.
5. **Your agent uses the new tools.** With `--toolset agent` they are listed by name; it can always find and call them with `a2m_tool_search` and `a2m_tool_call`, including tools published after it connected.

A client without the plugin gets the same guidance from the server itself, through its instructions and four prompts: `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`.

<!-- End of the part generated from README.md. -->

## The package

The project lives at <https://github.com/MHughesDev/anything2mcp>, where you will find the documentation, the roadmap, and how to report a problem.

`npm install anything2mcp` gives the `anything2mcp` program, with `a2m` as a short name for it. The program itself comes in a separate package for each platform, such as `@anything2mcp/linux-x64`, which npm installs as an optional dependency. Nothing is downloaded by a script, and no install script runs.

The package also has a thin client of the local engine, with no dependency. It is a preview in the first release, and its documented surface is five calls:

```js
const { connect } = require("anything2mcp");

const client = await connect({ project: "." });
await client.toolSearch({ query: "order" });                                   // find a published tool
const run = await client.toolCall({ tool: "example_api_orders_get", input: { order_id: "A-100" } });
await client.runGet({ run_id: "<run id from the answer>" });                       // get a run
await client.runResume({ run_id: "<run id>" });                                    // resume a stopped run
await client.runCancel({ run_id: "<run id>" });                                    // cancel one
client.close();
```

These five are the client's only typed methods, with types (`.d.ts`, written by a generator, no compile step) from the OpenAPI document the engine serves. Any other action the engine serves is reached with `client.call(action, input)`, such as `client.call("engine.status", {})`; that is not part of what the preview promises, and may change. When no engine runs, `connect` has the program of the platform package start one, by running `anything2mcp engine start` as any command would, and then connects to it; `connect({ start: false })` starts nothing and rejects with `engine_unreachable`. It reaches it on macOS and Linux by its socket, after checking that the socket belongs to you. On Windows Node cannot tell who serves a pipe, so `connect` runs the program's `anything2mcp channel` command, which opens the engine's pipe after checking that it is served as you, as every command does, and then carries the client's bytes without reading them. `binary` names the program; it is the platform package's by default.

Most people do not need the client: an agent uses the program through MCP, with `npx -y anything2mcp stdio` as the agent plugin's entry.

If you install with optional dependencies left out, the program is missing, and `anything2mcp` says which package to install.

Licensed under the MIT licence.
