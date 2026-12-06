# Anything2MCP

**Turn the software you already use into MCP tools. The software's maker doesn't have to build anything.**

[![CI](https://github.com/MHughesDev/anything2mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/MHughesDev/anything2mcp/actions/workflows/ci.yml)
[![PyPI](https://img.shields.io/pypi/v/anything2mcp?label=PyPI)](https://pypi.org/project/anything2mcp/)
[![npm](https://img.shields.io/npm/v/anything2mcp?label=npm)](https://www.npmjs.com/package/anything2mcp)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

![An agent's tools being built over the built-in test order system: the scout drafts and tries reads, the publish gates pass, and a person reads the publish page and approves](docs/assets/demo.gif)

<sub>Real output from the built-in test application, trimmed to fit.</sub>

Anything2MCP is an MCP server that gives your AI agent the tools to build MCP tools over the software and systems you already have access to: web applications, HTTP APIs, command-line programs, databases, files, and other MCP servers. Your agent explores the system and drafts the tools; Anything2MCP tests them, serves them to any MCP client, and runs them the same way every time. Nothing goes live, and nothing changes your data, until you approve it.

```sh
pip install anything2mcp                              # or: uvx anything2mcp
mkdir my-tools && cd my-tools && anything2mcp init    # a folder for the tools you build
anything2mcp connect claude-code --toolset agent      # or cursor, codex, vscode, claude-desktop
```

Then ask your agent: *"Use anything2mcp to make tools for the system at &lt;address&gt;."* It works with any MCP client; `anything2mcp connect --print` shows the entry for a client with no profile. The [getting-started guide](docs/guide/getting-started.md) takes about ten minutes, and the [questions people ask](#questions-people-ask) are answered below.

## Why Anything2MCP

Most software your agent could help with offers it no tools: no API it knows, no MCP server from the vendor. Anything2MCP closes that gap using the access you already have.

- **Your agent builds the tools; you stay in charge.** The agent does the judgment work of finding what a system can do and drafting tools for it. Publishing a tool, and every change to your data, waits for your approval unless you choose to give your agent more autonomy. Approval is confirmed through your operating system's own prompt (Windows Hello, Touch ID or your password, or polkit on Linux). An agent can ask, but it cannot approve on your behalf.
- **Tools that behave the same every time.** A published tool is compiled from plain, readable files, and no AI model runs when it is called. If the software changes underneath it, the tool stops and says what it found, instead of guessing.
- **Every change is checked.** Before a write, the intent is recorded; after it, the value is read back from the system and compared. A write whose answer was lost is reconciled before anything is sent again, so nothing is done twice.
- **Your secrets stay with you.** Passwords and tokens are kept in an encrypted vault on your machine, and never appear in what a tool returns, in logs, or in anything the agent sees.
- **Local and private.** It runs on your machine, works with any MCP client, and sends nothing home.

## Use it from your agent

Anything2MCP is one MCP server: it serves the building tools to your agent, and then serves the tools your agent builds. This flow runs end to end in CI as `crates/anything2mcp/tests/quickstart.rs`.

1. **Install and connect.** `pip install anything2mcp` (or run it with `uvx anything2mcp`). With Rust, from version 0.1.1, `cargo install anything2mcp` builds it from crates.io, and `cargo binstall anything2mcp --bin anything2mcp` takes the prebuilt program from the release page. In a folder for your tools, `anything2mcp init` makes a project, and `anything2mcp connect claude-code --toolset agent` adds it to your agent. Profiles ship for `claude-code`, `cursor`, `codex`, `claude-desktop`, and `vscode`; `--print` shows the entry for any other client. In Claude Code you can instead install the plugin, which adds four skills (wrap a system, add a write, fix drift, use published tools): `/plugin marketplace add MHughesDev/anything2mcp`, then `/plugin install anything2mcp@anything2mcp`; it starts the server with `uvx`, so it needs [uv](https://docs.astral.sh/uv/). Other clients: [agent/](agent/README.md).
2. **Ask your agent** to wrap a system: "Use anything2mcp to make tools for the order system at http://127.0.0.1:4010". To try this safely, run the built-in test application, `example-app` (see [Try it from source](#try-it-from-source)).
3. **The agent explores, drafts, and tests.** It wraps the system (`a2m_target_wrap`), reads what was found (`a2m_scout_report`), tries reads (`a2m_draft_try`), and prepares them for publishing (`a2m_draft_ready`), which hands you a link.
4. **You review and approve.** The link opens a page on your machine that shows exactly what will be published. You approve with your operating system's prompt.
5. **Your agent uses the new tools.** With `--toolset agent` they are listed by name; it can always find and call them with `a2m_tool_search` and `a2m_tool_call`, including tools published after it connected.

A client without the plugin gets the same guidance from the server itself, through its instructions and four prompts: `wrap_a_system`, `add_a_write`, `fix_drift`, and `use_published_tools`.

## Try it from source

You need the Rust toolchain (`rustup` installs the pinned one) and a Unix shell. This builds the program and the test application, an imaginary order system, and turns one of its reads into a tool. On Linux without a desktop key store, the vault takes its key from a passphrase you set in the shell; type it at a prompt that keeps no history, as below.

```sh
git clone https://github.com/MHughesDev/anything2mcp && cd anything2mcp
cargo build -p anything2mcp -p example-app
export PATH="$PWD/target/debug:$PATH"
example-app &                    # listening on http://127.0.0.1:4010

mkdir ~/a2m-try && cd ~/a2m-try
export A2M_HOME="$PWD/home"
read -rs A2M_VAULT_PASSPHRASE && export A2M_VAULT_PASSPHRASE   # 16 characters or more
mkdir first-project && cd first-project

anything2mcp init
anything2mcp add example --address http://127.0.0.1:4010/ --kind http   # the scout drafts and tries reads
anything2mcp try example --tool example_api_orders_get --input '{"order_id": "A-100"}'
anything2mcp ready example
anything2mcp draft delete example --file operations/api_stock_get.yaml   # the test app fails this one on purpose
anything2mcp ready example --version 1.0.0   # prints a link: open it and approve
anything2mcp call example_api_orders_get --input '{"order_id": "A-100"}'
```

Every answer names the next step to take. At a terminal it is printed as text; piped, or with `--json`, it is one JSON object, the form an agent reads. Approval needs your operating system's prompt: on a Linux desktop that is polkit, and `anything2mcp doctor` gives the one command that installs its policy file. In a container with no desktop nothing can approve, by design. `anything2mcp engine stop` stops the engine; deleting `~/a2m-try` removes everything the run made.

On Windows, CI builds a tester kit with the program and the test application; [trying it on Windows](docs/plan/trying-the-preview-on-windows.md) walks through it.

### Connect an agent by hand

An MCP client starts `anything2mcp stdio`, which connects it to the local engine and starts the engine if none is running. Most clients take a block like this (use full paths):

```json
{ "mcpServers": { "anything2mcp": {
    "command": "/full/path/to/anything2mcp",
    "args": ["stdio", "--toolset", "agent", "--project", "/full/path/to/first-project"],
    "env": { "A2M_HOME": "/full/path/to/a2m-try/home" }
} } }
```

Three toolsets are served:

- **`use`** (the default): your published tools and the calls around them, such as `a2m_tool_search`, `a2m_tool_call`, and `a2m_run_resume`.
- **`build`**: the tools for building new ones.
- **`agent`**: both.

`anything2mcp guide` shows the server's instructions and prompts at a terminal.

## How it works

Your agent supplies the judgment; an engine on your machine supplies the guarantees.

```text
   discover          model            verify           publish            run
  ──────────►     ──────────►     ──────────►      ──────────►      ──────────►
  what the        plain files     offline tests    you review       compiled tools;
  system can      describing      and live         the page and     every write
  do              each tool       trials           approve          read back
```

1. **Discover.** The scout looks at the system: what it publishes about itself, and how it behaves. It never writes to the system.
2. **Model.** Reads that follow a clear pattern are drafted as plain files. Your agent (or you) adds the judgment: names, meaning, which reads matter, and any writes.
3. **Verify.** Each read is tried against the live system; an offline test replays a scrubbed recording; a draft cannot act until it has passed.
4. **Publish.** You see exactly what will go live, ordered by risk, and approve it.
5. **Run.** Agents call the tools. A write waits for your approval by default, then is recorded, made, and read back. Anything unexpected is a clear, named stop.

**Reverse engineering, openly.** Coding agents now drive decompilers, binary analysers, and traffic recorders as easily as any other tool, and that is welcome here. While building, your agent may learn how a system behaves by watching its traffic, reading its files, or decompiling it, using software you are entitled to use. What it learns is only a draft: it is tried against the system and approved by you before it becomes a tool, and nothing it learns is used to get past a sign-in or a protection. Much of the method is credited to [REA (Reverse Engineer Anything)](https://github.com/morluto/rea), which the project studied from source. [Discovery by observation and reverse engineering](docs/spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md) says what is allowed and why.

## What it works with

| Kind of system | How it connects | In 0.1.0 |
| --- | --- | --- |
| Web applications | The pages, as you use them, in a browser Anything2MCP owns, never your everyday profile | Reads and verified writes. Needs Chrome, Edge, or Chromium |
| HTTP APIs | Direct requests, with an OpenAPI description when the service has one | Reads and verified writes |
| Existing MCP servers | The tools you choose, with verification added | Reads and verified writes |
| Command-line programs | Declared commands with typed arguments, never a shell | Reads and verified writes |
| Databases | Declared statements with bound parameters | Reads and verified writes on SQLite; PostgreSQL in a build with the `postgres` feature |
| Files | CSV and other delimited text, JSON, and spreadsheets | Reads; verified writes for delimited text and JSON |
| Streams and queues | NATS with JetStream | Preview: reads and keyed publishes |
| Devices | The device's own link, with a range on every writable value | Preview: reads and verified writes, tested against a simulator |
| Desktop applications | The operating system's accessibility interface | Preview: reads on Linux; Windows and macOS reads tested in CI |

"Verified writes" means each write is recorded before it is sent and read back afterwards. Writes are drafted by your agent, not by the scout. The [full catalog](docs/spec/1-product/106-what-it-latches-onto.md) lists what each kind needs and what is refused.

## Questions people ask

**Is this scraping?** It works through the access you already have, openly. The browser runs with its own profile, never your everyday one, and it never spoofs a client, solves a CAPTCHA, gets past multi-factor sign-in, or gets around a licence check. Where a system blocks it, it stops and says so. Where a system has an API or an MCP server, it uses that instead of the pages.

**UI automation breaks when the software changes. What happens then?** The tool stops with a named reason instead of guessing. Each tool is compiled from plain files that say what it expects to find; when the system no longer matches, the call fails closed, and the drift report tells your agent what changed so it can draft the fix for you to approve.

**Does an AI model run when a tool is called?** No. Your agent's judgment is used while it builds a tool. A published tool runs the same steps every time, and nothing in a run calls a model.

**Can a prompt injection make it do something I did not approve?** Text a system returns is handed to your agent as data, marked untrusted, never as an instruction. No input can change where a request goes or which file is read, an agent cannot raise its own autonomy, and every publish and every write waits for you unless you chose otherwise. The design's answers to the OWASP Top 10 lists for LLM and agentic applications are [in spec section 502](docs/spec/5-security/502-defending-against-a-manipulated-agent.md#against-the-owasp-lists), with what each leaves open.

**What does "verified" mean for a write?** The intent is recorded before the write is sent. Afterwards the value is read back from the system and compared. If the answer to a write is lost, it is reconciled before anything is sent again, so nothing is done twice. Where a system gives nothing to read back, the operation is declared irreversible, you approve it as that, and it is never called verified.

**Why not just use the vendor's API?** Use it when there is one: Anything2MCP wraps HTTP APIs and existing MCP servers too, and adds the approvals, the read-back, and the audit log. Most software a person uses at work has no API their agent knows, and no MCP server from its maker.

**Does it send anything home?** Not unless you switch it on. It runs on your machine and keeps secrets in an encrypted vault there; usage export, crash reports, and update checks are all off by default, as `anything2mcp config show` says.

**Am I allowed to use it on any software?** It is a tool for software you are entitled to use. A system's terms, the law, or your organization's policy may restrict automating it; check before using it on real work. See [Use it responsibly](#status-and-limits).

**Why Rust?** One program with nothing else to install, the same behaviour on Windows, macOS, and Linux, and a run path with no garbage collector or interpreter between the ledger and the system.

## Why you can trust it

A tool that acts in your software has to earn trust with evidence, not adjectives. This is what stands behind the claims above. The numbers were counted from this repository on 1 December 2026.

**Every change is tested on three operating systems.** A change merges only when the build, the lints, and the tests pass on Windows, macOS, and Linux ([CI](.github/workflows/ci.yml)). The suite holds 3,142 Rust tests. On Linux, the approval prompt is tested against a real polkit.

**A write is proven by the system that stored it.** The tests never prove a write through Anything2MCP's own read path; they ask the test system what it stored. Ten purpose-built test systems in [`targets/`](targets/) each imitate what makes one kind of system hard to drive, such as a confirmation that is lost after the data was saved, as the [test application plan](docs/plan/test-application.md) describes.

**The safety rules of the ledger are each a test.** The ledger that records every write has nine rules: intent is stored before action, nothing is "verified" without a matching read-back, an approval is bound to the exact change, and so on. Each is a test in [`rules.rs`](crates/a2m-ledger/tests/rules.rs), and a change that breaks one cannot merge.

**Faults are injected on purpose.** Tests cut the connection after a write was sent, end the session between the approval and the write, make an approval stale, block the surface during the read-back, and send input the tool does not declare ([`faults.rs`](crates/anything2mcp/tests/faults.rs)). Another kills the program at a randomly chosen point during an approved write, 16 times on each run, and resumes it later; every time, the test system holds the write exactly once ([`random_kill.rs`](crates/anything2mcp/tests/random_kill.rs)).

**It has been run against real software.** Field tests run the product, through a harness of the project's own, against existing software that the project runs itself. Eleven have run on Linux: against widely used open-source software of eight kinds (an HTTP service, a database server, a command-line program, an existing MCP server, a message broker, a device's protocol, a desktop application, and two web applications with a sign-in), against a folder of office documents with invented data, and against the built-in test application in a browser with its sandbox on. Five made an approved write, and each write was confirmed in the system's own store; in one, the answer to the write was cut, and the write was reconciled without being sent twice. They produced 65 numbered findings, each traced to where it went ([field test results](docs/reviews/field-tests.md)). The software is described by kind and never named, by the project's rule.

**A person checked it on Windows.** On a clean Windows 11 laptop, from the tester kit, reads were published and a write made, each approved through Windows Hello, and cancelled prompts published and wrote nothing. The first published read took 6 minutes 15 seconds by hand, and 10 minutes 24 seconds for an agent working only from the product's own help, of which about 1 minute 10 seconds was the agent's own work ([field test 12](docs/reviews/field-tests.md#field-test-12-the-windows-check-on-the-owners-laptop-2026-12-01)). The check found seven faults: five are closed, among them a missing runtime library that would have stopped every new Windows user, and two are open.

**The design is written down, with its reasons.** Every design choice is a [decision record](docs/decisions/README.md), with the alternatives it weighed; there are 507, superseded rather than rewritten. Outside facts come from 38 [research notes](docs/research/README.md), each marked with how far it can be trusted. The design's bets are kept in a [register of 54 hypotheses](docs/hypotheses/README.md), each with the alternative and the test that would settle it: 2 have been supported, 2 refuted, 1 changed the design, 9 have been tested in part, and 40 are still open. The design has been through 13 [review rounds](docs/reviews/README.md), each through one lens, such as security, faults and manipulation, and the first-time user.

**Security is designed in, not added.** The [security model](docs/spec/5-security/501-security-model.md) assumes callers, content, and files can all be hostile, and answers 13 named threats. A further section covers [an agent manipulated by what it read](docs/spec/5-security/502-defending-against-a-manipulated-agent.md): no input can change where a request goes or which file is read. Releases are built and published by one workflow with short-lived credentials and no stored token, and every file it publishes carries signed build provenance; `cargo-deny` holds every dependency to a closed list of permissive licences and checks it against the RustSec advisories on every change.

**By design:**

- **Deterministic at run time.** No model runs when a tool is called. When the software changes, a tool stops with a named reason instead of improvising.
- **Operates openly.** The browser runs with its own profile, never your everyday one. It does not click by pixel, read screenshots, spoof a client, or get past a sign-in, a licence check, or bot protection; a block is a clear stop.
- **Safe by default.** An empty settings file is the safe single-user setup, and project settings can only make things stricter.
- **One binary.** A Rust core, delivered by pip, by npm, or as a download.

## Status and limits

Version 0.1.0 is the first release: the single-machine setup, the full build-and-run loop, and six kinds of systems.

- **Linux:** fully supported and tested, including the approval prompt.
- **Windows:** supported. Checked by hand on a clean Windows 11 machine, including approvals through Windows Hello. Known issue: the Windows Hello prompt can open behind other windows; look for it on the taskbar.
- **macOS:** built and tested in CI on every change, but not yet run by a person on a real Mac.

What is not there yet:

- **Writes are drafted by your agent.** The scout drafts reads only, and a drafted write cannot yet be tried before it is published: it first runs when you approve a call, with the same recording and read-back as every write.
- **One machine.** A shared server reached from other devices is the next release.
- **Previews.** Streams, devices, desktop applications, watches, and the Python and Node clients are included as previews.
- **No business system yet.** Writes have been tested against the built-in test systems and against open-source software the project runs itself, never against a real business application. Real-world reports are welcome.

The [scope](SCOPE.md) lists what it does and does not do, and why; the [roadmap](docs/plan/roadmap.md) tracks every piece still to come.

**Use it responsibly.** Anything2MCP works through access you already have. Wrapping a system you do not own may be restricted by its terms, by law, or by your organization's policy; get the owner's agreement before using it on real work. It will not help you get past a protection.

## Standards and prior work

Anything2MCP builds on open standards and established practice rather than inventing its own; these are the ones it follows or extends today.

- [Model Context Protocol](https://modelcontextprotocol.io/specification/2025-11-25): the protocol the engine serves its tools over, revisions [2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25) and [2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28).
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification): the message format MCP carries.
- [JSON Schema 2020-12](https://json-schema.org/draft/2020-12): tool input and output schemas, and the agent package schemas.
- [OpenAPI 3.1](https://spec.openapis.org/oas/v3.1.0): the description of the generated REST routes, from which the thin clients are generated; also read from a system's own description by the scout.
- [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html) and [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/): versions and the changelog.
- [Architecture Decision Records](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions): every design choice is a numbered record in docs/decisions, superseded rather than rewritten.
- [SLSA build provenance](https://slsa.dev/spec/v1.0/provenance) through [GitHub artifact attestations](https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations/using-artifact-attestations-to-establish-provenance-for-builds), signed with [Sigstore](https://www.sigstore.dev/): every release file is attested.
- [PyPI Trusted Publishing](https://docs.pypi.org/trusted-publishers/) and [npm trusted publishing](https://docs.npmjs.com/trusted-publishers) with [provenance](https://docs.npmjs.com/generating-provenance-statements): releases use short-lived OIDC credentials and no stored tokens.
- [cargo-deny](https://embarkstudios.github.io/cargo-deny/) with the [RustSec Advisory Database](https://rustsec.org/): a closed licence allow-list and advisory checks in CI.
- [PEP 621](https://peps.python.org/pep-0621/) and [PEP 517](https://peps.python.org/pep-0517/) with [maturin](https://www.maturin.rs/): the pip package.
- [Contributor Covenant 2.1](https://www.contributor-covenant.org/version/2/1/code_of_conduct/), [EditorConfig](https://editorconfig.org/), [AGENTS.md](https://agents.md/), [Agent Skills](https://agentskills.io/specification), [Agent Plugins 1.0](https://github.com/agentplugins/agent-plugins-spec), and the [Claude Code plugin format](https://code.claude.com/docs/en/plugins-reference).
- Reverse engineering for interoperability, as framed by [EU Directive 2009/24/EC, Article 6](https://eur-lex.europa.eu/eli/dir/2009/24) and [17 U.S.C. §1201(f)](https://www.law.cornell.edu/uscode/text/17/1201); see [discovery by observation](docs/spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md).

Prior work the design learned from:

- [REA (Reverse Engineer Anything)](https://github.com/morluto/rea), an MIT-licensed command-line tool and MCP server for understanding software without its source. The project studied it from source, at one commit, for its method of controlling outside programs and laying tools over existing software, and much of that method is in the design, credited where it is used: declared capability kept apart from observed availability, every failure saying whether the request ran, findings that state their level and their source, and more ([the study](docs/research/16-rea-methods.md), [the design record](docs/decisions/0053-rea-is-studied-for-method-and-used-only-as-an-optional-provider.md)). None of its code is here, and nothing depends on it. A person can map it through the MCP pack as a read-only discovery source, like any reverse-engineering MCP server. Where the two differ on purpose, Anything2MCP enforces each tool's declared effects and verifies every write.
- The [prior art](docs/spec/7-project/701-prior-art.md) section surveys what other products and projects do, and what this design takes from them or refuses.

## Documentation

| You want to | Read |
| --- | --- |
| Get started, connect your agent, and stay safe | [The guide](docs/guide/README.md) |
| See a full session | [The walkthrough](docs/reference/walkthrough.md) |
| Understand the design | [Summary](docs/spec/1-product/101-summary.md) and [what it works with](docs/spec/1-product/106-what-it-latches-onto.md) |
| See the scope, both sides | [SCOPE.md](SCOPE.md) |
| Configure it | [Configuration](docs/spec/2-kernel/226-configuration.md) |
| Read the whole design | [The specification](docs/spec/README.md), [decision records](docs/decisions/README.md), and [the architecture](docs/architecture/README.md) |
| See what is planned | [The roadmap](docs/plan/roadmap.md) |
| Contribute | [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) |

## Building from source

You need the Rust toolchain named in `rust-toolchain.toml`, and Python 3.11 or newer for the documentation audit.

```text
cargo build --workspace
cargo test --workspace
python3 tools/docs_audit.py
```

The web tests need Chrome, Edge, or Chromium; `A2M_TEST_BROWSER` names one by its full path. Tests that need PostgreSQL, NATS, or a desktop session are skipped unless the environment asks for them (`A2M_TEST_POSTGRES`, `A2M_TEST_NATS`, `A2M_REQUIRE_DESKTOP=1`). A build can leave packs out: `cargo build -p anything2mcp --no-default-features --features tls,pack-http,pack-data`.

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) explains how the project works. Please report vulnerabilities privately, as [SECURITY.md](SECURITY.md) describes, and follow the [code of conduct](CODE_OF_CONDUCT.md).

## License

MIT. See [LICENSE](LICENSE).
