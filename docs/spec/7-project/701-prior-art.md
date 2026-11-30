# 701. Prior art

This section surveys what other products and projects do, and what this design takes from them or refuses. It describes no code of ours.

Most existing products use AI to build automations and replay code to run them, but fall back to a live agent when replay fails. Anything2MCP keeps the first half and refuses the second, and adds what none of them combine: every mode in one engine, real identity handling, governance, and a server shape.

| Project | What it does | Borrow | Where Anything2MCP goes further |
| --- | --- | --- | --- |
| [Pomerado](https://github.com/Pomerado/pomerado) | Builds deterministic MCP integrations for websites, driving Chromium; its core defines an HTTP-only operation form | The HTTP operation idea; reviewing every build; reading the site back before another write | Its local version needs OpenAI models to build, signs in again on each call, and documents macOS and Linux only |
| [browser-to-mcp](https://github.com/browser-to-mcp/browser-to-mcp) | Turns reviewed YAML workflows into read-only MCP tools | Declared permissions; evidence per version | Writes, sign-in, sessions |
| Integuru | Turns recorded traffic into request code | Endpoint mining from traffic | Verification, identity, MCP, a UI fallback |
| [Skyvern](https://www.skyvern.com/docs/developers/features/code-caching), [Stagehand](https://docs.stagehand.dev/v3/best-practices/caching) | Replay cached code or actions; an agent takes over on failure | Caching AI decisions as steps | No agent at run time |
| [Rustwright](https://codestuff.io/repo-of-the-day/916) | Playwright's API on a Rust DevTools-protocol engine | A possible base for the browser engine | A verb-level engine with read-back |
| [xa11y](https://docs.rs/crate/xa11y/0.3.0) | One Rust API over the three desktop accessibility systems | A possible base for the desktop driver | Operations, policy, and audit on top |
| [Playwright MCP](https://github.com/microsoft/playwright-mcp) and extension bridges | An agent drives the browser live, one action per tool | Accessibility snapshots for authoring | Deterministic tools, not live control |
| WebMCP proposal | Sites register their own tools in the browser | Used as the `site_tools` mode | Works on apps whose owners have added nothing |
| CloudCruise, Kadoa, Apify | Hosted workflow, extraction, and scraping platforms | Vaults, repair loops with human review, asynchronous runs | Self-hosted, write-capable, per-user identity |
| AnythingMCP | A self-hosted gateway that turns REST, SOAP, GraphQL, and SQL services into MCP tools, under the AGPL; its name is close to this product's | One server for many kinds of service | Writes recorded and then read back, approval by a person, secrets kept out of every result, and systems with no API |
| Workflow-to-MCP | Records a browser task, verifies it, and publishes it as an MCP tool, with approval of writes | Recording a person's task as the start of a tool | One deterministic runtime across many kinds of system, reconciliation after a lost answer, and the operating system's presence prompt for approval |
| website-mcp, site2mcp | Record or script a task on a site, then replay it with no model | Replay with no model at run time | Writes proven by reading back; drift stops a tool instead of a replay going wrong |
| OpenAPI-to-MCP generators | Generate one MCP tool per operation of an OpenAPI description | Importing a published description | Gates, verification, and approval over the generated reads and writes; one server instead of one per system |
| MCP gateways with approvals (TrueFoundry, IBM ContextForge, hoop.dev) | Put policy, audit, and approval in front of existing MCP servers | A gate between agent and tool | Building the tools as well as gating them; the read-back of each write |
| Desktop accessibility MCP servers (Pathlight, FlaUI-MCP, a macOS accessibility server) | Let an agent drive a desktop application live through the accessibility interface | Accessibility trees as the way into a desktop application | Deterministic tools built once and approved, not live control |

Other projects use the name Anything2MCP, including a Python project that generates MCP servers from HTTP endpoints without a browser and documents `pip install anything2mcp`, although nothing was published under that name when checked. The name is kept by decision; the published package names are fixed in [section 605](../6-running-it/605-packaging-and-release.md).

A review on 2026-11-28 compared the product with the projects in the last six rows. None of them combines what this one does: one deterministic runtime across many kinds of system, writes recorded and then read back and reconciled, approval by a person through the operating system's presence prompt, and secrets kept out of every result ([decision 0496](../../decisions/0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md)). The closeness of AnythingMCP's name to this product's is a question for the owner; nothing here changes the name.
