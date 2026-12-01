# Questions that are waiting for the owner

One page of every question that only the owner can answer. Each has a decision record with the reasoning. A question is here because a rule or an owner decision stands in the way of something, or because only the owner's own hands can do it, never because an agent wanted permission for ordinary work ([AGENTS.md](../../AGENTS.md): tell, do not ask).

On 2026-11-18 the owner took the recommended answer to all eighteen questions then on this page. The answers are in [decision 0242](../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md), and the eleven question records are marked Accepted. What is left below is what the answers did not cover.

## Only the owner can do

| Item | State | Where |
| --- | --- | --- |
| The publishing setup: the PyPI trusted publisher and its environment, and the npm organization with its first publishes | Not done. No agent handles a registry token ([decision 0242](../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md), point 17) | [The steps](publishing-setup.md) |

## The first release: the owner's steps, in order

The first release is the solo shape, its core loop, six packs, and the agent front door ([decision 0495](../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)). It is proven on Linux, claimed on Windows once the owner has done steps 1 and 2 there, and presumed on macOS: built and tested in CI on macOS, and run by no person on a real Mac ([decision 0515](../decisions/0515-macos-is-presumed-and-windows-is-proven-by-the-owner-by-hand.md)). Everything an agent can build for it is built. These steps are the owner's alone.

| # | Step | Roadmap row | What it unblocks |
| --- | --- | --- | --- |
| 1 | Done on 2026-12-01: on the Windows laptop, two publishes and one write approved through Windows Hello, with cancelled prompts that did nothing ([field test 12](../reviews/field-tests.md)) | 3.6 | The release claims Windows |
| 2 | Done on 2026-12-01: the read copy test from the kit, and the first hour timed with an agent in the loop, 10 minutes 24 seconds ([field test 12](../reviews/field-tests.md)) | OS5, 5.6 | The exit test of Phase 5, on Windows |
| 3 | In the repository's settings: the environments `release`, `pypi`, and `npm`, each with the owner as a required reviewer and deployments from `main` and `v*` tags only; and a tag ruleset that lets only the owner create a `v*` tag | SR1 | A release run can publish only with the owner's approval |
| 4 | On PyPI and npm: the trusted publishers for `.github/workflows/release.yml`, and the names held, as [publishing setup](publishing-setup.md) says | 0.2p, 5.5 | `pip`, `uvx`, and `npx` installs, and the plugin's MCP entry |
| 5 | Tag the commit the lead names (`git tag v0.1.0 && git push origin v0.1.0`) and approve the release's environments as the run asks | R1 | The release |
| 6 | After the release: submit the Claude Code plugin and the Agent Plugins package to the directories that list plugins | AF5 | Discovery by people who do not know the repository |

Steps 3 and 4 can be done at any time, beside steps 1 and 2. When a CI job is cancelled because GitHub had no runner for it, only the owner can press **Re-run failed jobs**: the agents' access to this repository cannot re-run a workflow.

## Waiting for the owner's go-ahead

| Item | Why | Record |
| --- | --- | --- |
| Package FT6: the copy test against two real web applications | Rule 10: a run against a real application needs the owner's go-ahead in the session that runs it | [Roadmap FT6](roadmap.md) |

The questions opened on 2026-11-28 were answered on 2026-11-30 ([decision 0516](../decisions/0516-the-owner-confirms-the-answers-to-the-questions-of-2026-11-28.md)).

## Choices the agents have made and the owner may change

These are not blocked on an answer. They are listed because the owner may want a different one.

| Question | Today | Recommended |
| --- | --- | --- |
| Should the documentation audit also run on Windows and macOS in CI? | It runs on Linux only; the build, the lints, and the tests run on all three ([AGENTS.md](../../AGENTS.md)) | No. The audit reads documents and the crate manifests, which do not differ by system; three runs would cost time and prove nothing more |
| Should the 10% benchmark gate be wired into CI now, or when a budgeted path is measured? | The comparison is built (`a2m-bench compare`); CI does not run it, because no budgeted path is measured ([AGENTS.md](../../AGENTS.md)) | When the first budgeted path is measured: a gate with no budget to compare against would pass without proving anything |

The owner confirmed both on 2026-11-30 ([decision 0516](../decisions/0516-the-owner-confirms-the-answers-to-the-questions-of-2026-11-28.md)). The Proposed records that remain are design decisions, which any agent may accept or supersede.

## Keeping this page true

When the owner answers a question, its record is marked Accepted or Rejected with the answer, the row leaves this page, and [SCOPE.md](../../SCOPE.md) is updated in the same change. A new question is added here when its record is written.
