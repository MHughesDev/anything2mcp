# Reading replies from upstream MCP servers

**Date:** 2026-12-12

## Plan

The previous session left a runtime follow-up. The owner now needs agents to use more upstream servers, including those returning streamed answers. I infer that a server should be able to choose either advertised response type per POST. Test the bet in decision 0108 that the pack can own the wire and preserve what is known about a sent call. Keep this inside a2m-pack-mcp. An adapter that buffers to EOF would need another endpoint and would stall on an open stream. Prove framing, session continuity, resource bounds and failure handling with a loopback stand and the existing JSON and standard stream tests.

## What happened

Package 8.2 now accepts a streamed POST reply. The old client advertised the format but discarded the body. It also installed a session header before validating the answer. The new client checks the request ID and successful result first. A notice can invalidate the list during a POST. The age check still covers gaps. Two settings bound stream traffic and pagination. Cursor cycle detection keeps fixed-size digests.

## Learned

The pack can handle both formats on one session without changing the kernel. The loopback test leaves the last stream open and the client still finishes. The parser tests split a reply at every byte. The Linux pack suite passed with default features (77 tests) and TLS (79 tests). A separate scratch check used a Python MCP server with simulated devices, listed 51 tools and read four devices. It did not exercise a person's sign-in or operate hardware.

## For the owner

[Decision 0547](../decisions/0547-mcp-post-replies.md) is a design decision. The stream limit counts notices and framing as well as data. No background listener, server-initiated requests or automatic resumption.

## Next

Verify discovery through the sign-in flow using an isolated account on the test stand.
