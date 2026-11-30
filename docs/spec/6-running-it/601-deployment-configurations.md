# 601. Deployment configurations

One binary covers every setup, from a single laptop to a company-wide service. Roles are switched on by configuration, and target files are identical in all of them. This section designs the setups and their roles. Built today: the `solo` deployment shape, which is the first release's ([decision 0495](../../decisions/0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md)). The home server, a workstation service on a machine the person owns, is the next release and designed below ([decision 0497](../../decisions/0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md)); its Streamable HTTP is not built. The team, company, hybrid, cluster, and embedded shapes are held, with no target release, and their design stays here ([section 704](../7-project/704-readiness.md)).

| Deployment shape | What it is | Who connects | Stores | Typical identity kinds |
| --- | --- | --- | --- | --- |
| **Solo** | One engine process per user, started on demand by the first command or MCP client and stopped when idle ([section 222](../2-kernel/222-front-doors-and-the-local-engine.md)) | That user's agents | One SQLite file, OS key store | The user's existing sign-in |
| **Workstation service** | One background service on the machine, with local HTTP as well as stdio | Several agents and apps on that machine | SQLite, OS key store | The user's existing sign-in |
| **Home server** | The workstation service on a machine the person owns, served over Streamable HTTP behind TLS: the `use` toolset on the network, the `build` toolset on loopback unless a protected setting allows more. The next release | The person's own agents, from their laptop, phone, or a home-built agent | SQLite; the root key sealed to the TPM by `systemd-creds`, or a key file only an administrator can read | The user's existing sign-in |
| **Team server** | Control plane and runners in one process on one VM | A team, over the network | SQLite or Postgres | Service account; per-user session or token |
| **Company server** | Control plane on a dedicated VM, a pool of server runners, optional desktop runners, behind a gateway | The organization's users, hosted agents such as Copilot Studio, internal software | Postgres, object storage for traces, an external secrets manager | All four |
| **Hybrid** | Company control plane, with runners on users' own computers | Organizations whose sign-ins are bound to managed devices | As company server | `per_user_device` |
| **Cluster** | Several stateless control-plane replicas, autoscaled runner pools, highly available database | Large organizations | As company server, replicated | All four |
| **Embedded** | The engine as a library inside another application | That application | The host application's choice | Supplied by the host |

![company server topology · callers, gateway, control plane, runners](../../assets/company-server-topology.png)

In the company deployment shape, every caller reaches one governed endpoint. The control plane never touches a target itself; runners do, as the user or as a service account.

**Why this scales cleanly.**

- **Stateless front.** MCP no longer has protocol sessions, and Anything2MCP keeps all run state in the store under a `run_id`. Any control-plane replica can answer any request, so no sticky routing is needed.
- **Runners pull work.** Runners connect outward and take jobs suited to them: by target, by mode, by operating system, and by identity. Adding capacity means starting more runners.
- **Sessions live with runners, secrets with the vault.** A live browser stays on its runner; its saved state is encrypted in the vault so another runner can take over after a restart.

**Build once, promote anywhere.** Tools are usually built in the Solo deployment shape on someone's laptop, then promoted. `anything2mcp bundle` packs a target version into a signed file; the company server's publisher reviews and imports it, or the server pulls it from a Git repository. Nothing is rebuilt, because the files are the same in every deployment shape.

**Operating systems.** The control plane and server runners run on Linux, Windows, and macOS, natively or in a container. Desktop runners need an interactive session on the operating system of the app they drive. User-device runners install as a small tray application.

**In a cloud agent's container.** The engine also runs inside a vendor's cloud container, where an agent works with no person at a desktop: it builds and tries there, and writes only at a level a person granted through the administrator's file ([cloud agents](../../reference/cloud-agents.md), [decision 0507](../../decisions/0507-in-a-cloud-agents-container-the-engine-builds-and-tries-and-writes-only-at-a-granted-level.md)).

## The home server

Designed by [decision 0497](../../decisions/0497-the-home-server-shape-is-the-next-release-and-a-person-approves-there-with-a-passkey.md), for the next release. Nothing here is built.

- **What it serves.** The workstation-service shape on a machine the person owns, over Streamable HTTP ([section 222](../2-kernel/222-front-doors-and-the-local-engine.md), package 6.2) behind TLS. The `use` toolset is served on the network; the `build` toolset on the loopback address only, unless a protected setting, changed by a person with proof of presence, allows it on the network.
- **How a person approves.** In this shape only, the approval page and the sign-in page are served to the person's signed-in device, and presence is proved by a WebAuthn assertion with user verification required, from a passkey the person registered for this server. The challenge carries the hash of the diff, so the approval is bound to that change ([section 503](../5-security/503-approval-and-sign-in-surfaces.md)). No agent can approve: the ceremony needs the person's device and its verification. The solo shape keeps the operating system's prompt.
- **Where the root key lives.** Sealed to the TPM with `systemd-creds` where there is one, handed to the engine by the service unit at start; otherwise a root-key file that only an administrator can read, which the engine refuses when any other account can read it or its folder, and which `doctor` reports as weaker ([section 216](../2-kernel/216-the-vault-and-its-keys.md)).
- **Who may call.** A remote connector by OAuth, with the engine as the resource server; a home-built agent by a pairing token the person makes on the engine's page. Both are revocable and listed, with their last use.
- **How a target arrives.** From the laptop through git, or as a signed `bundle`, as "build once, promote anywhere" above says; the home server publishes it with its own gates and its own person's approval.
