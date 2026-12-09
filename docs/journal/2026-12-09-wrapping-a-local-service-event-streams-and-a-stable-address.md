# 2026-12-09: Wrapping a local service: event streams and a stable address

**Session:** one builder, on the branch `claude/mcp-sse-and-stable-address`, given items 1 and 2 of issue 49 by a lead. The owner's direction behind the issue: a local MCP service carries no automation suite of its own, and Anything2MCP wraps it. It is written down in [decision 0533](../decisions/0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md), with what was inferred.

## State at the end

The MCP pack reads an answer sent as an event stream, which the reference servers send by default. Package WL1 is done; the six gaps of issue 49 are rows WL1 to WL6 of the [roadmap](../plan/roadmap.md#wrapping-a-local-service-issue-49).

## Done

- **WL1** ([decision 0533](../decisions/0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md)). The pack's own event-stream reader (`src/sse.rs`) and the client's reading of a stream up to the response whose id is the request's, within `max_message_bytes` and the step's deadline. Notifications before the response are dropped, but for the notice that the tool list changed; a stream that ends first is `connection_lost` with its fate unknown, so a write is reconciled before it is sent again. The stand answers with event streams when switched on, with two new faults, `cut_stream` and `pad_stream`. Proven by `tests/event_stream.rs` (five tests) and the stand's own test.

## Learned

- The kernel needed nothing for WL1: a stream cut before its response is the same fate as a connection lost after a write was sent, and the handle and the ledger already reconcile it. The new reader is the only new part.
- The pack had nowhere to put a server's progress: the provider contract passes nothing to a caller in the middle of a step. Dropping progress costs nothing today; a long upstream call shows nothing to its person until it ends.

## Noticed, not acted on

- `lib.rs` of the pack listed a local server program on Windows as not built; it has been built since decision 0250. Corrected in passing.

## Decided without the owner having read it

Decision 0533.

## Next

WL2, a stable target address, on this branch.
