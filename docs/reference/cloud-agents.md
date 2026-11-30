# Cloud agents

What Anything2MCP does when its engine runs inside a cloud agent's container: a coding agent's session in a vendor's cloud, a hosted agent's sandbox, or any machine that is fresh each session, has a network allowlist, and has no person at a desktop. Decided by [decision 0507](../decisions/0507-in-a-cloud-agents-container-the-engine-builds-and-tries-and-writes-only-at-a-granted-level.md).

## What works

- The agent plugin installs there as anywhere, and its MCP entry starts the engine.
- The agent can scout, draft, lint, and try reads against anything the container's network allows.
- The target folder is plain files, so it is committed and survives the container through git.

## What does not, without a grant

There is no person and no desktop, so no presence prompt can be passed. Approval and publish answer `component_missing`, as on any machine with no presence prompt.

With a `ci-headless` grant from the installation's administrator-only file ([decision 0505](../decisions/0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md); [section 227](../spec/2-kernel/227-autonomy-levels-and-the-permission-settings.md)), writes and publishes run at the granted level. **The limit:** an agent that runs as root in the container can write that file itself, and so grant itself any level. `doctor` and the publish page say so when it is the case. Every guarantee of section 227 that no level switches off still holds: writes are recorded and read back, secrets never reach the agent, and the audit log is kept.

## Limits

- **Reach.** The container's network allowlist decides what the engine reaches. A cloud container does not reach the person's home network, an application listening on the person's own machine, or their desktop software.
- **Nothing persists but git.** The container is usually fresh each session, so the vault, the sessions, and the sign-ins do not survive it. The vault's passphrase must come from the environment's settings, as `A2M_VAULT_PASSPHRASE`, and is then in the environment of everything the container runs.
- **A browser.** The web pack needs a Chromium in the container; with none, `doctor` names the fix and the web pack's reads stop by name.

## The pattern for real work

Run the engine on the person's own machine, or on their home server ([decision 0497](../decisions/0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md), the next release), and let the cloud agent connect to it over remote MCP. Then the tools reach the person's systems, sign-ins persist in the person's vault, and the person approves by passkey from their own device. Until the home server ships, the cloud agent is best used for the build half: scouting, drafting, and trying reads, committed to git and published from the person's machine.
