# How it works

Anything2MCP splits the work between your agent, which supplies judgment, and an engine on your machine, which supplies guarantees.

```text
   discover          model            verify           publish            run
  ──────────►     ──────────►     ──────────►      ──────────►      ──────────►
  what the        plain files     offline tests    you review       the tools,
  system can      describing      and live         the page and     every write
  do              each tool       trials           approve          read back
```

## The server

Anything2MCP is one MCP server, started by your agent's client as `anything2mcp stdio`. It talks to an engine on your machine, which it starts when needed. The server offers three toolsets:

| Toolset | Holds |
| --- | --- |
| `use` (default) | Your published tools, and the calls around them: search, call, and following a run |
| `build` | The tools for building new tools: wrap a system, read the scout's report, try, lint, and prepare a publish |
| `agent` | Both, with up to 50 published tools listed by name |

Today the tools your agent builds are served by this same server. Serving each wrapped system as an MCP server of its own is the next build.

## Targets

A **target** is one system you have wrapped, such as an order system, kept as a folder of plain YAML files in your project: where it is, how to sign in, the screens or endpoints it has, and the operations that become tools. A target can have several **surfaces**: its web pages, its HTTP API, its command-line program.

## Discover: the scout

When your agent wraps a system, the **scout** identifies what kind of system it is, reads what the system publishes about itself (an OpenAPI description, for example), and looks at it live. It drafts the reads that follow a clear pattern and tries each one. The scout never writes to the system.

Where a system says little about itself, your agent may also learn by watching its traffic or decompiling it, with software you are entitled to use; what it learns is only a draft, tried and approved like any other. The method owes much to [REA (Reverse Engineer Anything)](https://github.com/morluto/rea), which the project studied from source; [discovery by observation and reverse engineering](../spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md) says what is allowed.

## Model: drafts

Everything the scout drafts, and everything your agent adds, is a plain file. Your agent supplies the judgment: names, meanings, which reads matter, and any writes. The scout drafts reads only; writes are drafted by your agent.

## Verify

Before a tool can be published:

- each drafted read is **tried** against the live system, several times;
- an **offline test** replays a recording of a real read with every value replaced by an invented one;
- the **checks** (lint, schema, offline replay) must pass;
- a drafted binding is **promoted** only on that evidence.

## Publish

Publishing makes a set of tools an immutable **version**. Only you can publish: your agent asks, and you approve on a page that lists exactly what goes live, ordered by risk, confirmed through your operating system's prompt.

## Run

When an agent calls a tool, the engine runs it from the compiled files, with no AI model involved, so the same input does the same thing every time. A read returns its result. A **write**:

1. waits for your approval (unless you have granted your agent more autonomy);
2. is recorded before it is sent;
3. is sent once;
4. is read back from the system and compared with what was intended.

A run that is interrupted is reconciled before anything is sent again, so a write is never done twice. When the software changes in a way a tool does not expect, the tool stops with a named reason rather than guessing, and your agent can propose a repair.

## Autonomy

By default every write and every publish waits for you. You can grant your agent more, from `read-only` through `ask` (the default) and `trusted` to `full`, for a scope and until an expiry: `anything2mcp autonomy grant` gives you a page to do it. Your agent can ask for a level, and can never grant one itself. At every level, writes are still recorded and read back, secrets stay in the vault, and the audit log and the kill switch stay on.

## Why you can trust the result

Each guarantee on this page is held by tests that run on Windows, macOS, and Linux before any change is merged. A write is proven by asking the test system what it stored, never by Anything2MCP's own read path; the ledger's rules are each a test; and faults such as a connection lost after a write was sent, or the program killed part way through a write, are injected on purpose. The product has also been run against widely used open-source software the project runs itself, and checked by hand on a clean Windows machine. The [README](../../README.md#why-you-can-trust-it) gives the evidence, with links.
