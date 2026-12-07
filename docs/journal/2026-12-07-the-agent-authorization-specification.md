# The agent authorization specification

**Date:** 2026-12-07
**Session:** one agent, continuing the session of 2026-12-06. The owner gave a short specification, "Agent Authorization & Permission Management, v0.1", with no other words.

## What happened

- **The direction is recorded** as [decision 0532](../decisions/0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md). Points 1 and 2 are the owner's: agents request and never authorize themselves, and every MCP server Anything2MCP serves enforces through the one decider, with the specification's acceptance criteria as the target. Points 3 to 8 say how: the decision core stays the policy crate's own evaluator (decision 0082), grants gain an expiry, environments, and a delegation flag, each agent on one machine can be registered as a principal of its own, delegation never widens and revoking a link ends every link below it, every record carries the chain, and a network capability is a token of minutes bound to one served server.
- **The audit** ([agent authorization review](../reviews/agent-authorization-review-2026-12-07.md)) takes the specification part by part. Most of it was already designed and much built, and approvals are stricter than it asks. Four gaps: agents on one machine are one principal; no agent-to-agent delegation; grants have no expiry, environment, or delegation flag; capabilities exist only in held network packages.
- **Seven packages** in the [roadmap](../plan/roadmap.md#agent-authorization-decision-0532), AZ1 to AZ7, and their rows in the build order's line. Sections 212, 214, and 215 name what is designed and not built.

## Inferred, for the owner to correct

That the specification is for Anything2MCP; that "every MCP server" means every server the engine serves, not an outside server it calls through the MCP pack; that its boxes are roles one engine holds on one machine; that the first release's scope is unchanged; and that its named services are kinds of system, by rule 9.

## Not done

No code was written for it. The launch plan's gate G4, package AD2 (`demo.run`), is still not started.

## Next

Build package AD2 (`demo.run`) first: it blocks the launch planned for 12 January ([launch plan](../plan/launch.md), gate G4). Then AZ1, a grant's expiry, environments, and delegation flag in `a2m-policy`, with its policy test table and the break listed in `contracts/next-breaks`. Both change `a2m-actions`, so they are taken one after the other.
