# Anything2MCP

**Turn software and systems into safe, deterministic, agent-accessible capabilities.**

Rust-powered core. Python-first distribution. MCP-native interfaces.

[![CI](https://github.com/MHughesDev/anything2mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/MHughesDev/anything2mcp/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Anything2MCP is a toolkit that wraps a system you are already entitled to use (a web application, an HTTP service, a command-line program, a database, files, a message stream, a device) in tools that any MCP client can call, and that do the same thing every time.

- **No model runs inside a tool call.** A tool is a compiled target. A step that cannot be done as written stops with a named failure.
- **A write is recorded first, then read back and compared.** A run whose answer was lost is reconciled before anything is sent again.
- **A person at the machine approves a write and publishes a tool.** An agent asks; it cannot approve or publish, and no command, tool, or route does it for them. Each approval passes the operating system's own presence prompt. On one machine under one account this stops a mistaken, runaway, or steered agent; it does not stop a hostile program already running as you, which can change your files, and on Linux one that has your password can pass the prompt ([the limit](docs/spec/2-kernel/222-front-doors-and-the-local-engine.md#what-may-never-be-done-from-a-local-command)).
- **Secrets never reach the caller.** Tokens and passwords stay in the engine's vault; the tests plant them and find them in no result, log, trace, or file.
- **Nothing phones home.** Usage data, crash reports, and update checks are off unless a person switches them on.

## Use it from your agent

Anything2MCP is one MCP server that builds tools and serves them. Your agent does the build-time judgment; the engine is the deterministic runtime that records every write, reads it back, waits for you to approve, and keeps every secret out of what it answers ([decision 0496](docs/decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md)). The quickstart below is a test, `crates/anything2mcp/tests/quickstart.rs`, which drives the same steps through the MCP door.

1. **Install the plugin.** In Claude Code: `/plugin marketplace add MHughesDev/anything2mcp`, then `/plugin install anything2mcp@anything2mcp`. Clients that read the Agent Plugins 1.0 format load `agent/agent-plugin/`. Each carries four skills (wrap a system, add a write, fix drift, use published tools) and the MCP entry `npx -y anything2mcp stdio --toolset agent`, one server whose combined toolset lists the building tools, the calls around published tools, and up to 50 published tools. Until the packages are published, point the entry at a binary you built, as [agent/README.md](agent/README.md) shows.
2. **Ask your agent:** "wrap http://127.0.0.1:4010 with anything2mcp", with the test application, `example-app`, running (see [Try it from source](#try-it-from-source)).
3. **The agent drafts, tries, and asks.** It calls `a2m_target_wrap`, reads `a2m_scout_report`, tries a read with `a2m_draft_try`, lints with `a2m_draft_lint`, and calls `a2m_draft_ready`, which answers `needs_person` with a link.
4. **You open the link and approve,** past your machine's presence prompt. The agent cannot do this step.
5. **The agent calls the new tool.**

A client with no plugin gets the same guidance from the server itself: its instructions and four prompts, `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`.

## Status

**Version 0.1.0 is not yet published, and nothing is on PyPI or npm**: those names are not held yet, so `pip install anything2mcp` does not work today. A program built from this repository says `anything2mcp 0.1.0`. You build it from source, or, on Windows, download the tester kit CI builds and follow [trying the program on Windows](docs/plan/trying-the-preview-on-windows.md). The first release waits for its full scope ([decision 0493](docs/decisions/0493-the-first-release-has-its-full-scope-again-and-the-prepared-preview-is-not-tagged.md)): among what is left, the presence prompt and the approval page are to be passed by a person on macOS and Windows as they have been on Linux, the first hour is to be measured with a person or an agent in the loop, and a copy test is to be run from a Windows and a macOS machine.

What exists and is tested in CI on Windows, macOS, and Linux: the kernel, nine packs, the local engine with its command line and stdio proxy, the tool-building flow (scout, drafts, recorded fixtures, gates, promotion, publish on a page by a person), and verified writes with reconciliation, all against the built-in test stands. Separate CI jobs run the data pack against a real PostgreSQL server, the stream pack against a real NATS server, the desktop pack on Linux against its stand, the Linux presence prompt against a real polkit, and the wheel and npm packages on the three systems.

The first release is the solo shape on Linux, on Windows once it has been proven by hand, and on macOS as presumed: built and tested in CI on macOS, never run by a person on a real Mac ([decision 0515](docs/decisions/0515-macos-is-presumed-and-windows-is-proven-by-the-owner-by-hand.md)), with its core loop, the web, HTTP, MCP, command, data, and file packs, and the agent front door; the stream, device, and desktop packs, watches, and the thin clients ship as preview; a home server reached from your other devices is the next release ([decision 0495](docs/decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)). Not built yet: plug-ins, MCP over HTTP, remote runners, ten of the twelve publish gates (the schema and lint gate and the offline replay run; `test` lists the rest as not run), and drafting of writes by the scout (it drafts reads only; you or your agent draft writes). The presence prompts of macOS and Windows are written and not yet run by a person. The [roadmap](docs/plan/roadmap.md) has every package and its state.

## Try it from source

You need the Rust toolchain (`rustup` installs the pinned one) and a Unix shell. This builds the program and the test application, an imaginary order system, and turns one of its reads into a tool. The engine gets a home of its own beside the project, not inside it, on a short path: its socket lives there, and Unix limits a socket's path to about 100 bytes. On Linux this build has no operating-system key store, so the vault takes its root key from a passphrase by default: set it in the shell (16 bytes or more, and keep it), and a command hands it to the engine it starts. The passphrase opens every secret the vault holds, so type it at a prompt that writes nothing to your shell's history, as below, and start your agents from another terminal: a program started from this shell inherits it.

```sh
git clone https://github.com/MHughesDev/anything2mcp && cd anything2mcp
cargo build -p anything2mcp -p example-app
export PATH="$PWD/target/debug:$PATH"
example-app &                    # example-app is listening on http://127.0.0.1:4010

mkdir ~/a2m-try && cd ~/a2m-try
export A2M_HOME="$PWD/home"
read -rs A2M_VAULT_PASSPHRASE && export A2M_VAULT_PASSPHRASE   # type it; it is not shown or kept
mkdir first-project && cd first-project

# Make a project, point it at the test application, and let the scout
# draft and try its reads. Nothing here writes to the application.
anything2mcp init
anything2mcp add example --address http://127.0.0.1:4010/ --kind http   # the target, the scout, and its report
anything2mcp try example --tool example_api_orders_get --input '{"order_id": "A-100"}'
```

At a terminal, an answer is printed as text, and every step it names is written as the command that takes it; piped or redirected, or with `--json`, it is one JSON object, the form an agent reads, which names each step as its action. `add` prints the scout's report, which ends in the step to take next. Shortened:

```text
Drafted reads: 8: 7 proven, 0 waiting for a sign-in, 1 failed, 0 not tried, 0 held.
Tried: `example_api_orders_get`: proven, 5 of 5 completed.
Tried: `example_api_stock_get`: failed, 2 of 3 completed.     (the stand fails every third call)
...
next, to record the offline test and fixture of each read the scout proved, ...:
  anything2mcp draft ready example
```

`try` runs one draft in the sandbox, and only reads:

```text
result:
  customer: Example Customer One
  order_id: A-100
  status: draft
status: completed
warning: This was a trial of a draft in the sandbox; nothing was published.
```

To make the proven reads published tools, one command does the rest (`ready` is the short name of `draft ready`): for each read a trial proved, it records an offline test from one real read (every value replaced by a made-up one), promotes the read's binding on that evidence, runs the gates, and asks a person to publish.

```sh
anything2mcp ready example
# Seven reads are ready; `example_api_stock_get` is left alone, with its reason,
# so no publish is asked for yet (exit code 1). `next` names its removal:
anything2mcp draft delete example --files operations/api_stock_get.yaml
# Its `next` is `ready` again, which now asks for the publish:
anything2mcp ready example --version 1.0.0   # needs_person (exit code 3), and a link: only the person's press is left
```

The answer tells an agent to give the person the link and stop. At a terminal, you are that person: open the link in a browser on the same machine. It is good for 15 minutes; `ready example --version 1.0.0` again gives a fresh one.

**This is where a run by hand stops on most machines.** The link opens a page that shows exactly what will be published and which gates ran. Pressing Carry out raises the operating system's presence prompt, and only a person passing it publishes. On a Linux desktop the prompt is polkit's, once an administrator has installed the project's polkit policy file, `crates/a2m-local/polkit/io.github.mhughesdev.anything2mcp.presence.policy`, into `/usr/share/polkit-1/actions`: where it is missing, `anything2mcp doctor` and the page both give the one `sudo` command that installs the engine's own copy after checking its digest. In a container or with no desktop, the page and `anything2mcp doctor` (its `presence` check, `component_missing`) say that nothing on the machine can approve, and `doctor` answers `component_missing` overall; nothing is published: that is the design, not a fault. Until a publish, `call` answers `not_found`, and says that a publish of the target waits for its person and where; `anything2mcp status example` names that publish too. The macOS and Windows prompts are written and not yet run by a person, so a publish by hand there is untried. After the press, `anything2mcp ready example --version 1.0.0` again says the version is published, and `anything2mcp call example_api_orders_get --input '{"order_id": "A-100"}'` reads the order. The whole flow is the test `crates/anything2mcp/tests/ready.rs`, which stands in for the prompt and runs on all three systems in CI; each step `ready` takes is also an action of its own (`fixture record`, `test`, `binding promote`, `publish`), which the guidance file the project holds describes.

`anything2mcp engine stop` stops the engine (with none running it says so, and `engine status` says none runs and starts none), `kill %1` stops the test application started with `&`, and deleting `~/a2m-try` removes everything the run made. `anything2mcp doctor` says what this machine lacks and how to fix it, and `anything2mcp config show` lists every setting and the layer that set it. If you forget the passphrase, the first command answers `vault_passphrase_missing` with the fix; a home on a path too long for a socket answers `socket_path_too_long`, with the longest that works.

## Connect an agent

`anything2mcp connect claude-code` (or `cursor`, `codex`, `claude-desktop`, `vscode`) shows the change to that client's configuration file and writes it when you say yes; `--print` shows the entry only. These five profiles ship as data, all alike; a profile you keep under the same name wins, and `generic` prints a block for any other client.

By hand: An MCP client starts `anything2mcp stdio`, which copies MCP messages over standard input and output to the local engine, and starts the engine if none runs. Most clients take a block of this shape in their configuration file; use full paths:

```json
{ "mcpServers": { "anything2mcp": {
    "command": "/full/path/to/anything2mcp",
    "args": ["stdio", "--project", "/full/path/to/first-project"],
    "env": { "A2M_HOME": "/full/path/to/a2m-try/home" }
} } }
```

The default toolset, `use`, serves the published tools and the calls around them (`a2m_tool_search`, `a2m_tool_call`, `a2m_run_resume`, and others). `["stdio", "--toolset", "build", ...]` serves the authoring actions instead, so an agent can do the steps above itself, and `--toolset agent` serves both, as the plugin does; `anything2mcp guide [topic]` shows the server's instructions and prompts at a terminal; `a2m_action_run` reaches any action by name. Start the engine from a terminal first (any command does it, and it stops by itself after `engine.idle_stop_minutes` idle), so that the passphrase is in its environment and not in a client's file. Any client that speaks MCP over stdio can use it; none is preferred. `anything2mcp connect` prints this block's inner entry for your project, as text at a terminal; `anything2mcp connect --json` prints it as JSON, under `result.block`, to put inside `mcpServers`. A client profile you keep as data writes it into that client's file.

## How it works

```text
   discover          model            verify           publish            run
  ──────────►     ──────────►     ──────────►      ──────────►      ──────────►
  what the        plain files     offline tests    a person         compiled target,
  system can      describing      and trials;      reads the        every write
  do, with        each tool       the gates        page and         read back
  evidence                                         says yes
```

1. **Discover.** The scout identifies each surface, reads what the system publishes about itself, and looks at it live. It writes nothing to the system.
2. **Model.** Reads that follow by rule are drafted as plain files. You, or your agent, supply the judgment: names, meaning, which reads matter, and every write, which you or your agent draft as plain files for you to approve.
3. **Verify.** A read is tried five times; an offline test replays a scrubbed fixture; the gates run. A drafted binding cannot act until it is promoted on that evidence.
4. **Publish.** A person reads the page, ordered by risk, and passes the machine's presence prompt. An agent cannot do this step.
5. **Run.** Agents call the tools. By default a write rests at `needs_approval` until a person approves it, and is then recorded, made, and read back. Anything not as described is a named stop. [The scout, and who does what](docs/spec/4-building-tools/402-the-scout-and-who-does-what.md) draws the line between what the toolkit automates and what it leaves to you.

## What it can latch onto

A neutral kernel does the work that is the same everywhere; a pack knows one kind of system, and each must clear [the same bar](docs/spec/2-kernel/202-kernel-and-packs.md). "Built" means proven against the pack's test stand. [What it latches onto](docs/spec/1-product/106-what-it-latches-onto.md) has the full catalog, with what each kind needs and what is refused.

| Kind of system | Reached through | State |
| --- | --- | --- |
| Web applications | The page, as a person uses it, in a browser the engine owns; requests the page itself makes | Built: reads and verified writes. Needs Chrome, Edge, or Chromium. Tools a site publishes: designed |
| HTTP services | Direct requests; an imported OpenAPI description | Built: reads and verified writes. GraphQL and OData: designed |
| Existing MCP servers | Pass-through to the tools a mapping names, with verification added | Built: reads and verified writes, over HTTP, and a local program on macOS and Linux |
| Command-line programs | Declared commands with typed arguments, never a shell | Built: reads and verified writes |
| Databases | Declared statements with bound parameters | Built: reads and verified writes on an embedded database file; PostgreSQL in a build with the `postgres` feature, off by default |
| Files | Named places in delimited text, JSON, and workbooks | Built: reads; verified writes for delimited text and JSON |
| Streams and queues | Bounded reads and keyed publishes, NATS with JetStream | Built: reads and keyed publishes. A publish with no way to read it back ends as acknowledged, not verified |
| Devices | The device's own link, with a range on every writable point | Built: reads and verified writes, against its simulator. Firmware: designed |
| Desktop applications | The operating system's accessibility interface | Built: reads, on Linux only. Windows is being built; macOS is not built |

## What it does not do

Each limit carries its kind, as in [SCOPE.md](SCOPE.md): a rule (one of the ten rules in AGENTS.md, which only the owner changes), a choice (a design choice in force today), or not yet.

- **It does not improvise.** No model runs at run time, so when a page or a response changes, a tool stops with a named failure instead of finding its way around. Rule 1.
- **It does not use your everyday browser profile.** The browser runs with a data directory the engine owns. Rule 5; the owner confirmed it ([decision 0242](docs/decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)). A permission you grant the engine in the system's own settings is within the rule.
- **It does not click by pixel or read a screenshot.** It reaches controls through the page or the accessibility tree, or not at all. Rules 1, 3, and 7; the owner decided that nothing in a run reads a picture; the scout may keep a screenshot as build-time evidence, which is not built yet ([decision 0242](docs/decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)).
- **It does not get past a sign-in, a licence check, or bot protection.** A block is a named stop. Rule 5.
- **It does not loosen its rules by setting.** An empty settings file is the safe single-user installation; layers closer to a project can only make things stricter ([configuration](docs/spec/2-kernel/226-configuration.md)). Choice ([decision 0066](docs/decisions/0066-configuration-in-layers-that-may-only-tighten-and-a-bar-that-is-measured.md)).

## Installing

Three ways, in this order, once a release is published ([decision 0498](docs/decisions/0498-one-binary-and-pip-and-npm-are-launchers-of-it.md)): the agent plugin above; `npx -y anything2mcp` or `uvx anything2mcp`, which deliver the one binary; or a manual download of the binary from a release. Today, only from source, as above, or on Windows from the tester kit. A release will bring one binary by three routes: a pip wheel for eight platforms, an npm launcher with eight platform packages, and a standalone archive per platform on the release page ([RELEASING.md](RELEASING.md)). The product is not published to crates.io ([decision 0242](docs/decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)). The release workflow builds and checks the wheels and the npm packages, and has never published; nothing is on a registry yet. [Publishing setup](docs/plan/publishing-setup.md) says what remains, and the [changelog](CHANGELOG.md) will say when it changes.

## Choosing what's on

The released program, and the agent plugin, carry every pack. `anything2mcp setup` lists them and writes the ones you want to `packs.enabled` in your settings, after showing the change; `doors.enabled` and `toolsets.enabled` switch off the MCP or REST door and a built-in toolset. What is off is refused by name, and `anything2mcp doctor` lists what is on. A build from source can leave packs out altogether: `cargo build -p anything2mcp --no-default-features --features tls,pack-http,pack-data`.

## Documentation

| You want to | Read |
| --- | --- |
| See the scope, both sides | [SCOPE.md](SCOPE.md): what it does and answers for, and what it does not, with each limit marked as a rule, a choice, or not built yet |
| Understand what this is | [Summary](docs/spec/1-product/101-summary.md) and [what it latches onto](docs/spec/1-product/106-what-it-latches-onto.md) |
| Know what "best" is being held to | [The bar](docs/spec/1-product/107-the-bar.md) |
| Configure it | [Configuration](docs/spec/2-kernel/226-configuration.md) |
| See the whole design | [The specification](docs/spec/README.md) |
| See what was decided and why | [Decision records](docs/decisions/README.md) |
| Check what is researched and what is a guess | [Research notes](docs/research/README.md) and [the hypotheses](docs/hypotheses/README.md) |
| See how the code fits together | [The architecture](docs/architecture/README.md), with one design per crate |
| Know the compiled target | [The roadmap](docs/plan/roadmap.md) and [the adoption compiled target](docs/plan/adoption.md) |
| See what it should feel like when finished | [The walkthrough](docs/reference/walkthrough.md) |
| Build it | [AGENTS.md](AGENTS.md) and [CONTRIBUTING.md](CONTRIBUTING.md) |

## Building from source

You need the Rust toolchain named in `rust-toolchain.toml`; `rustup` installs it on first use. Python 3.11 or newer runs the documentation audit.

```text
cargo build --workspace
cargo test --workspace
python3 tools/docs_audit.py
```

The web pack's tests need Chrome, Edge, or Chromium in a usual place; `A2M_TEST_BROWSER` names one elsewhere by its full path, and `A2M_TEST_BROWSER_NO_SANDBOX=1` lets a test run it as the superuser. Tests that need a PostgreSQL server, a NATS server, or a desktop session say they were skipped unless the environment asks for them (`A2M_TEST_POSTGRES` or `A2M_REQUIRE_POSTGRES=1`, `A2M_TEST_NATS`, `A2M_REQUIRE_DESKTOP=1`).

## Use it responsibly

Anything2MCP works through access you already have. Wrapping a system you do not own may be restricted by its terms, by law where you are, or by your organization's policy. Inspecting software, a device, or its firmware can be restricted in the same ways. Get agreement from the system's owner before using it on real work. The toolkit will not help you get past a protection. The design records who agreed to a system being wrapped; that record is not built yet, and the scout's report says so.

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how the project works and what a change needs. Please report a vulnerability privately, as [SECURITY.md](SECURITY.md) describes. Everyone taking part is expected to follow the [code of conduct](CODE_OF_CONDUCT.md).

## License

MIT. See [LICENSE](LICENSE).
