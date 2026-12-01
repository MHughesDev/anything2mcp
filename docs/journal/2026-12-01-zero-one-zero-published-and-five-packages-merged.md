# 0.1.0 published, and five packages merged behind it

**Date:** 2026-12-01 (the night of 30 November into the morning, Central Time)
**Session:** the lead, orchestrating five workers in worktrees and the owner's release steps.

## What happened

- **0.1.0 is published.** The release page [`v0.1.0`](https://github.com/MHughesDev/anything2mcp/releases/tag/v0.1.0) holds 36 files, each with attested provenance. [PyPI](https://pypi.org/project/anything2mcp/0.1.0/) holds nine: eight wheels and the source distribution. `pip install anything2mcp==0.1.0` in a clean environment gives a program that answers `anything2mcp 0.1.0`. It was released from `404d5c4e`, the commit that holds the owner's Windows check ([decision 0518](../decisions/0518-the-first-release-is-the-build-the-owner-checked-on-windows.md)), after CI passed on it 44 of 44. npm got nothing (row 0.2p is the owner's).
- **How the release went.**
  - The first run started by hand built every file. GitHub then refused its release page with HTTP 422: the 0.1.0 section of the changelog is 171,000 characters, and a release page holds 125,000.
  - Nothing was tagged or published at that point. The owner made the page by hand with the section's opening, and creating the tag started a second run.
  - That run found the page and filled it, and published to PyPI on the owner's approval.
  - Its npm job, approved by mistake, failed before publishing: it named `npm-dist/<file>.tgz` without `./`, so npm read it as a git address.
  - Both faults are fixed on the branch: `tools/release_files.py notes` cuts a section too long for a page to its opening with a link, and makes its relative links absolute at the tag; the npm step names the file by path.
  - An earlier run started by mistake with no version only built, and the owner cancelled it, because the release workflow's concurrency group held the real run behind it.
- **Five packages merged into pull request 42**, from workers in worktrees:
  - **Docs:** decisions 0521 (reverse engineering for interoperability at build time) and 0522 (process-scoped observation), spec section 405, and the roadmap's MT, RE, and HY rows.
  - **Polish:** the README's evidence section, with computed numbers and REA credited.
  - **Hygiene:** decision 0526; Scorecard, MSRV 1.100.0, and the OWASP mapping in 502.
  - **MCP:** decisions 0523 and 0524; `outputSchema` in tool lists, hints true in MCP's sense, and `notifications/tools/list_changed` over 2026-07-28.
  - **RE:** decision 0525; `endpoints.infer` built, and a saved HAR 1.2 file as a scout input.
- **Merge fixes.**
  - Spec 222 conflicted between the docs and MCP workers; it now states what 0524 built.
  - The OpenAPI description was regenerated for `endpoints.infer`.
  - The web pages target's compiled hash, held in `crates/a2m-pack-web-ui/tests/compile.rs`, was updated for 0523's hints; Windows CI caught it.

## Learned

- **A release page has a size limit the release checks did not know.** The check for the workflow now carries it as `NOTES_LIMIT`.
- **Shared builds can mislead workers.** The RE worker found that worktrees sharing one `CARGO_TARGET_DIR` can test another tree's build of a path crate, because the build hash is the same. Its results held after it touched its sources. The others' were checked again by CI on three systems.
- **The owner's ruleset blocks the tag a run would create.** The steps had the owner disable it for the run. A tag made from the release page by the owner works as well, and starts the run itself.

## Not done

- Pull request 42 waits on CI. Its macOS jobs were cancelled twice for want of a runner, not by a test.
- npm (row 0.2p): the organisation and the first publish of the nine packages are the owner's.
- A read and a write from the registry's install against the test application: not run here, because approval needs a desktop prompt.
- Spec 502's "never an MCP client" sentence still contradicts the MCP pack. Spec 215 and 503 still describe elicitation without "not built". `docs/reference/sources.md` is stale.

## Next

Merge pull request 42 when every check is green, then correct spec 502's sentence about MCP clients.
