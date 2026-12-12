# 0547. Read one bounded reply from an MCP POST

**Status:** Accepted. Design decision. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

## Context

The client offered both JSON and an event stream in Accept, then discarded the stream. A conforming upstream could therefore fail on the first handshake. A post carrying a write could succeed upstream yet leave the engine uncertain about its outcome.

## Decision

Choose the reader from each POST's response type. Keep the original deadline across all chunks and notices. Read through the first complete reply and require the original request ID. Only a matching successful reply may establish the session. Drop a partial stream without replay or reconnection. An HTTP tool-list change notice triggers a fresh comparison. Keep the existing age check because notifications between requests can be missed.

Count bytes of individual messages and of the stream separately. Keep only a digest of each previous cursor to detect cycles as the number of allowed pages grows. The pack manifest owns both new limits. These settings cannot grant access to a tool.

## Alternatives and consequences

Buffering the entire stream would wait forever on a server that keeps the connection open. A separate proxy would add another credential boundary. The pack already owns request outcomes, so it handles the framing. No new dependency or kernel interface is needed. Reopen this decision if a caller needs server requests, background notifications or resumable streams. Those require independent rules for authority and recovery.
