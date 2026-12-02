# Getting started

This takes about ten minutes. You install Anything2MCP, connect it to your agent, and have your agent build and publish a first tool over a built-in test system. Nothing real is touched.

## 1. Install

```sh
pip install anything2mcp        # or run it without installing: uvx anything2mcp
# with Rust, from version 0.1.1: cargo install anything2mcp
anything2mcp --version
anything2mcp doctor             # says what this machine lacks, and how to fix it
```

`pip` delivers the single program, `anything2mcp` (also `a2m`), for Windows, macOS, and Linux; the npm packages of the same program are not published yet. From version 0.1.1, `cargo install anything2mcp` builds the same program from crates.io, and `cargo binstall anything2mcp --bin anything2mcp` takes it prebuilt from the release page. Building from source is described in the [README](../../README.md#try-it-from-source).

On Linux without a desktop key store, Anything2MCP keeps its vault under a passphrase: set `A2M_VAULT_PASSPHRASE` (16 characters or more) in the shell before the first command. On Windows and macOS the system's own key store is used, and nothing needs setting.

## 2. Make a project and connect your agent

A project is a folder that holds the tools you build, as plain files you can read and keep in version control.

```sh
mkdir my-tools && cd my-tools
anything2mcp init                                  # makes the folder a project
anything2mcp connect claude-code --toolset agent
```

`connect` shows the change to your agent's configuration and writes it when you say yes. Profiles ship for `claude-code`, `cursor`, `codex`, `claude-desktop`, and `vscode`; see [Connecting agents](connecting-agents.md) for others. Restart your agent so it loads the server.

## 3. Start the test system

The repository includes `example-app`, an imaginary order system that behaves like real software, including a read that fails on purpose. With a build from source:

```sh
example-app        # listening on http://127.0.0.1:4010
```

On Windows, the tester kit that CI builds contains `example-app.exe`; see [trying it on Windows](../plan/trying-the-preview-on-windows.md).

## 4. Ask your agent

> Use anything2mcp to make read tools for the order system at http://127.0.0.1:4010 (an HTTP service; call the target `example`). When something needs me, give me the link. Then read order A-100 with the new tool.

Your agent wraps the system, reads what the scout found, tries the drafted reads, and prepares them for publishing. It then gives you a link.

## 5. Approve

Open the link on the same machine. The page shows exactly what will be published and which checks ran. Press **Carry out** and confirm with your operating system's prompt: Windows Hello, Touch ID or your password, or polkit on Linux. On Windows the prompt can open behind other windows; look for it on the taskbar.

## 6. Use the tool

Your agent calls the new tool and reads the order of *Example Customer One*. From now on, any agent connected to Anything2MCP can find and call it.

## Next

- [How it works](how-it-works.md): what happened in each step.
- [Safety and approvals](safety-and-approvals.md): writes, approvals, and secrets.
- To wrap your own software, give your agent its address and kind (`web`, `http`, `mcp`, `command`, `data`, or `file`).
