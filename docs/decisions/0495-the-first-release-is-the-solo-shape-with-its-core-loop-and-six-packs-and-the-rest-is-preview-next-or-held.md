# 0495. The first release is the solo shape, with its core loop and six packs; the rest is preview, next, or held

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this session's direction, and this record states the scope the owner's direction set. The wording is an agent's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It supersedes the scope of [decision 0494](0494-the-first-release-is-the-whole-design-the-shared-server-with-it.md): its points 1 and 2 (the first release is the whole design, and nothing is made small to reach it). Point 3 of 0494, that the one-machine boundary is a boundary of the local engine and not of the product, stands, and decision [0497](0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md) builds on it. Point 4 (the ten rules and every other owner decision stand) and point 5 (the owner's own steps) stand.

**Date:** 2026-11-28

**Changes:** what the first release is, in AGENTS.md, SCOPE.md, the README, the roadmap, and the build order; the spec's sentences that place a part in or after the first release (sections 404, 601, 602, 604, 605, 704, and others); the reason of every held row in the roadmap.

## Context

Decision 0494 made the first release the whole design, the shared server with it. A review on 2026-11-28 compared the product with the projects closest to it ([section 701](../spec/7-project/701-prior-art.md)) and found that none combines what this one does: one deterministic runtime across many kinds of system, writes recorded and then read back and reconciled, approval by a person through the operating system's presence prompt, and secrets kept out of every result. It also found that the product reaches people best through the agent they already use ([decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md)), and that the parts that make that work are on one machine. The owner directed that the first release be cut down to those parts, and sorted the rest into three groups.

## Decision

The roadmap's packages fall into four groups. Every package has one, and the roadmap says which.

1. **The release: built, and the release waits for it.**
   - **The solo shape** ([section 601](../spec/6-running-it/601-deployment-configurations.md)) on macOS and Linux. Windows joins the release's systems when a person has passed its presence prompt by hand (packages 3.6 and OS5); until then it is built and tested in CI as today, and not claimed.
   - **Doors:** MCP over stdio, and the command line with `--json`.
   - **Install:** the standalone binary, with the npm and pip launchers as the way it is delivered ([decision 0498](0498-one-binary-and-pip-and-npm-are-launchers-of-it.md)).
   - **The core loop:** scout, draft, try, the publish gates that are built, publish by a person, verified writes with reconciliation, and the vault.
   - **Packs:** web, HTTP (with import of an OpenAPI or Swagger description), MCP pass-through, command, data, and file.
   - **The agent front door** of decision 0496 and its packages (B1 to B7 in the roadmap).
2. **Preview: shipped, labelled preview, and the release does not wait for it.** The stream, device, and desktop packs; watches; and the thin Python and Node clients, whose documented surface is cut to searching, calling, getting a run, resuming, and cancelling. A preview part's failure in CI still fails the build: preview says what is promised to a user, not which checks run.
3. **The next release: designed now, not a condition of this one.** Streamable HTTP with the `use` toolset, approval from another device by passkey, and a root key for a headless Linux machine (all in decision 0497); REST (package 6.4); the capture of a person's use carried through to endpoint inference (`endpoints.infer`); the repair proposer (package 9.1c) beyond what is built; canaries on a schedule; and the ten publish gates not built yet. Until a gate is built, every result that reports the gates keeps saying that gate did not run.
4. **Held: no target release.** The documents stay; nothing is built for them, and nothing advertises them.
   - The enterprise shapes: team server, company server, hybrid, and cluster.
   - The server's machinery: runners and the runner protocol (milestone 7), the Postgres store (6.1), OAuth on-behalf-of, service accounts, workspaces and tenancy, and the server half of the admin console (6.5).
   - In-process use: the embedded library and the in-process bindings. crates.io stays off ([decision 0242](0242-the-owner-takes-the-recommended-answer-to-every-open-question.md), point 16).
   - Generated SDKs beyond the thin clients.
   - Pack breadth: GraphQL, OData, firmware, and desktop writes on Windows and macOS.

Every held row in the roadmap gives this decision as its reason. A part that is built already and falls in group 3 or 4 is kept as code, tested as now, and not described as part of the release.

## What was inferred

- The owner named the groups; the lead placed each roadmap row in one by the row's own description. Where a row spans two groups, it is split, or its reason says which part is in which.
- "Windows joins when a person has passed its presence prompt" is read as: Windows builds, tests, and ships as an artifact as now, and the release notes claim it only after packages 3.6 and OS5 are done by a person. macOS carries the same person step (3.6) before its claim; the owner named macOS among the release's systems, and the release waits for that step.
- The direction placed the repair proposer (package 9.1c) and canaries on a schedule (9.1b) in the next release. Both are built and tested already ([decision 0492](0492-a-drift-yields-a-repair-bundle-and-a-person-accepts-a-repair-a-pack-proposed-by-rule.md), [decision 0482](0482-a-canary-runs-on-a-schedule-its-person-confirmed-and-sends-only-a-published-read.md)). They stay in the binary and in CI, and the release does not describe or claim them; the next release does. The same holds for the capture of a person's use (`capture.start`, `capture.stop`, built): what is next is its inference of endpoints, `endpoints.infer`, which has no handler.
- A preview part keeps its tests in CI, so preview never becomes a way to merge over red (AGENTS.md, "Machines hold the gates").

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep 0494: the whole design, the shared server with it | The owner chose a release that reaches people through their agent first, on one machine |
| Cut the preview parts out of the binary | They are built and tested; shipping them labelled costs nothing and keeps their tests honest |
| Make the home server part of this release | It needs passkey approval and a headless root key, neither built; the owner placed it next |

## Revisit if

The owner sets a date for the release, or a group 1 part proves impossible to finish on macOS or Linux.
