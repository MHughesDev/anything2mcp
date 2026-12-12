# 2026-12-09: Wrapping a local service: event streams and a stable address

**Session:** one builder, on the branch `claude/mcp-sse-and-stable-address`, given items 1 and 2 of issue 49 by a lead. The owner's direction behind the issue: a local MCP service carries no automation suite of its own, and Anything2MCP wraps it. It is written down in [decision 0533](../decisions/0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md), with what was inferred.

## State at the end

The MCP pack reads an answer sent as an event stream, which the reference servers send by default, and reaches a local service whose port changes through the discovery file it writes, once the service proves it holds the key the target pins. Packages WL1 and WL2 are done; the six gaps of issue 49 are rows WL1 to WL6 of the [roadmap](../plan/roadmap.md#a-local-service-wrapped-by-anything2mcp-issue-49).

## Done

- **WL1** ([decision 0533](../decisions/0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md)). The pack's own event-stream reader (`src/sse.rs`) and the client's reading of a stream up to the response whose id is the request's, within `max_message_bytes` and the step's deadline. Notifications before the response are dropped, but for the notice that the tool list changed; a stream that ends first is `connection_lost` with its fate unknown, so a write is reconciled before it is sent again. The stand answers with event streams when switched on, with two new faults, `cut_stream` and `pad_stream`. Proven by `tests/event_stream.rs` (five tests) and the stand's own test.

- **WL2** ([decision 0534](../decisions/0534-a-local-service-is-reached-through-a-discovery-file-it-writes-and-proves-by-a-pinned-key.md)). A surface named `discovery:` and the absolute path of the service's discovery file, pinning its Ed25519 key under `service_identity`; neither changes with the port, so the compiled target does not. Every prepare reads the file (`version` 1, `url`, `service_identity`, at most 4 KiB), takes the address only as plain `http` to a loopback IP address, compares the key, and has the program there sign `anything2mcp-proof:1`, its origin, and a fresh challenge, at `/.well-known/anything2mcp-proof`, before any MCP request. Four new failure codes and the desktop pack's `service_not_running`, all unsent; the lint rule `mcp.service_unpinned`; an environment that gives such a surface a plain address is refused at prepare. Weighed against an endpoint the person registers once, which the person would register again at every port move, against TLS with a pinned key, and against a shared secret. `ring`, already in the tree through `rustls`, checks the signature. The stand serves the proof when started as a service, and as a relay that signs over another origin. Proven by `tests/service.rs` (eleven tests, with the stand counting what reached it).

## Learned

- The kernel needed nothing for WL1: a stream cut before its response is the same fate as a connection lost after a write was sent, and the handle and the ledger already reconcile it. The new reader is the only new part.
- WL2 needed no change outside the pack either: a surface's address is opaque text to the compiler, the compiled target, and the engine's destinations, so `discovery:` and a path is a place like any other, compared whole. The brief's crates `a2m-core` and `a2m-files` were left untouched.
- The pack had nowhere to put a server's progress: the provider contract passes nothing to a caller in the middle of a step. Dropping progress costs nothing today; a long upstream call shows nothing to its person until it ends.

## Noticed, not acted on

- The pack's lint sees a surface's own address, not an environment's address for it, so an environment that gives a surface pinning a key a plain address is caught at prepare (`not_granted`), not at compile. A kernel check of environment addresses against what a pack accepts would catch it earlier for every pack.
- The proof and the requests after it go over separate connections: a program that takes the port between them receives that prepare's requests. Recorded as residual in decision 0534; a proof bound to the connection needs TLS with a pinned key.

- `lib.rs` of the pack listed a local server program on Windows as not built; it has been built since decision 0250. Corrected in passing.

## Decided without the owner having read it

Decisions 0533 and 0534.

## Next

WL3 and WL4, which another builder holds. A local service that wants to be wrapped this way follows the contract in spec section 304, "A local service named by its discovery file".
