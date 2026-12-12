# Pull request 58 folded into the event streams

**Date:** 2026-12-12

## State at the end

Pull request 51, the event streams and the stable address, also holds the parts of pull request 58 it lacked, and decision 0533 is extended with them (points 4, 9, 10 and 11). Pull request 58 read the same streams with a reader of its own, written at the same time, under decision number 0547, which pull request 54 had taken by then; it is closed with what was taken said on it.

## Done

- **Two limits for a stream.** `max_stream_bytes` (64 MiB) bounds the bytes of an event stream up to its answer, notifications, comments and framing with them; `max_message_bytes` still bounds each message, now checked on the message being read before it ends (`Reader::held`), so that one data line that never ends is stopped at the smaller limit. Before, one limit served both.
- **`max_tool_pages`**, a setting where the limit on the pages of a tool list was a constant of 200; the cursors seen are kept as digests. A list past it is a stop that names the limit and not the server's cursor.
- **A notice on the stream of an HTTP answer has the tool list read again.** The driver had read a notice only on a connection that gives notice whenever it is sent, which HTTP does not, so the notice the client kept was never used: decision 0533's point 3 held only for a local program. The test stand now sends the notice first on the stream of an HTTP session's next answer.
- **A session only from a successful answer**, never from a refusal, an error, another request's answer, or a stream that ended first.
- **`text/event-stream` read in any case.** Found by the new client tests, written with the type in capitals as pull request 58's were: against the old comparison all three failed.
- Section 226 names 30 pack settings, and `tools/test_contracts.py` counts them; the kept contract of 0.1.0 is unchanged, and `tools/contracts.py check` finds the addition no break.

Proven by three new tests in `tests/event_stream.rs`, the notice test failing with the driver's old rule put back, and three in `src/client/stream_tests.rs` against a loopback server.

## Learned

- A rule written in a decision can be held by no code at all: the client kept the notice from an HTTP stream, and the driver never asked for it there. A test of the rule as a person would see it, a call of the changed tool stopped, is what showed it.

## Noticed, not acted on

- Over HTTP a notice sent between two requests is still never heard, since the pack opens no stream of its own; the age check, `list_max_age_ms`, stays for that.

## Decided without the owner having read it

The extension of decision 0533.

## Next

Pull request 51 lands; then the stacked branches of issue 49's later gaps.
