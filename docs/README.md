# Anything2MCP documentation

Anything2MCP is an MCP server that gives your AI agent the tools to create MCP tools over the software and systems you already use. For your agent, it overlays what you can already see and do in that software: your agent explores and drafts, and Anything2MCP tests what it drafts, asks for your approval, and serves the tools, running each one the same way every time.

## Using Anything2MCP

| Start here | |
| --- | --- |
| [Getting started](guide/getting-started.md) | Install, connect your agent, and publish a first tool in about ten minutes |
| [How it works](guide/how-it-works.md) | Targets, drafts, verification, publishing, and runs |
| [Connecting agents](guide/connecting-agents.md) | Claude Code, Cursor, Codex, Claude Desktop, VS Code, or any MCP client |
| [Safety and approvals](guide/safety-and-approvals.md) | What you approve, how writes are checked, where secrets live |
| [Troubleshooting](guide/troubleshooting.md) | The common first-run problems, by error code |
| [Scope](../SCOPE.md) | What the product does and does not do, and why |
| [Configuration](spec/2-kernel/226-configuration.md) | Every setting, its layers, and what no setting can do |
| [Walkthrough](reference/walkthrough.md) | A full session, from wrapping a system to a verified write |

## Reference

| | |
| --- | --- |
| [Action catalog](reference/action-catalog.md) | Every action, with its command, MCP tool, and inputs |
| [File formats](reference/file-formats.md) | The plain files a target is made of |
| [Technical reference](reference/technical-reference.md) | Interfaces, data model, protocols, and every failure code |
| [Glossary](reference/glossary.md) | The terms, each with one meaning |

## Design and project records

For contributors, and for anyone who wants the reasons behind the product. The README's [evidence section](../README.md#why-you-can-trust-it) summarises what these records show, with counts and links. The [specification](spec/README.md) is the design; the decision records, journal, research, and reviews are the project's memory and are never rewritten, only added to.

| Folder | What it holds | Files |
| --- | --- | --- |
| [spec/](spec/README.md) | The specification: what the system does and why, in seven chapters | 61 sections |
| [architecture/](architecture/README.md) | How the code is put together: who defines, implements, and joins every interface, and one design per crate | 31 designs and 3 pages |
| [reference/](reference/technical-reference.md) | Interfaces, data model, protocols, failure codes; the [action catalog](reference/action-catalog.md), [file formats](reference/file-formats.md), [steps, snapshots, and diffs](reference/steps-snapshots-and-diffs.md), [ledger schema](reference/ledger-schema.md), [glossary](reference/glossary.md), a [walkthrough](reference/walkthrough.md), and the generated list of every [source URL](reference/sources.md) cited, by document | 8 |
| [plan/](plan/README.md) | The [roadmap](plan/roadmap.md) of every work package, the [working method](plan/working-method.md), the [design review lenses](plan/design-review-lenses.md), the [test application plan](plan/test-application.md), the [publishing setup](plan/publishing-setup.md), the [guide to trying the preview on Windows](plan/trying-the-preview-on-windows.md), the [page for continuing in a new cloud session](plan/continuing-in-a-cloud-session.md), the [adoption plan](plan/adoption.md) for being found, tried, and trusted, the [launch plan](plan/launch.md), the [network awareness proposal](plan/network-awareness.md), and the [open questions for the owner](plan/open-questions-for-the-owner.md); the folder's [index](plan/README.md) sorts them by kind | 13 |
| [reviews/](reviews/README.md) | The results of design review rounds: what each looked at, what it found, and where each finding went; the [coverage map](reviews/coverage-map.md) of every way a computer's software can be reached is kept here too; the folder's [index](reviews/README.md) lists them | 16 |
| [decisions/](decisions/README.md) | Decision records: context, choice, consequences, alternatives | 512 |
| [hypotheses/](hypotheses/README.md) | The design's bets, each with an alternative and a test; results as they come in | 42 open |
| [journal/](journal/README.md) | One entry per working session; the newest says where things stand | 24 entries |
| [research/](research/README.md) | Research notes, code reviews, and briefs still to run | 40 |
| assets/ | Diagrams | 2 |

The first design's consolidated sections, and the throwaway experiments of 2026-11, were removed from the tree on 2026-12-01 and are kept in the repository's history ([decision 0519](decisions/0519-the-north-star-an-mcp-server-that-gives-the-agent-the-tools-to-create-mcp-servers.md)); older records link to them there. Decision records and journal entries written before 2026-11-17 cite spec sections by older numbers; the key is in that history.

## Reading paths for contributors

**To understand the system.** Spec sections [101](spec/1-product/101-summary.md), [104](spec/1-product/104-system-overview.md), [105](spec/1-product/105-core-concepts.md), [106](spec/1-product/106-what-it-latches-onto.md), [202](spec/2-kernel/202-kernel-and-packs.md), and [402](spec/4-building-tools/402-the-scout-and-who-does-what.md).

**To build.** [AGENTS.md](../AGENTS.md), the newest [journal](journal/README.md) entry, the [working method](plan/working-method.md), the [roadmap](plan/roadmap.md), the [architecture](architecture/README.md) and the design of the crate in hand.

**To judge the design.** [The bar](spec/1-product/107-the-bar.md), the [security model](spec/5-security/501-security-model.md), [prior art](spec/7-project/701-prior-art.md), and [readiness](spec/7-project/704-readiness.md).

## Keeping these documents true

- A change in behaviour means a change here, in the same commit as the code.
- A change of mind means a new decision record, never an edit to an old one.
- New research gets its own file in `research/`; a tested hypothesis gets a result file in `hypotheses/`.
- Every working session ends with a journal entry.
- Examples, tests, and fixtures in this repository use the imaginary `example` target.
