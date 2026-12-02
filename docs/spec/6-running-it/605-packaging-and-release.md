# 605. Packaging and release

What is in the repository, in which languages, under which names, how it is packaged for each install route, how a release is produced and updated, and what the product never does unasked. Every install route delivers the same Rust binary. The pip and npm packages add a thin client on top; none of them contains engine logic. [RELEASING.md](../../../RELEASING.md) has the steps of a release, and [publishing setup](../../plan/publishing-setup.md) records where each package name stands today. Built today: the wheel, the npm packages, the standalone archives, and the release page's set of files are built and checked in CI; nothing is published.

## The repository

One Cargo workspace holds the whole system. The engine is a set of small Rust crates behind one binary. Rust is the default for everything; another language is used where it clearly fits better.

```text
anything2mcp/
  Cargo.toml              # workspace
  crates/
    # The kernel: the same whatever kind of system is integrated.
    a2m-core/             # shared types: targets, operations, bindings, effects, failure classes
    a2m-files/            # schemas, loader, linter, compiled target compiler
    a2m-expr/             # CEL evaluation; host functions for units, numbers, dates
    a2m-vault/            # envelope encryption, key-store back ends, redactor
    a2m-logs/        # traces, metrics, OpenTelemetry export
    a2m-netstate/         # this machine's own network state, read from the system; sends nothing
    a2m-ledger/           # run store, ledger, reconcile, audit chain (SQLite, Postgres)
    a2m-policy/           # grants, effect classes, approvals, limits
    a2m-auth/             # auth providers, auth discovery, session keeper
    a2m-sources/          # xlsx, csv, json readers; template fingerprints; mappings
    a2m-provider/         # the provider contract: manifests, the registry, the supervisor, the plug-in host
    a2m-engine/           # engine loop, mode selection, read-back, normalization
    a2m-sched/            # queues, record locks, quotas, runner dispatch
    a2m-actions/          # the action registry: one definition per authoring and admin action
    a2m-local/            # local channel: socket and named pipe, peer check, engine lifecycle
    a2m-mcp/              # MCP server: stdio, Streamable HTTP, toolsets, authoring tools
    a2m-api/              # REST API, OpenAPI generation, webhooks
    a2m-runner/           # runner role and the control-plane link
    # The packs: each knows one kind of system.
    a2m-pack-web-browser/ # web pack base: DevTools-protocol engine: locate, act, wait, network; platform profiles
    a2m-pack-web-ui/      # web pack: ui, page_http, and site_tools drivers; widget drivers; sign-in in a browser
    a2m-pack-web-probe/   # web pack: capability probe, traffic capture, endpoint inference
    a2m-pack-http/        # HTTP pack: http and api drivers; OpenAPI, GraphQL, OData import
    a2m-pack-mcp/         # MCP pack: pass-through to an upstream MCP server, through a mapping file
    a2m-pack-desktop/     # desktop pack: Windows UI Automation, macOS Accessibility, Linux AT-SPI
    a2m-pack-command/      # the command pack: the cli driver over declared programs, run by the supervisor
    a2m-pack-data/         # the data pack: the sql driver; reads and keyed writes; the catalog as discoverer
    a2m-pack-file/         # the file pack: the file driver; named places in files under declared roots
    a2m-pack-stream/       # the stream pack: the stream driver; bounded reads and keyed publishes
    a2m-pack-device/       # the device pack: the device driver; points over a link, ranges enforced first
    # The product: wires the packs into the kernel.
    anything2mcp/         # the `anything2mcp` and `a2m` commands and the embeddable library facade
  bindings/
    python/               # pip package `anything2mcp`: ships the binary and a thin pure-Python SDK
    npm/                  # npm package `anything2mcp`: launcher, its TypeScript client, and platform packages
  web/console/            # admin console, approval page, sign-in page (TypeScript)
  plugins/                # plug-in protocol and examples
  targets/                # the imaginary `example` target; the built-in test application in example-app/
  bench/                  # performance suite and budgets
  docs/                   # the design, the architecture, the decisions, the research, the plan
  tools/                  # the documentation audit and its self-test
    a2m-copy-test-harness/    # at tools/copy-test-harness/: the product's own `serve` with the copy test prompt; test equipment, never packaged (decision 0310)
  xtask/                  # build, release, and code-generation tasks
```

Which crates may depend on which is set by the layering table in the [technical reference](../../reference/technical-reference.md#crate-layering), and the audit enforces it. The reasoning behind each layer, and which crate defines, implements, and joins every interface, is in the [architecture](../../architecture/README.md). The split into a kernel and packs is [section 202](../2-kernel/202-kernel-and-packs.md). Kernel crates are named `a2m-*`, pack crates `a2m-pack-<pack>` or `a2m-pack-<pack>-<part>`, and only the product crate names a pack.

The folders that are not crates (`targets/`, `bindings/`, `web/console/`, `plugins/`, `bench/`, `xtask/`, `tools/`) are described, with what each may know and when it is built, in [the parts that are not crates](../../architecture/other-parts.md). `docs/` holds the specification, the architecture with one design per crate, the decision records, the research, the hypotheses, the plan, and the journal.

**Building blocks.** The MCP SDK and the desktop library below were checked in a research round; the other choices come from general knowledge of the Rust ecosystem, and each is confirmed, with its licence on the closed list in `deny.toml`, before it is depended on.

| Need | Choice | Note |
| --- | --- | --- |
| Async runtime, HTTP server and client | Tokio, Axum, Hyper with rustls | Standard, fast, no OpenSSL dependency |
| MCP protocol | Own protocol layer, in `a2m-mcp` | The official Rust SDK, `rmcp`, was built on first and left: its tree holds a crate declared unmaintained ([decision 0130](../../decisions/0130-the-mcp-protocol-layer-is-our-own-because-the-sdk-brings-an-unmaintained-crate.md)) |
| Browser | Own DevTools-protocol engine, in the web pack | It stands on a protocol client of our own, over the debugging pipe. Package 0.4 weighed chromiumoxide and Rustwright as a base and chose this ([decision 0070](../../decisions/0070-the-browser-engine-stands-on-its-own-client-over-the-debugging-pipe.md)) |
| Desktop accessibility | [xa11y](https://docs.rs/crate/xa11y/0.3.0) or per-platform crates | xa11y offers one API over UI Automation, AXUIElement, and AT-SPI2, under MIT; package 8.1 decides |
| Storage | SQLite for one machine, Postgres for servers | One schema, two back ends |
| Expressions | A typed subset of CEL, on the engine's own parser and evaluator ([decision 0072](../../decisions/0072-expressions-are-a-cel-subset-on-the-engines-own-parser-and-evaluator.md)) | Pre-compiled at publish |
| Spreadsheets, decimals | A pure-Rust xlsx reader; a decimal arithmetic crate | Exact comparison needs decimals, never floats |
| Key store | A cross-platform keyring crate over DPAPI, Keychain, and Secret Service | Outside secret managers on servers |
| OAuth and OpenID Connect | Standards-based crates; no official MSAL for Rust exists | Broker sign-in handled on user devices |
| Logs and traces | OpenTelemetry | Traces and metrics in one format |

## Languages: Rust first, others where they fit

Rust is the default ([decision 0002](../../decisions/0002-rust-first-other-languages-where-they-fit.md)). Anything on the path of a run is Rust: the control plane, runners, drivers, the ledger, policy, and the vault. Another language is used where it is clearly the better tool.

| Where | Language | Why |
| --- | --- | --- |
| Admin, approval, and sign-in pages | TypeScript | Runs in a browser |
| Scripts the web pack evaluates inside a target page | JavaScript, kept small and tested | The page only runs JavaScript |
| Clients and install wrappers | Python, TypeScript, and others as callers need | Meets callers in their own language |
| In-process bindings for embedding (deferred) | Python, Node | Lets other software load the engine directly; not in the first release |
| Installers and service setup | Shell, PowerShell | Native to each operating system |
| Database migrations | SQL | Native to the stores |
| Plug-ins and provider packages | Any language | They are separate, supervised processes |
| Optional Firefox and WebKit support | TypeScript, as a Playwright sidecar plug-in | Reuses a mature engine |

A language not listed here may be added when it clearly fits better than Rust for a part that is off the run path; the choice gets a decision record.

**Plug-ins.** New drivers, auth providers, source readers, and discoverers can come from separate processes that speak a small documented protocol over standard input and output, so they can be written in any language. Each declares its capabilities in its manifest, is started and stopped by the supervisor, and never receives raw vault access. Unsigned plug-ins are off by default ([section 203](../2-kernel/203-the-provider-contract.md), [section 204](../2-kernel/204-supervising-subsystems.md)).

**Licence.** MIT, for the code, the documents, and every package built from it ([decision 0057](../../decisions/0057-the-licence-is-mit.md)). Releases built for people to install carry the licence texts of what they contain: `THIRD-PARTY-NOTICES.txt`, written from `Cargo.lock` by `tools/notices.py` and held to it in CI, is in every wheel, npm platform package, and archive ([decision 0464](../../decisions/0464-the-release-carries-archives-a-notices-file-and-attested-provenance-and-a-check-holds-the-workflow-to-every-piece.md)).

## Names

One name on every route ([decision 0056](../../decisions/0056-one-name-everywhere-anything2mcp.md)).

| Thing | Name |
| --- | --- |
| Product and repository | Anything2MCP, at `MHughesDev/anything2mcp` |
| Command | `anything2mcp`, with `a2m` as a short name for the same program. Documents use the full name |
| Python package and import | `anything2mcp` |
| Crate | `anything2mcp`, the binary and the library facade, on crates.io from 0.1.1 with the 28 `a2m-*` crates it is built from ([decision 0529](../../decisions/0529-the-program-is-published-to-crates-io-as-29-crates.md)) |
| Kernel and pack crates | `a2m-*` and `a2m-pack-*` |
| npm package | `anything2mcp` |
| Built-in tool prefix | `a2m_` |
| Project file and working folder | `anything2mcp.toml` and `.anything2mcp/` |
| Environment variables | `A2M_` and a name, such as `A2M_HOME` |
| Container image | `anything2mcp` under the repository's registry namespace |

`a2m` is never a package name: it belongs to other projects on two registries. There are no alias packages under earlier names; the placeholders that exist under them stay where they are, and [publishing setup](../../plan/publishing-setup.md) says what to do with each.

**A name is held only by a published release.** A registry account, or a publisher configured in advance, reserves nothing. On the date publishing setup records, neither of the two names was held: PyPI waits for the first run of the release workflow, and npm needs one first publish from the owner's account. The product is installed through pip and npm, and from 0.1.1 also with `cargo install anything2mcp` from crates.io ([decision 0529](../../decisions/0529-the-program-is-published-to-crates-io-as-29-crates.md), which supersedes point 16 of [decision 0242](../../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)). The first version is 0.1.0, published when the first hour works from a published package ([decision 0242](../../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)). Until a row there says held, the name can be lost.

**One binary is shipped.** `a2m` is a link to it, or the smallest launcher a route supports, on each install route ([decision 0063](../../decisions/0063-the-kernels-interfaces-as-the-crate-designs-settle-them.md)). The workspace builds two small binary targets from one module for convenience; the package build is where the link replaces the second target, because two shipped copies would count twice against the size target. The output names the product whatever name started it, and a test runs both names with the same arguments and compares. On pip, `a2m` is a script of a few lines beside the binary that replaces itself with it, about 11 ms over the binary on Linux, and on Windows an `a2m.cmd` beside it that runs the program with every argument ([decision 0156](../../decisions/0156-the-clients-are-generated-from-the-served-document-and-reach-windows-by-the-pipe.md)); on npm both names are one launcher, about 43 ms, over the 30 ms budget for starting a command ([research note 21](../../research/21-wheel-and-npm-packaging.md), [decision 0135](../../decisions/0135-the-wheel-carries-the-binary-and-a-thin-client-and-npm-uses-platform-packages.md)). Other routes are hypothesis H-39; `a2m.cmd` is written and has not yet run on Windows.

## What is shipped

Four layers, from what every install has to what is never bundled.

| Layer | What it carries | How it arrives |
| --- | --- | --- |
| The base | One Rust binary with every first-party pack compiled in and switched off until enabled; a thin client | Any install route below |
| What a pack needs from outside | A browser for the web pack; a database client library where one is not built in | Used where already installed. Fetched only by an explicit install action, such as `browser.install`, never during a run |
| Provider packages | Plug-ins published by this project or anyone else | A pip package of their own, found through a Python entry point; or an extra, `anything2mcp[name]`, that names one |
| Required programs | Outside programs a provider drives, such as an analysis engine or its runtime | Never bundled. Detected, identified by digest, and reported when missing or unknown (`component.list`) |

**Why first-party packs are compiled in.**

- The browser is not bundled, so the binary stays small. The target is a wheel under 25 MB with every first-party pack; hypothesis H-28 measures it.
- One binary is one version, one audit, and one thing to sign.
- A pack that is switched off is never registered, so it costs nothing at run time and cannot be reached.
- Nobody meets a missing-piece error for a common case.

What is heavy, rare, or under a licence that should not be forced on everyone stays outside as a provider package.

**The browser.** By default the web pack uses the Chrome or Edge already installed, with a data directory the engine owns, so an install on a laptop downloads nothing. Servers pin an exact Chromium with `browser.install` for reproducibility.

### Enabling a pack or provider

A pack or provider is in one of four states, and `provider.list` shows which.

| State | Meaning | To move on |
| --- | --- | --- |
| Not installed | The runtime does not have it | Install its package |
| Installed, off | Present and unreachable | Enable it in settings (`provider.enable`). On one machine, enabling a provider that starts processes or reaches the network is a protected setting |
| On, not ready | Enabled, but something it needs is missing | The listing names the missing thing and how to get it |
| Ready | Its health check passes | Nothing |

`doctor.run` checks every enabled provider and prints a fix for each problem, as it does for the browser and the key store.

### Provider packages and Python

A provider package may be written in any language. Python is the first language with a small kit for writing one, because that is what most people integrating a system reach for.

- The package declares an entry point in the group `anything2mcp.providers`. The entry's name is the provider's name, and its value is the dotted name of a package of the provider's own that holds the manifest, which in turn names the command that starts it ([decision 0314](../../decisions/0314-a-provider-package-is-found-by-reading-its-entry-and-no-package-code-runs.md)). The entry is read as text and never loaded: the search starts no Python, imports no package, and says where it looked.
- The runtime starts it as a separate process through the supervisor and speaks the plug-in protocol to it. No Python runs inside the engine, and no engine logic runs in Python.
- A provider installed with pip is listed as present and not enabled until a person enables it.
- Rule six is unchanged: everything on the path of a run is Rust, except a plug-in, which is a declared, supervised process.

## Packages for agents

A person most often installs the product into the agent they already use ([decision 0496](../../decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md), point 6; [decision 0498](../../decisions/0498-one-binary-and-pip-and-npm-are-launchers-of-it.md)). Beside the binary the project ships, generated from one source of skills, `agent/skills/`, and one MCP entry:

- **A Claude Code plugin**, with its marketplace file `.claude-plugin/marketplace.json` at the repository's root, and the plugin under `agent/claude-code/`.
- **An Agent Plugins 1.0 package** under `agent/agent-plugin/`, for the clients that read that format.
- **Later, an `.mcpb` bundle** for a desktop chat client (roadmap row AF10).

The MCP entry in each starts `npx -y anything2mcp stdio`, with `uvx anything2mcp stdio` as the alternative; until the packages are published, it names a local binary. The packages carry no engine logic: the skills are build-time help for the agent, and every guarantee stays in the engine. A generator in `tools/` writes both from the one source, and CI fails when what it would write differs from what is committed, or when a manifest does not match its schema.

The install paths, in the order the README gives them: the agent plugin; then `npx` or `uvx`; then a manual download of the binary from a release; then, for a person with Rust, `cargo install anything2mcp` or `cargo binstall anything2mcp --bin anything2mcp` from 0.1.1.

## Choosing what is on

The wheel, the npm packages, the archives, and the agent plugins carry the full build, every pack on ([decision 0509](../../decisions/0509-packs-and-doors-are-modules-a-person-switches-on-and-the-agent-plugin-is-the-full-package.md)). A person switches packs, doors, and toolsets off in settings; a build from source can leave packs out by feature (`--no-default-features --features tls,pack-http,pack-data`): the features are `pack-web`, `pack-http`, `pack-mcp`, `pack-command`, `pack-data`, `pack-file`, `pack-stream`, `pack-device`, and `pack-desktop`, `full` is all of them, and the default is `tls` and `full`, so a build without TLS is `--no-default-features --features full`. A target or a setting that needs a missing pack is refused as `pack_not_built` ([decision 0511](../../decisions/0511-a-missing-pack-is-refused-as-pack-not-built-and-the-doors-become-features-with-a-network-door.md)). The doors become features when a network door exists. CI builds and tests the product with no pack and with each pack alone. An `anything2mcp-lite` build and client-only packages are roadmap rows, held. The thin clients' typed methods are generated only for the five actions in `bindings/surface.json`; every other action is reached with `call(action, input)`. The package pages open with a part generated from the README by `tools/package_pages.py`. Every version a package names comes from the workspace's one version, and `tools/versions.py --check` holds the wheel, the npm packages, both plugin manifests, the marketplace's entry, and any pin under `agent/` together ([decision 0508](../../decisions/0508-every-door-gets-every-change-and-the-agent-plugin-serves-one-combined-toolset.md)).

## The pip package

The way in is `pip install anything2mcp`.

- **Contents.** One wheel per platform holding the compiled binary and a pure-Python package named `anything2mcp`. The build tool, maturin, supports this directly: its `bin` mode packages a Rust binary into a wheel as a script that lands on the user's path ([maturin](https://maturin.rs/bindings)).
- **No Rust needed to install.** Wheels are prebuilt for Windows, macOS, and Linux on x64 and ARM, including Linux distributions that use musl. A source distribution is published as the fallback and does need a Rust toolchain.
- **One wheel per platform, not per Python version.** The Python part is pure Python, so the wheel does not depend on the interpreter's version.
- **The browser is not included,** as above.
- **What it gives.** The `anything2mcp` command, the engine it starts, and `import anything2mcp`.
- **Today.** `bindings/python/` builds the wheel with maturin 1.16.0 in its `bin` mode: the binary, the script `a2m` and the file `a2m.cmd`, and the package with a client that sends one action and returns the engine's answer, with one typed method per action generated from the OpenAPI document the engine serves ([decision 0156](../../decisions/0156-the-clients-are-generated-from-the-served-document-and-reach-windows-by-the-pipe.md), [decision 0135](../../decisions/0135-the-wheel-carries-the-binary-and-a-thin-client-and-npm-uses-platform-packages.md)). It is proven on Linux x86-64 only. The placeholder of [decision 0046](../../decisions/0046-the-pip-name-is-held-by-a-placeholder-published-on-a-version-tag.md) is no longer in the tree.

## The clients

In the first release the clients are preview, and their documented surface is cut to searching, calling, getting a run, resuming, and cancelling ([decision 0495](../../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md), group 2). What else they generate stays, and is not documented as promised. Generated SDKs beyond these thin clients are held.

A client is a thin, typed client of the engine, generated and not written. It contains no engine logic, no platform-specific code, no branch on what a result means, and no credential.

```python
import anything2mcp

client = anything2mcp.connect()                       # local engine, started on demand
order = client.call("example_order_get", order_id="A-100")

run = client.run("example_order_sheet_enter", source="sheet.xlsx", order_id="A-100")
run.wait()                                       # returns when done or when a person is needed
print(run.status, run.summary)

remote = anything2mcp.connect("https://mcp.example.com", toolset="orders")   # a company server
```

- **Two transports.** Local: the client speaks HTTP over the local channel itself, after checking that the channel belongs to the user ([section 222](../2-kernel/222-front-doors-and-the-local-engine.md), [decision 0135](../../decisions/0135-the-wheel-carries-the-binary-and-a-thin-client-and-npm-uses-platform-packages.md)); the Python client does so on macOS and Linux, and on Windows by the named pipe, checking that the pipe's server runs as the user; the Node client does so on macOS and Linux, and on Windows, where Node's standard library cannot make that check, through the program's `anything2mcp channel` command, which opens the pipe after the same check every command makes and carries the client's bytes without reading them ([decision 0156](../../decisions/0156-the-clients-are-generated-from-the-served-document-and-reach-windows-by-the-pipe.md), [decision 0466](../../decisions/0466-the-node-client-on-windows-reaches-the-engine-through-the-channel-command.md)). Remote: HTTPS to a server's REST interface, with OAuth or an API key.
- **The same calls either way.** Code written against a laptop's engine runs unchanged against a company server.
- **Generated.** Models and methods come from the action registry, through a action catalog, and from the OpenAPI document, so a client cannot drift from the engine. CI fails when a generated file differs from what the generator produces.
- **Synchronous and asynchronous clients,** with few or no third-party dependencies.
- **Compatibility.** A client states the engine interface version it needs and gives a clear error on a mismatch.

**No in-process bindings** ([decision 0025](../../decisions/0025-pip-and-npm-packages-ship-the-binary-with-a-thin-sdk-no-in-process-bindings-yet.md); held with no target release by [decision 0495](../../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)). Loading the engine inside the Python process would mean shipping it a second time as a native library; maturin's own guidance notes that shipping a binary and a library together doubles the wheel. A host that needs the engine in its own process uses the Rust crate's library facade. A separate bindings package can be added later if a real need appears.

## The npm package

- **Layout.** A small launcher package, `anything2mcp`, plus one package per platform that holds only the binary. The launcher lists the platform packages as optional dependencies, and each platform package declares its operating system and processor, so the package manager installs only the one that fits. This is the established pattern for native tools on npm ([Sentry's guide](https://blog.sentry.io/publishing-binaries-on-npm/)).
- **No install script.** Many organizations disable install scripts. If the platform package is missing, for example because optional dependencies were skipped, the launcher explains the fix instead of downloading anything.
- **What it gives.** The `anything2mcp` command and a TypeScript client with the same shape as the Python one.
- **Today.** `bindings/npm/` holds the launcher, the template of the eight platform packages `@anything2mcp/<os>-<cpu>[-musl]`, and a script that assembles one from a built binary. Installing from a local registry was proven on Linux normally, with install scripts disabled, and with optional dependencies left out ([research note 21](../../research/21-wheel-and-npm-packaging.md)). The TypeScript client is in the launcher package, in `anything2mcp/client/`: no dependency, plain `.js` beside plain `.d.ts`, with the same typed methods generated from the same document ([decision 0156](../../decisions/0156-the-clients-are-generated-from-the-served-document-and-reach-windows-by-the-pipe.md)).

## The Rust crate

- From 0.1.1 the program is on crates.io, and `cargo install anything2mcp` builds it from there, with every pack and HTTPS, as `cargo build` does ([decision 0529](../../decisions/0529-the-program-is-published-to-crates-io-as-29-crates.md)). A crate there may depend only on crates there, so the 28 `a2m-*` and `a2m-pack-*` crates the program is built from are published with it: 29 crates, each with `publish = true`; the test stands, the benchmarks, the tools, and any crate the program is not built from keep `publish = false`, and `tools/release_files.py crates` holds the set to the program's own. They name one another through `[workspace.dependencies]`, each with its path and the workspace's version. A published crate carries its own folder alone, so a file one embeds is kept in its folder.
- On Windows, a program built by `cargo install` links the C runtime dynamically: the repository's `.cargo/config.toml`, which links it statically for every other route ([decision 0517](../../decisions/0517-windows-builds-link-the-c-runtime-statically.md)), does not travel with a published crate.
- `cargo binstall anything2mcp --bin anything2mcp` takes the standalone archive of the machine's target from the release page instead of compiling, from the crate's `[package.metadata.binstall]`. Without `--bin`, cargo-binstall finds no `a2m` program in the archive (it is a link, or on Windows a `.cmd` script, and binstall takes regular files only) and builds from source.
- No embedded-library product is offered ([decision 0498](../../decisions/0498-one-binary-and-pip-and-npm-are-launchers-of-it.md)): the product crate keeps its library facade for the workspace's own tests and tools, and the 28 crates on crates.io are the program's parts, with no promise of a stable library interface.
- All crates share one version number.

## Standalone installs

- A shell installer for macOS and Linux, and a PowerShell installer for Windows.
- Homebrew and winget entries, and a Windows installer that can register the Workstation service.
- A container image for servers.
- An offline bundle for networks with no internet access: the binary, the wheels, and a pinned browser.

Every route delivers one self-contained binary per platform: Windows, macOS, and Linux, on x64 and ARM. The `dist` tool, formerly cargo-dist, generates most of these from a tagged release ([dist](https://docs.rs/crate/cargo-dist/latest)); it is not adopted, because it builds its own binaries beside the wheels' ([decision 0464](../../decisions/0464-the-release-carries-archives-a-notices-file-and-attested-provenance-and-a-check-holds-the-workflow-to-every-piece.md)). **Today** the release page carries a standalone archive per target, a `.tar.gz` for Linux and macOS and a `.zip` for Windows, holding the binary taken from that target's wheel, `a2m`, `LICENSE`, and the notices file; the installers, Homebrew, winget, the container image, and the offline bundle are not built. On Linux this build has no operating-system key store, and the vault's root key comes from the passphrase route ([decision 0123](../../decisions/0123-the-linux-secret-service-back-end-is-left-out-until-its-store-crate-is-maintained.md)), which is the default there, so a first run needs no settings file ([decision 0220](../../decisions/0220-a-first-run-on-linux-needs-no-administrators-file.md)).

## Versions

- **One number.** The binary, every crate, the pip package, and the npm packages carry the same version. It is set in `Cargo.toml` under `[workspace.package]` and in `bindings/python/pyproject.toml`, and the audit refuses a difference.
- **Semantic Versioning.** A patch fixes, a minor adds, a major may break. Before 1.0, a minor version may break, and the changelog says so each time.
- **What counts as breaking:** a target file that used to compile and no longer does; a tool, command, route, or client method removed or renamed; a failure code changed; a default that makes the product less safe. A change in how a run is carried out is not breaking if the result and the evidence are the same.
- **Interfaces version separately.** The REST and local interfaces are `v1`; target files carry a schema version; the MCP revisions served are listed in settings. A release can change the product version without changing any of these. A tool's own schemas are versioned as its contract ([section 604](604-management-and-operations.md)).
- **What a release published is kept.** Before a version is tagged, its API description, failure codes, vocabularies, settings keys, and a compiled target of the `example` target are written into `contracts/<version>/` and never changed; every later build is checked against every kept release, and a break passes only where the next release lists it with its record. An action with no handler gets no client method, so its inputs are not promised before it is built ([decision 0437](../../decisions/0437-what-a-release-publishes-is-kept-and-every-later-build-is-checked-against-it.md); package YL4 built: `tools/contracts.py` writes a folder and checks every build against each kept one, and no release is kept yet; package YL5 built: every route of an action with no handler says `x-sdk: false`, and neither client has its method).
- **Mixed versions on one machine.** A newer client asks an older engine to finish and restart ([section 222](../2-kernel/222-front-doors-and-the-local-engine.md)).

## The release pipeline

Publishing cannot be undone. A published version can be yanked, and never replaced.

1. A version tag starts the pipeline, on a commit that is on `main`. So does a manual start of the release workflow on `main` that names the version to publish; started with no version, it builds and checks everything and publishes nothing, which is how a release is rehearsed. Either way the workflow refuses a version that is not the package's own, a commit that is not on `main`, or a commit on which CI did not pass: its `decide` job asks GitHub, with `actions: read` held by that job alone, how the newest run of `CI` on `main` for that very commit ended, and publishes only after `success` (a rehearsal says what it would have refused).
2. Build the binary for every platform; run the full test and benchmark suites on each.
3. Build wheels, npm packages, installers, and the container image from those same binaries. Nothing is recompiled per package.
4. Sign every artifact, and attach a software bill of materials and build provenance. Builds are reproducible, and dependencies are audited in CI.
5. Publish only after everything has built and passed: the release page, then PyPI, then npm and crates.io, then the container image, then Homebrew and winget.
6. Publishing to registries uses short-lived credentials issued to that one workflow, `.github/workflows/release.yml`, never stored tokens, wherever the registry supports it. Nobody publishes from their own machine, and an agent never handles a registry token.

A bad release is yanked from each registry, the changelog says why, and a fixed version with a higher number supersedes it. Published versions are never overwritten and never deleted.

**Today.** The workflow builds eight platform wheels and a source distribution with maturin on every pull request that touches the pip package, checks them together with `twine check` (it expects eight wheels and one source distribution), and publishes them only from a tag or a manual start, through one gated job and PyPI's trusted publishing in a GitHub environment named `pypi` ([decision 0135](../../decisions/0135-the-wheel-carries-the-binary-and-a-thin-client-and-npm-uses-platform-packages.md)). The package is the real pre-alpha software and no longer a placeholder. All eight wheels and the source distribution have been built and checked by the workflow on pull requests; it has never published. It also packs the eight npm platform packages, each with the binary taken from its wheel, and the launcher, checks the nine together, writes a list of the Rust dependencies in the binary for each target, and publishes to npm through a second gated job in a GitHub environment named `npm`, with npm's trusted publishing ([decision 0186](../../decisions/0186-the-release-workflow-builds-checks-and-publishes-the-npm-packages.md)). The eight platform packages and the launcher must each be published once by the owner, in an npm organization named `anything2mcp`, before trusted publishing can take over. ([research note 21](../../research/21-wheel-and-npm-packaging.md)). A job packs the 29 crates for crates.io and builds each from its package on every run, and the release page waits for it; when publishing, a third gated job in a GitHub environment named `crates-io` publishes them after PyPI, by crates.io's trusted publishing, with a token the owner stores for the first publish only ([decision 0529](../../decisions/0529-the-program-is-published-to-crates-io-as-29-crates.md)). It also packs a standalone archive per target from the wheel's binary, gathers every file of the release with a CycloneDX bill of materials per target (the one maturin writes into each wheel), the notices file, and `SHA256SUMS`, and checks the set, on pull requests as well. When it publishes, a job in a GitHub environment named `release` attests the build provenance of every file, signed with the run's short-lived credential, and makes the release page, before PyPI and npm ([decision 0464](../../decisions/0464-the-release-carries-archives-a-notices-file-and-attested-provenance-and-a-check-holds-the-workflow-to-every-piece.md)); that job has never run. Not built: a signature checked by `self.update`, reproducible builds proven, the container image, Homebrew, winget, and the installers.

**The repository's keeping.** OpenSSF Scorecard scores how the repository is kept (pinned actions, token permissions, branch protection, review) on each push to `main` and weekly, and publishes the score; it is a finding to act on, never a check a pull request waits for. The workspace's `rust-version` is the toolchain `rust-toolchain.toml` pins, the oldest Rust the product claims to build with, and the documentation audit holds the two together ([decision 0526](../../decisions/0526-supply-chain-and-project-hygiene-scorecard-sbom-msrv-owasp-mapping.md)).

## Updates

- pip, npm, Homebrew, and winget installs are updated by those tools.
- Standalone installs update with `self.update`, which verifies the signature before replacing the binary.
- Signed updates come on stable and beta channels. Checking for them is off by default, and on servers updating is off: a server pins a version and is upgraded deliberately, one part at a time ([section 604](604-management-and-operations.md)).

## Nothing phones home

A tool that holds signed-in sessions to business systems must not talk to anyone unasked ([decision 0040](../../decisions/0040-nothing-leaves-the-machine-unless-switched-on.md)).

- No usage statistics, crash reports, or automatic update checks by default.
- The engine contacts only the targets it is told to use, the organization's identity provider, a control plane it is configured for, and a monitoring endpoint if one is set.
- Update checks and crash reports can be switched on, each separately, and say exactly what they send.
- Listing providers, checking for components, and `doctor.run` make no outside connection. An explicit install action is the only thing that fetches, and it says what it will fetch and from where before it does.
- A test in CI runs the engine with no network configuration and fails if it opens any outside connection.

## Targets and open points

- Wheel size under 25 MB with every first-party pack, and install time under 10 seconds on a normal connection. Both are targets until measured; package F4 measures them for hypothesis H-28.
- Research brief 28 is answered by [research note 21](../../research/21-wheel-and-npm-packaging.md): one `bin` wheel carries the package; eight platform tags; `dist` is not adopted for pip or npm and is weighed again for the standalone installers; npm and crates.io need each name to exist before trusted publishing. Still open: `a2m` from pip on Windows, and the start time of the npm launcher (H-39).
- The shape of an extra that names a provider package. The entry-point group is settled by decision 0314.
- Whether a provider written in Rust, outside this repository, is loaded as a process like any other plug-in. Almost certainly yes: one way in.
- Whether the library facade publishes the `a2m-*` crates. That needs a decision record when embedding needs it.
