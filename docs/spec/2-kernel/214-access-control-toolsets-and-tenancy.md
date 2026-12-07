# 214. Access control, toolsets, and tenancy

Administrators decide which tools exist for whom. Three pieces do this: principals, roles and grants, and toolsets. This section designs them. Built today: partly; [section 704](../7-project/704-readiness.md) gives the detail.

**Principals.** Everyone and everything that calls Anything2MCP is a principal: a person, a group, an AI agent with its own identity, or an application with an API key. On a company server, people and groups come from the identity provider; nothing is managed twice. On one machine, every agent that reaches the engine as the operating-system user is today one caller; a person is to be able to register each agent as a principal of its own, with a credential they issue and can revoke ([decision 0532](../../decisions/0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md), package AZ2; not built).

**Roles.**

| Role | Can do |
| --- | --- |
| Viewer | Call `read` operations they are granted |
| Operator | Viewer, plus start `write` runs they are granted |
| Approver | Approve write runs for the targets they are assigned |
| Builder | Use the authoring tools, create drafts, run tests; cannot publish alone |
| Publisher | Review and publish versions; cannot approve their own drafts |
| Auditor | Read audit logs and traces; no calls |
| Admin | Manage targets, grants, toolsets, sessions, settings, and kill switches |

**Grants** bind a principal to a scope: a target, a module, an operation pattern such as `example_order_*`, a maximum effect class, and an identity kind. Everything is denied unless granted. Grants compile to policies evaluated by the policy engine ([section 212](212-policy-and-approvals.md)). A grant is to gain an expiry, the environments it covers, and whether it may be delegated; a grant to an agent must expire ([decision 0532](../../decisions/0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md), package AZ1; not built).

**Toolsets** are how created tasks and workflows are exposed to a given set of users. A toolset is a named, versioned selection of pipelines and operations with its own MCP endpoint, such as `/mcp/estimating`.

- Each toolset lists who may connect, which identity kind its runs use, and its approval policy.
- One server hosts many toolsets: one for a team's hosted agent, one read-only set for reporting, one for a developer's build agent.
- Under the 2026-07-28 MCP specification, tool lists no longer vary per connection ([changelog](https://modelcontextprotocol.io/specification/2026-07-28/changelog)), so a toolset's list is the same for everyone connected to it, and per-user rights are enforced when a tool is called. A caller without the grant gets a clear `policy` result, not a hidden failure.

**Workspaces** separate departments or customers on one installation. A workspace has its own targets, sessions, vault namespace, toolsets, audit stream, and admins. Nothing crosses a workspace boundary without an explicit cross-workspace grant.

**Separation of duties**, enforced by the system:

- The person who drafts a version cannot be its only publisher.
- An agent's identity can never hold the Approver role.
- Admin actions are themselves audited and can require a second admin.
