# anything2mcp

<!-- Generated from the repository's README.md by tools/package_pages.py: do not edit between these markers. -->

Anything2MCP is a toolkit that wraps a system you are already entitled to use (a web application, an HTTP service, a command-line program, a database, files, a message stream, a device) in tools that any MCP client can call, and that do the same thing every time.

## Use it from your agent

Anything2MCP is one MCP server that builds tools and serves them. Your agent does the build-time judgment; the engine is the deterministic runtime that records every write, reads it back, waits for you to approve, and keeps every secret out of what it answers ([decision 0496](https://github.com/MHughesDev/anything2mcp/blob/main/docs/decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md)). The quickstart below is a test, `crates/anything2mcp/tests/quickstart.rs`, which drives the same steps through the MCP door.

1. **Install the plugin.** In Claude Code: `/plugin marketplace add MHughesDev/anything2mcp`, then `/plugin install anything2mcp@anything2mcp`. Clients that read the Agent Plugins 1.0 format load `agent/agent-plugin/`. Each carries four skills (wrap a system, add a write, fix drift, use published tools) and the MCP entry `npx -y anything2mcp stdio --toolset agent`, one server whose combined toolset lists the building tools, the calls around published tools, and up to 50 published tools. Until the packages are published, point the entry at a binary you built, as [agent/README.md](https://github.com/MHughesDev/anything2mcp/blob/main/agent/README.md) shows.
2. **Ask your agent:** "wrap http://127.0.0.1:4010 with anything2mcp", with the test application, `example-app`, running (see [Try it from source](https://github.com/MHughesDev/anything2mcp#try-it-from-source)).
3. **The agent drafts, tries, and asks.** It calls `a2m_target_wrap`, reads `a2m_scout_report`, tries a read with `a2m_draft_try`, lints with `a2m_draft_lint`, and calls `a2m_draft_ready`, which answers `needs_person` with a link.
4. **You open the link and approve,** past your machine's presence prompt. The agent cannot do this step.
5. **The agent calls the new tool.**

A client with no plugin gets the same guidance from the server itself: its instructions and four prompts, `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`.

<!-- End of the part generated from README.md. -->

## The package

The project is being built in the open at <https://github.com/MHughesDev/anything2mcp>, and is not ready for use yet.

`npm install anything2mcp` gives the `anything2mcp` program, with `a2m` as a short name for it. The program itself comes in a separate package for each platform, such as `@anything2mcp/linux-x64`, which npm installs as an optional dependency. Nothing is downloaded by a script, and no install script runs.

The package also has a thin client of the local engine, with no dependency. It is a preview in the first release (decision 0495 of the project), and its documented surface is five calls:

```js
const { connect } = require("anything2mcp");

const client = await connect({ project: "." });
await client.toolSearch({ query: "order" });                                   // find a published tool
const run = await client.toolCall({ tool: "example_order_get", input: { order_id: "A-100" } });
await client.runGet({ run_id: "<run id from the answer>" });                       // get a run
await client.runResume({ run_id: "<run id>" });                                    // resume a stopped run
await client.runCancel({ run_id: "<run id>" });                                    // cancel one
client.close();
```

These five are the client's only typed methods, with types (`.d.ts`, written by a generator, no compile step) from the OpenAPI document the engine serves. Any other action the engine serves is reached with `client.call(action, input)`, such as `client.call("engine.status", {})`; that is not part of what the preview promises, and may change. When no engine runs, `connect` has the program of the platform package start one, by running `anything2mcp engine start` as any command would, and then connects to it; `connect({ start: false })` starts nothing and rejects with `engine_unreachable`. It reaches it on macOS and Linux by its socket, after checking that the socket belongs to you. On Windows Node cannot tell who serves a pipe, so `connect` runs the program's `anything2mcp channel` command, which opens the engine's pipe after checking that it is served as you, as every command does, and then carries the client's bytes without reading them. `binary` names the program; it is the platform package's by default.

Most people do not need the client: an agent uses the program through MCP, with `npx -y anything2mcp stdio` as the agent plugin's entry.

If you install with optional dependencies left out, the program is missing, and `anything2mcp` says which package to install.

Licensed under the MIT licence.
