# 0535. A target and a stored secret are removed through the registry

**Status:** Accepted. Point 1 is an owner decision of 2026-12-09: the direction is the owner's, and the wording is a builder's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)); only the owner changes it. Points 2 to 8 say how the design meets item 3 of [issue 49](https://github.com/MHughesDev/anything2mcp/issues/49), and are design decisions any agent may supersede with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** the [action catalog](../reference/action-catalog.md) (`target.remove`, `secret.remove`); the [roadmap](../plan/roadmap.md#a-local-service-wrapped-by-anything2mcp-issue-49) (row WL3); [section 216](../spec/2-kernel/216-the-vault-and-its-keys.md), [section 220](../spec/2-kernel/220-actions-and-the-authoring-interface.md), and [section 222](../spec/2-kernel/222-front-doors-and-the-local-engine.md); the failure code `removal_undone` in the [technical reference](../reference/technical-reference.md#failure-codes).

## Context

The owner keeps a local application that serves virtual devices, such as emulators, virtual machines, and browsers, over MCP. It carried its own suite of automations over those devices, and the glue that made Anything2MCP fit it. Issue 49 lists the six gaps that glue works around, each one generic to any local MCP service that Anything2MCP wraps.

Item 3 is that nothing in the action registry removes a target or a stored secret. A host that wanted one gone edited the project's files and the store behind the engine's back, which nothing recorded and no policy decided.

## Decision

1. **The owner's direction.** A local service that serves devices over MCP stops carrying automations of its own. The automations of its devices live in Anything2MCP: an agent drafts, proves, publishes, and runs them there, and the service only serves its devices as an MCP server that Anything2MCP wraps through the MCP pack. What the service needs from Anything2MCP to do that is closed in Anything2MCP, generically, for every local service wrapped the same way, and never as code for one application. (Owner decision.)

   *What the builder inferred.* The direction reaches beyond this record: it is why the six items of issue 49 are worth building at all, and each later record for an item can cite this point instead of writing it again. "Generically" is taken from the issue's own words and from rule 9, so nothing in the product, its tests, or its file names names the service.

2. **Two actions, defined once.** `target.remove` (`anything2mcp target remove <target>`, the tool `a2m_target_remove`, `POST /api/v1/actions/target.remove`, the client method `target.remove`) and `secret.remove` (`anything2mcp secret remove <name>`, `a2m_secret_remove`, `POST /api/v1/actions/secret.remove`, `secret.remove`). Each is a row of the catalog, and its four faces are generated from it like every other action's. The issue called the second `vault remove`; it is `secret.remove`, because the glossary keeps one word for one thing, the stored item is a secret everywhere else (`secret.set`, `secret.request`), and the `vault` noun names actions on the vault's keys (`vault.rotate`), not on what it holds.

3. **What `target.remove` takes away.** The target's folder of drafts in the project the call is made from, file by file, and, where the target has published versions, its place among the published targets, so that none of its tools is served and a listener is told the tool list changed. The published versions stay in the store as records: a run, a trace, an approval, and the audit log name them, and [section 222](../spec/2-kernel/222-front-doors-and-the-local-engine.md) keeps published versions immutable. Publishing the target again serves it again. A folder that holds a link, a device, or a file the project leaves out is refused, `path_not_allowed`, before anything is recorded or removed: the removal never follows a link out of the project.

4. **What `secret.remove` takes away.** The secret stored under that name for the caller's person, and nothing of anyone else's: a secret another person stored is `not_found` for the caller, as it is to `secret.set`'s owner rule. Nothing reads the value back, and no output carries it.

5. **Who may.** `target.remove` needs the role `builder`, as the other actions on a project's drafts do; taking a published target out of service also needs `publisher`, asked of the policy engine at the call, so a caller who could not publish the target cannot unpublish it either (`not_granted`). `secret.remove` needs `admin`, the role of `secret.set`. An agent may remove what its role allows and what takes away nothing a person made: drafts that were never published, and a secret no sign-in names. This keeps [decision 0532](0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md)'s point 1: a removal grants and widens nothing.

6. **Which removals are a person's act.** A removal that takes a published target out of service, or a secret that a target's sign-in names (in a published version's compiled sign-in, or in the drafts' `auth.yaml` of the project the call is made from), is a person's act, as a publish is ([decision 0163](0163-a-persons-act-an-agent-asks-for-is-carried-out-on-a-page-of-the-person-surface.md)). An agent's call is answered `needs_person` with the page's link; a person at a terminal is asked for presence. The page says exactly what is affected, line by line: which version is in force and how many are kept, which tools stop being served, and which sign-in of which target uses the secret in which version. The press works out what is affected again, so a change between the page and the press is judged as it stands at the press. Nothing on the machine approves a removal but the person's press and the operating system's prompt.

7. **Recorded first and proven after (rule 3).** Each removal writes an audit entry before anything is taken away (`state: removing`, with what it will remove, what it affects, and whether the person carried it out) and a second once the store and the disk were read back and hold none of it (`state: removed`). If the first entry cannot be written, nothing is removed. If the read back finds what was removed held again, because a publish, a write of the target's folder, or a `secret.set` came between, the answer is `stale`/`removal_undone`, and the second entry is not written.

8. **A stored secret is removed through `a2m-auth`'s keeping**, by a new `StoredCredentials::remove`, for the person and the reference alone. This is the one change outside `a2m-actions`, kept to the smallest function the action needs.

## Consequences

- A host that wraps a local service removes what it set up through the same registry, policy, and audit as every other change, and an agent can clean up its own drafts without asking anyone.
- The engine has two more actions that remove; their MCP tools are destructive in MCP's sense ([decision 0523](0523-a-tool-list-carries-each-tools-output-schema-and-hints-true-in-mcps-sense.md)).
- A target removed while it had published versions leaves them in the store. Removing them for good is not designed; it would need its own record, because runs and approvals name them.

## Alternatives weighed

- **A new person need for "a person's act only when it affects something".** The dispatcher would decide it before the handler, from a question each action answers. It is cleaner in the dispatcher and costs a change to every face that reads the person need. `binding.promote` already asks inside its handler when it must, and the two removals do the same.
- **Refusing a removal that affects something, instead of asking the person.** Safe, and it would send the host back to editing files behind the engine, which is the gap.
- **Deleting the published versions too.** It would leave runs, traces, and approvals naming versions that no longer exist, and change what [section 222](../spec/2-kernel/222-front-doors-and-the-local-engine.md) says is immutable.
