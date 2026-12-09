# 0533. The MCP pack reads an answer sent as an event stream, up to its response

**Status:** Accepted. A design decision any agent may supersede with evidence. Supersedes in part [decision 0109](0109-the-mcp-pack-as-building-it-settled-it.md): its point that an answer sent as an event stream is `unknown_variant`/`unexpected_status`. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** `crates/a2m-pack-mcp/src/client.rs` and the new `src/sse.rs`; the MCP test stand's HTTP form (`targets/example-mcp`); [spec section 304](../spec/3-packs/304-the-mcp-pack.md) and the crate's [design](../architecture/crates/a2m-pack-mcp.md).

## Context

**The owner's direction, in this record's words.** A person who runs a local MCP service, one that serves devices or programs on their own machine to agents, should not have to build an automation suite into that service. The automations live in Anything2MCP: the service serves what it has over MCP, Anything2MCP wraps it through the MCP pack, and the whole life of an automation, from draft through verification, publish, and runs to noticing that the service changed, is Anything2MCP's. What that service carries today to make up for gaps in the MCP pack is to go, gap by gap. Issue 49 of the repository lists six gaps, each generic to any long-lived local service wrapped through the pack; this record closes the first, and each of the others is a package of its own. Inferred, for the owner to correct: that "Anything2MCP owns the lifecycle" changes no rule and no gate, so every write still waits for its approval as it does today; and that the gaps are closed in the issue's order, one package each.

The protocol's Streamable HTTP transport lets a server answer a POSTed request either with JSON or with `text/event-stream`: a stream of server-sent events that may carry notifications and requests of the server before the one response, and then ends. The reference SDKs answer with a stream by default. The pack's client asked for both forms in its `Accept` header and read no body when the answer was a stream, so a server that answers so could not be wrapped; the workaround in the field is a second listener on the service that answers plain JSON.

**Alternatives weighed.**

- *Ask for JSON only* (`Accept: application/json`). The protocol requires a client to accept both, and a server may refuse a request that does not; the reference servers answer `406`.
- *Read the stream with an outside crate.* The pack's client is its own so that it can say of every failure whether the request left ([decision 0108](0108-an-upstream-mcp-server-is-reached-only-through-a-pinned-mapping-by-a-client-of-the-packs-own.md)), and the event-stream format is a page of the HTML standard: a reader of about a hundred lines, tested against every line ending and every place a chunk can split.
- *Resume a broken stream* with `Last-Event-ID` on a `GET`, as the protocol allows. It depends on the server having kept the events, and a server that did not resumes with a gap no client can see. Reconciling is already the rule for a write whose answer was lost (rule 3), and a read can simply be read again. Not built; see "Would reopen it".
- *Read the stream to its end* (chosen in part). The response ends the read: what follows it on the stream answers nothing the client asked.

## Decision

1. **An answer with status 200 and the type `text/event-stream`, to a request, is read as an event stream** in the form the HTML standard gives: lines ended by a line feed, a carriage return, or both; a blank line ends an event; `data` lines join with a line feed; a line that starts with a colon is a comment; a byte-order mark at the start is dropped. `id` and `retry` are read and dropped.
2. **The response whose id is the request's ends the read,** and the rest of the stream is closed unread. The response is then handled as one that came as JSON: its result, or its protocol error.
3. **What comes before it is read and dropped, with these rules:**
   - An event with no data primes a stream for resumption, and is skipped.
   - A notification is dropped. Progress is the server's own account of its work: the engine passes nothing to a caller in the middle of a step, a progress message's text is the server's words, which no failure quotes, and a notification never moves the step's deadline. The notice that the tool list changed is kept: the list is read again before the next call, as on a local program's connection.
   - A request from the server is dropped, as it is over a program's standard streams: the pack serves no client-side feature. A server that waits for its answer runs into the step's deadline.
   - Anything else is a stop with no rule (rule 7), `unknown_variant`/`unexpected_status`, its fate unknown: data that is not JSON, bytes that are not text, an event of another type than `message`, or a response to another request.
4. **The stream's bytes up to the response count against `max_message_bytes`,** notifications with them. A stream longer than the limit is `unknown_variant`/`unexpected_status`, its fate unknown.
5. **A stream that ends, or breaks, before its response is `transient`/`connection_lost`, its fate unknown.** The request left, and whether the server carried it out is not known. For a write, the driver's handle makes it `possible_commit`/`no_confirmation`, and the engine reconciles before anything is sent again, as for any write whose answer was lost: by the read-back for a record with a key, by the lookup with its stamp for one the server names. The stream is never resumed.
6. **The step's deadline covers the whole stream.** A stream still open at the deadline is closed, which is how a request is cancelled over HTTP, and the step is `transient`/`timeout`, its fate unknown.
7. **An event stream on any other answer is not read:** a notice is answered with no body, and a status other than 200 is judged by its status alone.
8. **The test stand answers with an event stream when a test switches it on** (`Control::answer_with_event_streams`): an event that primes the stream, a comment, a progress notification before the answer to a tool call, and the answer with its lines ended in a carriage return and a line feed. Two faults apply to it: `cut_stream` commits the work and ends the stream before the answer, and `pad_stream` sends a log message of a given size before it. `Control::streamed` counts the notifications that went before an answer. A `delay` sends the stream's start at once and the answer after the delay.

## Consequences

- A local or remote MCP server that answers with event streams, as the reference SDKs do, can be wrapped; the second listener a service kept for plain JSON is not needed.
- No failure code is added: every stop is one the pack already declared, and the manifest is unchanged.
- Proven by `tests/event_stream.rs` of the pack: a read, a write with its read-back, a progress notification before each answer, a stream cut before a write's answer that is reconciled by its stamp and sent once (the stand counts one call and one write), a stream longer than the limit, and one open past the step's time, which ends at the deadline. The reader's own tests cover every line ending and every split. The stand's own test checks its streams over the wire.
- Over HTTP the pack still opens no stream of its own (`GET`), so a server's notice that its list changed is heard only on the stream of an answer; the list is still read again before every write and when it is older than `list_max_age_ms`.

## Would reopen it

A server that a person needs to wrap and that streams a call's answer for longer than its steps may wait, so that resuming a broken stream would spare a call; or a client-side feature, such as elicitation, that a mapped tool cannot work without.
