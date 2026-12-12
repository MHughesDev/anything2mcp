# 2026-12-09: Wrapping a local service: error classes, the chain, and screen models

**Session:** one builder, on the branch `claude/mcp-screens-and-classes`, made from `claude/mcp-sse-and-stable-address` (WL1 and WL2, not yet merged) and given items 9, 10, 7, and 6 of issue 49 by a lead. The owner's direction behind the issue, in this builder's words: a local MCP service that serves the devices and programs of a person's machine carries no automation suite of its own; Anything2MCP owns the life of those automations and wraps the service through the MCP pack, and every gap that made the service keep glue is closed here, generically. The base branch's rename of `service_key` to `service_identity` was merged in during the session.

## State at the end

The MCP pack sorts an upstream's own error codes into the engine's classes, names the run and the chain it acts for in every call's `_meta`, and checks a screen model against the tree a step reads before it acts through one of the screen's elements. Packages WL9, WL10, and WL7 are done; WL6 is done for the MCP pack and still needs design for the desktop and device packs.

## Done

- **WL9** ([decision 0537](../decisions/0537-an-mcp-mapping-sorts-an-upstreams-error-codes-into-the-engines-failure-classes.md)). A mapping's `errors` sorts codes into `busy`, `drift`, and `policy` (`upstream_busy`, `upstream_drift`, `upstream_refused`); an unsorted code stays `rejected`. The stand's fault `tool_error`. Tests: `tests/error_classes.rs`.
- **WL10** ([decision 0538](../decisions/0538-an-mcp-call-names-its-run-and-the-chain-it-acts-for-in-its-meta-as-a-label.md)). `anything2mcp/run_id` and `anything2mcp/principal_chain` in every `tools/call`'s `_meta`, a label and never authorization. Outside the pack, additively: `PrincipalChain` and `StepInput::chain` in `a2m-provider`, `JobSpec::chain` in `a2m-engine`, filled by the runner in `a2m-actions`. Tests: `tests/principal_chain.rs`, the engine's contract test, and the product test of the MCP pack.
- **WL7 and the MCP part of WL6** ([decision 0539](../decisions/0539-a-screen-model-sits-on-an-upstreams-ui-tree-read-tool-and-a-step-checks-it-before-it-acts.md)). Screen models in `screens/`, the step `check_screen`, the structural fingerprint, the strict locator in the mapping's `locator` argument, and `screen_changed`. The stand's order-entry window. Tests: `tests/screens.rs`.

## Learned

- A step refers to one piece of knowledge, so the screen's check had to be a step of its own: inside the act, a drift would have marked either the screen or the tool, never the right one each time.
- The pack's own guard caught the fixture: the screen's read tool takes one string, so it is not called until its mapping says `free_text: false`.
- A fingerprint that leaves out names cannot see a renamed control; the strict count of the element's locator does. The two answer different questions: is the step's own control there once, and did the screen change elsewhere.

## Noticed, not acted on

- The provider contract has no channel for a warning, so "changed elsewhere" is recorded in how the step was done, in the trace, not in the run's result.
- No drafter writes a screen model from a read tool's tree; a person writes it and copies the fingerprint a run records.

## Decided without the owner having read it

Decisions 0537, 0538, and 0539.

## Next

WL6 for the desktop and device packs. AZ2, which gives the chain its agent links.
