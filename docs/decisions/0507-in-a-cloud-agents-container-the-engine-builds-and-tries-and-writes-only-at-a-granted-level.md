# 0507. In a cloud agent's container the engine builds and tries, and writes only at a granted level

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this direction, and this record states it in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)).

**Date:** 2026-11-28

**Changes:** a new page, [cloud agents](../reference/cloud-agents.md), linked from the README and from [spec section 601](../spec/6-running-it/601-deployment-configurations.md); the roadmap.

## Context

Agents increasingly run in a vendor's cloud container: a fresh machine per session, with a network allowlist, a cloned repository, and no person at a desktop. A plugin installs there like anywhere else, and the engine starts there.

## Decision

1. **What works there:** the plugin installs, and the agent can scout, draft, lint, and try reads against anything the container's network allows.
2. **What does not, without a grant:** there is no person and no desktop, so approval and publish answer `component_missing`, as today. With a `ci-headless` grant from an administrator-only installation file ([decision 0505](0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md), point 3), writes and publishes run at the granted level, with the stated limit that an agent running as root can write that file itself.
3. **The limits, stated on the page:**
   - The container's network allowlist decides reach. A cloud container does not reach the person's home network, an application on their own machine's loopback address, or their desktop software.
   - The container is usually fresh each session, so the vault, sessions, and sign-ins do not persist, and the passphrase must come from the environment's settings.
   - The target folder persists through git.
   - The web pack needs a Chromium in the container.
4. **The recommended pattern for real work:** the engine on the person's own machine or home server ([decision 0497](0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md)), with the cloud agent connecting over remote MCP. Tools reach the person's systems, sign-ins persist, and the person approves by passkey.
5. **Tests:** a run in a container with no desktop and no grant answers `component_missing` for approval and publish; with a grant, publishing works at the granted level.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Refuse to start in a container with no desktop | The build half is useful there, and costs nothing |
| Treat a cloud container as a person's machine | No person is present to pass the prompt |
