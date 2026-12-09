# 0538. An MCP call names its run and the chain it acts for in its `_meta`, as a label

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** `PrincipalChain` and `StepInput::chain` in the provider contract (`crates/a2m-provider/src/driver.rs`), additive; `JobSpec::chain` (`crates/a2m-engine/src/job.rs`), filled by the runner from the run's row (`crates/a2m-actions/src/runner.rs`); the MCP pack's `tools/call` request (`crates/a2m-pack-mcp/src/driver.rs`, `src/client.rs`); the MCP test stand keeps each call's `_meta`; [spec section 304](../spec/3-packs/304-the-mcp-pack.md); the crate's [design](../architecture/crates/a2m-pack-mcp.md); the [roadmap](../plan/roadmap.md#wrapping-a-local-service-issue-49), row WL10.

## Context

The owner's direction is as [decision 0537](0537-an-mcp-mapping-sorts-an-upstreams-error-codes-into-the-engines-failure-classes.md) records it: a local MCP service carries no automation suite of its own, and Anything2MCP closes, generically, each gap that made it keep glue. This record closes item 10 of issue 49.

A wrapped service keeps its own audit: who leased a device, who pressed what. Today every call Anything2MCP makes reaches it as one anonymous client, so the service's record cannot say which run, or which person and agent, a press was for, and a person reading both logs cannot join them. [Decision 0532](0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md), point 7, says every decision and audit record carries the chain from the person through each agent to the call; this carries the same chain across to the upstream's record.

**Alternatives weighed.**

- *A `_meta` object on each `tools/call`, under keys prefixed `anything2mcp/`* (chosen). `_meta` is the protocol's place for what is about a request rather than its arguments; a server that does not read it is unaffected, and a tool's schema is not touched.
- *Extra tool arguments.* Rejected: a tool's definition is pinned by its digest in the mapping, and an argument would change what the call does.
- *An HTTP header.* Rejected: it reaches only the HTTP transport, not `stdio`, and is lost by a proxy.
- *The chain on `PrepareContext`.* Rejected: a surface's session is shared by the steps of a run and could be shared by more; the chain belongs to the step, and `StepInput` already has the one constructor every caller uses, so the field is additive.

## Decision

1. **Every `tools/call` the MCP pack sends carries `_meta`** with two members: `anything2mcp/run_id`, the run's id as text, and `anything2mcp/principal_chain`, a list from the outside in: `{"kind": "person", "id"}`, then one `{"kind": "agent", "id"}` per agent link, then `{"kind": "client", "label"}`, then `{"kind": "tool", "name"}`, the served tool the call was made for. A step that is given no chain (an offline replay, a test) sends the run id alone. `tools/list` and the handshake carry none: they act for no run.
2. **It is a label, never authorization.** Nothing in Anything2MCP reads it back, and the upstream must not decide by it: an MCP client can write any `_meta`. Whether a call may happen is decided before it is sent, by the decider ([decision 0532](0532-agents-never-authorize-themselves-and-every-served-mcp-server-enforces.md), point 2). The pack's documentation and the stand say so.
3. **What it holds is what the run row already holds.** The person is the run's principal; the client label is what the caller's client said of itself, untrusted, passed through the redactor so a secret pasted into it never leaves; the tool is the served tool's name. No secret value, no argument, no grant is in it.
4. **No agent link is sent yet.** Agents on one machine are not told apart until package AZ2; until then the list has no `agent` entry, and the anonymous agent of the user is not invented as one. When AZ2 lands, the runner fills `PrincipalChain::agents` and the pack sends them unchanged.
5. **The contract change is additive.** `StepInput` gains `chain: Option<&PrincipalChain>`, `None` from `StepInput::new` and set by `with_chain`; `JobSpec` gains `chain: Option<PrincipalChain>`, which the engine hands to every step of the job. No pack but the MCP pack reads it.

## Consequences

- A local service can record, beside each press, the run and the person it was for, and a person can join its log to the run's trace by the run id.
- The upstream learns the person's principal id and the client's label. Both are already in the trace a person reads; neither is a secret, and the label is redacted. A person who does not want the upstream to know them by id has no switch yet; a mapping-level opt-out can be added when one is asked for.
- Proven by `crates/a2m-pack-mcp/tests/principal_chain.rs` (the stand keeps each call's `_meta`: the run id and the chain, person, two agents, client, tool, in order, and nothing else; a step with no chain sends the run id alone), `crates/a2m-engine/tests/contract.rs` (every step of a job is given the chain the job names), and the product test `an_mcp_server_is_read_through_the_mcp_pack` (two runs, two run ids, the chain person, client, tool).

## Would reopen it

- AZ2, which adds the agent links.
- An upstream that needs the chain signed, to trust it as more than a label; that is a capability of decision 0532, point 8, not this.
