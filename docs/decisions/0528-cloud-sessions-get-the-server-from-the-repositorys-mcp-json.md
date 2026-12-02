# 0528. Cloud sessions get the server from the repository's `.mcp.json`

**Status:** Accepted. Design decision, taken on 2026-12-01 by the lead, on the owner's direction that the server should work in the cloud as well. Any agent may supersede it with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-01

**Changes:** a new `.mcp.json` at the repository's root, a new launcher `agent/cloud/start.sh`, and the guide's [connecting agents](../guide/connecting-agents.md). This adds a use of shell (bash) on the path of starting the server in a cloud container, which rule 6 asks a record for.

## Context

The owner asked for Anything2MCP to work in Claude Code's cloud sessions as well as on their own machine. Three test sessions on 2026-12-01 showed what a cloud session takes:

1. A server registered by an environment's setup script, with `claude mcp add --scope user`, was healthy in `claude mcp list` and missing from the session's tools. The session's log showed `warm_spare_claimed: true`: Claude Code had been started ahead of time, and had read its MCP servers, before the setup script ran.
2. A server named in the repository's `.mcp.json` was loaded, with all 20 tools of the `agent` toolset. Every project call was then refused as `path_not_allowed`, because the launcher had put the project in `~/.a2m-cloud`. The engine refuses a project inside a hidden folder of the home folder.
3. With the project in `~/a2m-cloud`, a fresh session did the whole loop against the built-in test application:
   - it wrapped the system as an `http` target, and the scout drafted 8 reads and proved 7;
   - it tried two reads in the sandbox;
   - `a2m_draft_ready` recorded their offline tests and passed the gates;
   - the run stopped at `needs_person` with an approval link.

A server needs a project, a home, and, on Linux without a key store, a vault passphrase. A fresh container has none of these, and no person can type a passphrase into it.

## Decision

- **The entry.** The repository's `.mcp.json` names one server, `anything2mcp`, run as `bash agent/cloud/start.sh`.
- **In a cloud container**, which the launcher recognises by `CLAUDE_CODE_REMOTE=true`, the launcher:
  - makes `~/a2m-cloud` with a project and a home, readable by its user alone;
  - writes a passphrase drawn from `/dev/urandom` once, to a file of mode 0600 there;
  - runs `anything2mcp init` in the project the first time;
  - starts `uvx anything2mcp --project ~/a2m-cloud/project stdio --toolset agent`.

  The passphrase seals only what that container's engine keeps, and is deleted with the container.
- **On any other machine** it starts nothing. It prints that `anything2mcp connect claude-code --toolset agent` is the way, and exits. There the system's own key store keeps the vault's key, and a passphrase is never written beside the vault.
- **The environment.** The cloud environment for this repository fetches the package ahead of time in its setup script (`uvx --quiet anything2mcp --version`), so the server starts at once. The script adds no server entry: a second entry under the same name conflicted with this one in test 2.

## Consequences

- **What works in the cloud.** A Claude Code cloud session on this repository has the `agent` toolset at start. It can wrap a system its container reaches, scout it, and try and ready reads.
- **What does not.** Nothing is published or written there: no person can approve in a container (rules 2 and 3, and [section 503](../spec/5-security/503-approval-and-sign-in-surfaces.md)), so a publish answers `needs_person`. Approving a cloud agent's work from a person's own device waits for the home server, the next release.
- **Who gets the entry.** Anyone who opens this repository in Claude Code on their own machine sees the project server too. If they approve it, the launcher says to use `connect` and exits.
- **A display quirk.** In a cloud session, `claude mcp list` showed the project server as "Pending approval" while its tools worked.

## Alternatives

- **The environment's setup script registers the server.** Tried and rejected: the session reads its servers before the script runs (test 1).
- **A passphrase in the environment's variables or in the repository.** Rejected: a secret in a file or in plain-text settings (rule 4). A passphrase made in the container, and kept there, holds nothing beyond the container's life.
- **A file key store for Linux without a desktop.** Not taken: it would change the vault's design for every Linux machine, to serve containers alone.
