# 0526. Supply-chain and project hygiene: Scorecard, SBOM, MSRV, OWASP mapping

**Status:** Accepted. Design decision, taken on 2026-12-01 by a builder for the lead. Any agent may supersede it with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-01

**Changes:** a new workflow, `.github/workflows/scorecard.yml`; `rust-version` in the workspace's `Cargo.toml` and in every package of the workspace; a check of it in `tools/docs_audit.py`, with two tests; a section of [spec section 502](../spec/5-security/502-defending-against-a-manipulated-agent.md) that maps the design to two OWASP lists; a paragraph of [spec section 605](../spec/6-running-it/605-packaging-and-release.md). **Leaves alone:** the release workflow, which already does what the audit asked of it (point 2).

## Context

A review of the project against public standards for open-source supply chains and agent security recommended five packages: an OpenSSF Scorecard run, a CycloneDX bill of materials per release, a stated minimum supported Rust version, a mapping of the threat model to the OWASP lists for language-model and agentic applications, and a check of the person's pages against WCAG. The first four are small and settled here; the fifth stays a roadmap row.

## Decision

1. **OpenSSF Scorecard runs on each push to `main`, weekly, and on a change to branch protection, and by hand.** It is read-only at the top; its one job has `security-events: write`, to upload its SARIF to code scanning, and `id-token: write`, to publish to the Scorecard service, which serves the badge. Each action is pinned by commit like every other: `ossf/scorecard-action` v2.6.0, `actions/checkout` and `actions/upload-artifact` at the commits the other workflows pin, and `github/codeql-action/upload-sarif` v4.39.5. No pull request starts it, so it is never a check a pull request waits for; a low score is a finding to act on, not a gate. The workflow has no `run` step and no top-level `env` or `defaults`, because the Scorecard service refuses published results from any other shape. `tools/check_workflows.py` reads it as it reads the others.
2. **The CycloneDX bill of materials per release already exists, and nothing is added.** The audit read `release.yml`, found no SBOM step, and concluded there was none. The bill is taken in `tools/release_files.py assemble`, which the `release-files` job runs: it takes the one CycloneDX file maturin writes into each wheel (`*.dist-info/sboms/*.cyclonedx.json`), fails unless there is exactly one, and writes it as `anything2mcp-VERSION-TARGET.cdx.json`; `check` fails unless each is CycloneDX with components; `expected_names` holds the eight among the release's files; and `SHA256SUMS` names them, so the provenance attestation of [decision 0464](0464-the-release-carries-archives-a-notices-file-and-attested-provenance-and-a-check-holds-the-workflow-to-every-piece.md) covers them. RELEASING.md, the publishing setup, and spec section 605 say so truly; no document was wrong.
3. **The minimum supported Rust version is the pinned toolchain.** `[workspace.package]` carries `rust-version` equal to the channel `rust-toolchain.toml` pins, and every package of the workspace takes it with `rust-version.workspace = true`, as it takes `version` and `edition`. No older compiler is tested, so none is claimed. The documentation audit fails when the two differ or a package does not inherit it, so the two move together when the toolchain is raised.
4. **The threat model is mapped to the OWASP Top 10 for LLM Applications 2025 and the OWASP Top 10 for Agentic Applications**, item by item, in spec section 502: what answers each, and the gap, stated as a gap. Items that do not apply (a vector store, a system prompt) say so rather than being left out.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Run Scorecard on pull requests too | Its checks read the repository's settings and history, not a change; on a pull request it adds a check that tells nothing about the change |
| Make a low Scorecard score fail a check | Several of its checks score things the owner decides (review counts, branch protection); a gate an agent cannot satisfy by its work would be skipped or weakened, which the project forbids |
| Add `cargo-cyclonedx` to the release workflow | A second bill beside the one maturin already writes from the same lock file, and a new tool on the release path; point 2 shows nothing is missing |
| An MSRV older than the toolchain, tested in a job of its own | A second toolchain in CI for a product shipped as a binary, whose users never compile it; worth it only if the crates are published, which [decision 0242](0242-the-owner-takes-the-recommended-answer-to-every-open-question.md) rules out |
| Map only the agentic list | The LLM list is the one most readers know, and its supply-chain and disclosure items are where this project is strongest; both are short |

## What would reopen it

- The Scorecard service changing what shape of workflow it accepts, or a check of it naming something in this repository that the owner wants fixed.
- maturin no longer writing a bill into the wheel: `assemble` then fails, and the bill is taken another way.
- The crates published as libraries, which would make an older MSRV, tested, worth its job.
- A new edition of either OWASP list.
