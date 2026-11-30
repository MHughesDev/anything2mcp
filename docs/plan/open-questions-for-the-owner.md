# Questions that are waiting for the owner

One page of every question that only the owner can answer. Each has a decision record with the reasoning. A question is here because a rule or an owner decision stands in the way of something, or because only the owner's own hands can do it, never because an agent wanted permission for ordinary work ([AGENTS.md](../../AGENTS.md): tell, do not ask).

On 2026-11-18 the owner took the recommended answer to all eighteen questions then on this page. The answers are in [decision 0242](../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md), and the eleven question records are marked Accepted. What is left below is what the answers did not cover.

## Only the owner can do

| Item | State | Where |
| --- | --- | --- |
| The publishing setup: the PyPI trusted publisher and its environment, and the npm organization with its first publishes | Not done. No agent handles a registry token ([decision 0242](../decisions/0242-the-owner-takes-the-recommended-answer-to-every-open-question.md), point 17) | [The steps](publishing-setup.md) |

## The first release: the owner's steps, in order

The first release is the solo shape on macOS and Linux, its core loop, six packs, and the agent front door ([decision 0495](../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)). Everything an agent can build for it is built or in the roadmap's ready rows. These steps are the owner's alone, and the release waits for each.

| # | Step | Roadmap row | What it unblocks |
| --- | --- | --- | --- |
| 1 | On a Mac: build or download the program, wrap the test application, and approve one publish and one write through the real presence prompt (Touch ID or password). Note what the prompt said | 3.6 | The release can claim macOS |
| 2 | On the Mac: run the copy test recipe of reads (`tools/copy_test.py`, the recipe OS5 names) and the first hour timed with an agent in the loop | OS5, 5.6 | The exit test of Phase 5 on macOS |
| 3 | The same two steps on a Windows machine, when Windows is to be claimed | 3.6, OS5 | The release can claim Windows; until then it is built and tested in CI and not claimed |
| 4 | In the repository's settings: the environments `release`, `pypi`, and `npm`, each with the owner as a required reviewer and deployments from `main` and `v*` tags only; and a tag ruleset that lets only the owner create a `v*` tag | SR1 | A release run can publish only with the owner's approval |
| 5 | On PyPI and npm: the trusted publishers for `.github/workflows/release.yml`, and the names held, as [publishing setup](publishing-setup.md) says | 0.2p, 5.5 | `pip`, `uvx`, and `npx` installs, and the plugin's MCP entry |
| 6 | Tag the commit the lead names (`git tag v0.1.0 && git push origin v0.1.0`) and approve the release's environments as the run asks | R1 | The release |
| 7 | After the release: submit the Claude Code plugin and the Agent Plugins package to the directories that list plugins | AF5 | Discovery by people who do not know the repository |

## Questions opened on 2026-11-28

| Question | Today | Record |
| --- | --- | --- |
| Rule 9 says "Name no real application". Does it cover the agent clients a profile or a plugin installs into, or only the systems tools are built over? | Read as the second: the five client profiles and the plugin manifests name their clients | [0499](../decisions/0499-proposed-rule-9-says-it-names-wrapped-systems-and-not-the-agents-that-call-the-product.md), Proposed |
| May a scoped, expiring `full` grant stand for rule 3's approval of an irreversible write, so that it runs without the person? | No: at every level an irreversible write, or one with a hazard, waits for a person | [0510](../decisions/0510-the-autonomy-decision-core-orders-scopes-with-the-environment-above-the-target-and-keeps-the-guardrails-under-full.md), point 2 |
| Does the closeness of AnythingMCP's name, a self-hosted gateway of 2026, call for a change of this product's name? | No change: the product is not renamed by an agent | [Section 703](../spec/7-project/703-open-questions.md) |

## Choices the agents have made and the owner may change

These are not blocked on an answer. They are listed because the owner may want a different one.

| Question | Today | Recommended |
| --- | --- | --- |
| Should the documentation audit also run on Windows and macOS in CI? | It runs on Linux only; the build, the lints, and the tests run on all three ([AGENTS.md](../../AGENTS.md)) | No. The audit reads documents and the crate manifests, which do not differ by system; three runs would cost time and prove nothing more |
| Should the 10% benchmark gate be wired into CI now, or when a budgeted path is measured? | The comparison is built (`a2m-bench compare`); CI does not run it, because no budgeted path is measured ([AGENTS.md](../../AGENTS.md)) | When the first budgeted path is measured: a gate with no budget to compare against would pass without proving anything |
| Should the command pack start programs that run what their arguments name: build tools, container runners, language launchers, version managers? ([decision 0282](../decisions/0282-whether-the-command-pack-may-start-programs-that-run-what-their-arguments-name.md), Proposed) | Refused by name, every command of them, because what runs is code nothing pins (Choice, [decision 0271](../decisions/0271-the-check-of-programs-the-product-starts-after-a-second-reader.md)); it narrows what an agent can reach, which the North Star counts against it ([decision 0277](../decisions/0277-the-north-star-an-agent-uses-the-software-a-person-already-has.md)) | Widen in two steps: first the commands of such programs that run no code but their own, then the rest with fixed arguments, the program's own files pinned by digest, a declared effect and hazard, and a person's approval for every change. Package runners that fetch at run time stay refused |

Record 0282 is the one Proposed record that asks the owner a question. The other Proposed records are design decisions, which any agent may accept or supersede.

## Keeping this page true

When the owner answers a question, its record is marked Accepted or Rejected with the answer, the row leaves this page, and [SCOPE.md](../../SCOPE.md) is updated in the same change. A new question is added here when its record is written.
