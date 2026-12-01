# 102. Requirements and guarantees

This section lists what the system must do and the guarantees it gives. It states requirements, not what is built: [section 702](../7-project/702-requirements-audit.md) traces each one to the design, and [section 704](../7-project/704-readiness.md) gives the state of each section.

What the system must do:

| Area | Requirement |
| --- | --- |
| Reach | Wrap any system the user is entitled to use, each kind through its pack: web applications, HTTP services, existing MCP servers, and desktop applications the user's device can reach first; then programs, data stores, files, streams, and devices |
| Modes | Each brought by a pack; for the first packs, UI tree, in-page HTTP, direct HTTP, API description, site tools, MCP pass-through, desktop accessibility; chosen per call by the runtime |
| Reads and writes | Both first-class, as single operations and as end-to-end pipelines |
| Ways in | MCP server for a person's agent first; a command line for people; REST API, Python SDK, and TypeScript SDK for other software; embeddable library |
| Building | Any AI agent builds tools through the server's own MCP tools and plain target files, and a person can take the same steps through matching commands; no single model provider required |
| Sign-in | Discover and reuse existing sign-ins (Entra ID, MFA, SSO, cookies, tokens) or use custom credentials; keep sessions alive between calls |
| Concurrency | Many agents and applications at once against one running system |
| Scale | Large systems with many modules, servers, and origins |
| Edge cases | Many frameworks, platforms, and system behaviors, with a named stop for anything unknown |
| Platforms | Windows, macOS, Linux; laptop, shared server, or container |
| Install | `pip install`, `npm install`, or a single binary, then one command that connects it to the person's agent |

Non-goals:

- Defeating MFA, CAPTCHAs, bot defenses, licensing, or access controls. The system acts with exactly the user's rights, openly.
- Live AI improvisation during a run.
- Pixel-only targets such as remote desktops. [Section 106](106-what-it-latches-onto.md) refuses clicking by pixel; the owner decided that such applications are not reached at run time ([decision 0242](../../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md)).

The four guarantees, each with how it is met and proven:

| Guarantee | Meaning | How it is met | How it is proven |
| --- | --- | --- | --- |
| Repeatable | Running the same call twice leaves the system in the same state | Record keys, reconcile-before-write, resume from the ledger | Every write pipeline runs twice in testing; the second run changes nothing |
| Reproducible | Another machine, or the same one months later, behaves identically | Pinned runtime and drivers; all knowledge of the system in versioned files; fixed locale, time zone, and, in the web pack, viewport | A fresh install passes the full suite against recorded fixtures |
| Deterministic | No model and no chance decides anything during a run | Fixed steps, named waits, exact normalized comparison, mode chosen by declared rules | Repeated runs on the same input produce the same trace |
| Safe | A run cannot do more than was declared and approved | Effect classes, permission manifest, validation first, approval bound to a diff, read-back, limits, vault | Fault-injection tests for blocked targets, bad input, expired sessions, stale approvals, and edge blocks all stop cleanly |

One limit applies to all four: the wrapped system is outside Anything2MCP's control. When it changes, the guarantee is a clean stop with a named cause.
