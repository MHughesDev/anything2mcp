# 0506. Tools live in the engine, and the product adds nothing to a client but its own entry

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this direction, and this record states it in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It sharpens point 1 of [decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md) (one MCP server that builds tools and serves them).

**Date:** 2026-11-28

**Changes:** SCOPE.md (a "does not" row, kind: choice); the README's "How it works"; spec sections [221](../spec/2-kernel/221-the-tool-surface-agents-see.md) and [222](../spec/2-kernel/222-front-doors-and-the-local-engine.md).

## Decision

1. **The product creates no connector and no MCP server in any client.** A client sees one server, `anything2mcp`, whose tool list grows as tools are published. The client's own list of servers never changes by itself.
2. **The only change to a client's configuration** is the one `anything2mcp` entry, written by a plugin's install or by `client.connect` after the person has seen the change. No other code path of the engine writes a client's configuration file, and a test holds this.
3. **Tools are hosted by the engine,** on the machine where it runs: the agent's machine in the solo shape, the person's own server in the home-server shape, or a vendor's cloud container only when the engine itself was started there ([decision 0507](0507-in-a-cloud-agents-container-the-engine-builds-and-tries-and-writes-only-at-a-granted-level.md)). A tool reaches what that machine reaches and nothing else.
4. **No background process drafts or publishes tools.** Tools come only from the build flow, and are published only by a person, or at an autonomy level a person granted ([decision 0505](0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md)).

## Alternatives

| Alternative | Why not |
| --- | --- |
| One client entry per wrapped system | Every publish would change the person's client configuration; one server's list already grows |
| Let the engine refresh a client's file when tools change | A program that rewrites another program's configuration unasked is what rule 5's openness forbids in spirit |

## Revisit if

A common client cannot see a server's tool list change without a restart; then the list-changed notification is the fix, not a second entry.
