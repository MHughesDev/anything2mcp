# 0524. A listener is told that its tool list changed, and only the stateless revision declares it

**Status:** Accepted. Design decision, taken on 2026-12-01 by a builder, on an audit of the MCP endpoint against revisions 2025-11-25 and 2026-07-28. The owner had not read this record when it was written. Any agent may supersede it with evidence.

**Date:** 2026-12-01

**Changes:** [section 222](../spec/2-kernel/222-front-doors-and-the-local-engine.md) ("When a list changes", "A tool a drift stopped"); `subscriptions/listen` and the capabilities in `a2m-mcp`; `Kernel::tool_list_changes` in `a2m-actions`; the crate designs of `a2m-mcp` and `a2m-actions`.

## Context

Roadmap package PS3 asks that a connected client hear of new tools when a version of a target is published. Section 222 already said a door declares `listChanged` where a connection can carry a notification, and that a lifted drift mark is not told "because the door keeps no session". The endpoint declared `tools: {}` in both revisions, and `subscriptions/listen` acknowledged `toolsListChanged` as nothing.

The MCP tools page (revision 2026-07-28, "List Changed Notification") says a server that declared `listChanged` SHOULD send `notifications/tools/list_changed` to clients that opened a `subscriptions/listen` stream with `toolsListChanged: true`, tagged with `io.modelcontextprotocol/subscriptionId`. Revision 2025-11-25 sends the same notification on a standing stream: the session's GET stream, or a response stream of a request in flight. This server keeps no session and serves no GET stream (decision 0478 left `resources/subscribe` unserved for that reason), so a handshake-revision client has nowhere it could be told.

## Decision

1. **The stateless revision declares `tools.listChanged: true`** in `server/discover`, and honours `toolsListChanged: true` in `subscriptions/listen`: the acknowledgment names it, and the stream sends `notifications/tools/list_changed`, tagged with the subscription, each time the caller's list changes. A `toolsListChanged` that is neither true nor false is refused with -32602. The stream stays open while it follows a tool list, until the reader closes it.
2. **The handshake revision does not declare it.** `initialize` keeps `tools: {}`: no stream of that revision lasts beyond its request, and a capability is named only when it is served. A client of that revision sees a change by the digest of each tool, or by listing again, as before.
3. **What may change a list is said by the kernel, and what did change is decided by listing.** `Kernel::tool_list_changes` gives a counter that rises when a version of a target is made current (`version.publish`, `version.rollback`) and when a drift mark is kept or lifted. On each rise the stream makes the caller's list again, through the same dispatch `tools/list` uses, and tells the client only when that list differs from the one before; the first is made before the acknowledgment, so a publish after it is never missed. A list is the caller's own, by toolset and by what the caller may see, so no change of another's is told, and a lifted mark that leaves the list as it was is not told.
4. **A toolset's members and a policy change** are not yet among the rises: on one machine the endpoint serves the built-in toolsets only, whose members never change while it runs. A named toolset on a server adds its own rise when it is built.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Tell every listener on every rise, without listing again | Each canary's pass lifts marks and would tell every client to list again for nothing; and a publish of a target a caller cannot see would be told to it |
| Declare `listChanged` in both revisions | The handshake revision has no stream this server keeps; declaring it would promise notifications that are never sent |
| Serve the handshake revision's GET stream for this alone | A standing stream per session is the state this server was built without (decisions 0130 and 0478); the digest already lets such a client see a change |
| Poll the list on a timer in each stream | A fixed wait where a named condition exists; the kernel knows when a version is made current |

## Proof

`a_listener_connected_before_a_publish_is_told_that_its_tool_list_changed` in `a2m-mcp`: a listener of the stateless revision is acknowledged with `toolsListChanged`, a new version of the `example` target is published, the listener is sent `notifications/tools/list_changed` with its subscription's id, and the list then names the new version. The checklist holds `server/discover` to `tools.listChanged: true` and `initialize` to none; a listen that asks for tool lists in a form that is not a truth value is refused. The product's watch test holds the acknowledgment of a listen for a resource and tool lists together.

## What would reopen it

A server that keeps sessions, where the handshake revision's stream can carry the notification; or a measure showing that listing again on each rise costs a caller more than a spurious notification would.
