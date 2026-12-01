# 2026-12-01: the Windows check, the North Star, and the release commit

## State at the end
Everything for 0.1.0 is on main at `404d5c4e`: the Windows fixes, the release prepared again on the checked build, the README and a user guide led by the North Star, and the CI flake fixes. The owner's four release settings are in place. Main's CI on that commit had load timeouts on Windows and macOS (the same code passed on its pull request); once its failed jobs are re-run green, the owner starts the release. 234 of 269 packages done.

## Done
- **The Windows check (3.6, OS5, 5.6) passed by hand** on a clean Windows 11 laptop, run by an agent there with the owner answering Windows Hello: field test 12. Reads 6:15 to the first published read; an agent alone 10:24.
- **What it found, fixed:** the Visual C++ runtime (static CRT, decision 0517, with a CI check); a stdio byte order mark from PowerShell 5.1; a sign-in race (`Signs::next`).
- **0.1.0 prepared again** on the checked build (owner decision 0518): changelog folded, `contracts/0.1.0` rewritten.
- **The North Star restated** (owner decision 0519): an MCP server that gives the agent the tools to create MCP servers over the software a person uses. AGENTS.md, README, the PyPI and npm pages, a new `docs/guide/`, a user-first `docs/README.md`, the walkthrough, spec part 1, 202, 402, the glossary, SECURITY.md, and the agent skills follow it. `docs/archive/` and `spikes/` left the tree (85 links now point into history at `7f94c7ac`).
- **The server stopped telling users' agents the builders' rules** (never write to a real application; name no real application).
- **CI flakes:** tests run two at a time on macOS (PR 41; Windows in PR 42), two test waits raised to the product's limits, the driver's screen wait no longer misreads a changing page, and the keeper's timer test waits for the sign-in task.
- Pull requests 36, 37, 38, and 41 merged; 42 open.

## Learned
- Every real CI failure in 39 runs was a browser test on an overloaded runner; most macOS reds were jobs GitHub never gave a runner.
- The audits found the design's biggest gap against its North Star: a drafted write cannot be tried before publish (roadmap PS4).

## Changed in the design
Decisions 0517, 0518 (owner), 0519 (owner). Roadmap rows PS1 to PS4. Field test 12. The positioning review.

## Noticed, not acted on
- `browser_not_owned` loses Chrome's exit status; needs the supervisor.
- The Windows Hello prompt can open behind other windows; the publish page shows truncated raw JSON.
- `connect` refuses outside a project; failure `fix` texts name terminal commands to MCP agents; file, command, and data wraps stop on protected settings (positioning review findings 7, 8, 15).
- The release workflow creates the tag itself, which the owner's tag ruleset blocks; the owner disables the ruleset for the run. RELEASING.md should say so, or the ruleset should let the workflow through.

## Decided without the owner having read it
0517 (static CRT); the CI thread caps; merging PR 41 over one runner-less macOS job, as the owner approved earlier.

## For the owner
- Re-run the failed jobs of main's run 46610516405; when green, release: ruleset `release tags` Disabled, Actions › Release › Run workflow on `main` with `0.1.0`, approve `release` then `pypi`, ruleset Active again.
- npm later: the organization and nine first publishes from the owner's account.

## Next
Once 0.1.0 is out: merge PR 42, move nothing in the 0.1.0 changelog section, then build PS1 (each wrapped system as its own MCP server).
