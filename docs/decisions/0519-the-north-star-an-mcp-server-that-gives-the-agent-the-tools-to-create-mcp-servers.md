# 0519. The North Star: an MCP server that gives the agent the tools to create MCP servers over the software a person already uses

**Status:** Accepted. Owner decision, taken on 2026-12-01 in conversation. The wording is the lead's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It **restates** the North Star of [decision 0277](0277-the-north-star-an-agent-uses-the-software-a-person-already-has.md), whose reason stands, and sets three consequences. Only the owner changes it.

**Date:** 2026-12-01

**Changes:** AGENTS.md's North Star and its description of the product; the README; the documentation's structure; the roadmap, which gains the package that serves each wrapped system as its own MCP server.

## Context

Decision 0277 said what the product is for: a person's agent can act on their machine and cannot yet use most of the software there, and Anything2MCP closes that gap from the person's side. Decision 0496 then made the agent the front door. The owner, reading the repository as a newcomer would, found that the documents still presented a developer's toolkit governed by a rulebook, and stated the product in one line: an MCP server that gives your agent the tools to create other MCP servers, overlaying the interaction a person already has with a piece of software or a system.

## Decision

1. **The North Star.** Anything2MCP is an MCP server that gives a person's AI agent the tools to create MCP servers over the software and systems that person already uses. For the agent, it overlays the interaction the person already has with that software: what the person can see and do there, the agent can then do through tools, deterministically, verified, and with the person's approval. Every piece of work is weighed against it, as 0277 said: how much software it brings within reach, how little the person must do, and how far the tools can be trusted.
2. **Each wrapped system becomes its own MCP server.** Today every tool an agent builds is served by the one Anything2MCP server, in its toolsets. The next build serves each wrapped system as an MCP server of its own, one entry in an agent's list of servers, with the tools of that system alone, through the same engine, the same policy, and the same approvals. It is a new way to serve what is built, not a second program.
3. **The documents lead with the product.** The front of the repository and of `docs/` speaks to a person and their agent: what the product is, how to start, how it keeps them safe. Design records, the journal, research, and reviews stay, as the project's memory, and are marked as contributor material. What is not in force and not memory leaves the tree and stays in its history: the archive of the first design and the spikes.
4. **What stays.** The ten rules, the kernel and packs, the gated runtime of 0496, and every decision record. The builders' rules govern how the project is built and tested; they are not presented to users, or to users' agents, as product behaviour.

## What was inferred

- "Create other MCP servers" is read as a promise that each wrapped system can be connected as a server of its own, which the product does not yet do, so it becomes the next build rather than a claim.
- "Delete files that should not be there" is read as the archive and the spikes, which the rules already treat as not in force and throwaway; their links become links into the history, so no evidence is lost.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep the wording "builds MCP tools" and drop "servers" | The owner's line names servers, and a server per system is how a person thinks of what they connect an agent to |
| Generate a separate program per wrapped system | Every guarantee lives in the one engine: its ledger, policy, approvals, and vault; a copy per system would split them |
| Move every record out of `docs/` | The records are the project's memory and are linked from code and from each other; marking them is enough |
