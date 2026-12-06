# Preparing the first public launch

**Date:** 2026-12-06
**Session:** one agent, at the owner's request to get the repository ready for a public launch. The owner has no Mac, so macOS stays presumed.

## Where it stood

0.1.0 was on PyPI from 1 December; npm and crates.io were not published. The repository had one star, no topics, a README that opened with four paragraphs and no picture, and two open findings from the owner's Windows check: the page after a publish showed cut JSON (finding 3), and the Windows Hello prompt could open behind the browser (finding 2). Pull request 42 of the last entry is merged; main was at `a9b85f6f`.

## What happened

- **The page after an act lists what it gave** ([decision 0530](../decisions/0530-the-page-after-an-act-lists-what-it-gave.md)). Each field of the result by name, a list of plain values in a line, and a deeper structure, such as a publish's gate evidence, named by its size. A new test in `a2m-local` holds it, with escaping and no raw JSON; all 81 tests of `a2m-local` pass, and its clippy is clean. Finding 3 is closed.
- **The Windows Hello prompt says where it may be.** Its description, shown on the approval and act pages, now says it can open behind other windows and is then on the taskbar; a test with the made-up verifier holds the words. Bringing the dialog to the front was weighed and not done: the ways a background process takes the foreground imitate input, and nothing could be tried on Windows here. Finding 2 stays open for the dialog.
- **The README's first screen** now has a new one-line pitch, a GIF, a three-line install, and a section of questions people ask (scraping, drift, injection, verified writes, why not the API, what is sent home, whether it may be used, why Rust). The phone-home answer keeps to the adoption plan's "off by default", not a tested guarantee. The package pages were regenerated from it.
- **The GIF** (`docs/assets/demo.gif`) was drawn from real output: `add`, `try`, and `ready` against `example-app` at a terminal, and a screenshot of the real publish page. It stops at the approval: this container cannot pass a presence prompt without systemd, polkit, and a second account. The method is in the [launch plan](../plan/launch.md#how-the-gif-was-made).
- **The MCP Registry entry** ([decision 0531](../decisions/0531-the-server-is-listed-in-the-mcp-registry-from-its-pip-package.md), [note 40](../research/40-the-mcp-registry-listing.md)): `server.json` at the root, the `mcp-name` line on the pip page, `mcpName` in the npm launcher, and `tools/versions.py --check` holding all of them to the version and the name, with two new tests (11 pass). Publishing it is the owner's, after 0.1.1 is on PyPI; the steps are in [publishing setup](../plan/publishing-setup.md#listing-in-the-mcp-registry).
- **The launch plan** ([docs/plan/launch.md](../plan/launch.md)): a proposed date of 12 January 2027, seven gates with their state, the weeks, the directories, the launch-day runbook, and drafts of the Show HN post and first comment, four Reddit posts, a thread, the AD10 write-up's outline, and four good first issues. A social preview image is in `docs/assets/social-preview.png`, for the owner to upload.

## Learned

- **A person who installs from pip has nothing safe to try it on.** The test application comes only with a source build, and the guide's first page assumes it. This is the largest gap before a launch, and the adoption plan already has its answer: package AD2, a `demo` command. It is gate G4 of the launch plan, and blocking.
- **The `file` kind stops with `path_not_allowed` when no root is set,** for a relative file, an absolute folder, and a folder under `/tmp` alike, and its fix ("read `not_looked_at`… run the scout again once it is put right") does not say how to set a root. A newcomer cannot get past it from the answer alone. Not investigated further; written as a good first issue.
- **The documentation audit reads "section N" as a spec section,** so a plan citing another plan's numbered heading must name the heading instead.

## Not done

- Gate G4, the `demo` command (package AD2): not started.
- G3, the 0.1.1 release; the registry listing; the topics, website, and social preview of the repository; every post and submission: the owner's.
- The full test suite was not run here; the gate's fast run (audits, formatting, lints for three systems) was, and CI runs the rest on three systems.
- The GIF is not package AD9's recording, which needs a person passing the prompt.

## Next

Build package AD2 of the [adoption plan](../plan/adoption.md): the action `demo.run` and its command, starting the test application from the installed program, with its decision record and its product test, so that gate G4 of the [launch plan](../plan/launch.md) passes before 8 January.
