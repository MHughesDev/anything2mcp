# 0539. A screen model sits on an upstream's UI-tree read tool, and a step checks it before it acts

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** the file kind `screen` in `screens/` for `mcp` surfaces, its compiled section, the reading of a tree, its fingerprint, and the strict match of a locator (`crates/a2m-pack-mcp/src/screens.rs`); the mapping entry's `locator` and the binding's `screen` and `element` (`src/mapping.rs`, `src/lower.rs`); the step kind `check_screen` and the driver's check and locator (`src/driver.rs`); the failure code `screen_changed` and the lint codes `mcp.screen_binding` and `mcp.screen_invalid`; the MCP test stand's order-entry window (`targets/example-mcp/src/screen.rs`); [spec section 304](../spec/3-packs/304-the-mcp-pack.md); the crate's [design](../architecture/crates/a2m-pack-mcp.md); the [roadmap](../plan/roadmap.md#wrapping-a-local-service-issue-49), rows WL6 and WL7. No kernel crate changes.

## Context

The owner's direction is as [decision 0537](0537-an-mcp-mapping-sorts-an-upstreams-error-codes-into-the-engines-failure-classes.md) records it: a local MCP service carries no automation suite of its own, and Anything2MCP closes, generically, each gap that made it keep glue. This record closes items 7 and 6 of issue 49 for the MCP pack.

A service that serves the screens of a person's machine offers a tool that reads a window as a UI tree and tools that act on one of its controls. Today a binding can only pass such a tool arguments it writes itself: the control's locator would live in the binding, against rule 8, and nothing would notice that the window changed until a press landed on the wrong control or on none. Item 7 asks for screen models over the read tool, with the locators in the model and a strict locator argument; item 6 asks for a structural fingerprint, computed by Anything2MCP from the tree and never from the upstream's own version, checked before the step, with `screen_changed` and the existing drift marks.

**Alternatives weighed.**

- *A step of its own, `check_screen`, before the act, that reads the screen and refers to the screen's model* (chosen). A drift it finds marks the screen, so the engine stops every binding that relies on that screen ([decision 0380](0380-a-drift-marks-the-knowledge-it-was-seen-in-and-stops-every-binding-that-relies-on-it.md)); a change to the act's tool still marks the tool's mapping entry.
- *The check inside the act's `call_tool`.* Rejected: a step refers to one piece of knowledge, so a drift would mark either the screen or the tool, never the right one each time.
- *Stopping on any change of the fingerprint.* Rejected: issue 49 asks that a change elsewhere be a warning on a run that goes on, and a fingerprint that stops every step whenever any control moves would stop the runs that most need to go on.
- *Trusting the upstream's version stamp, or its own element ids, as the fingerprint.* Rejected by the issue and by rule 7: the upstream's word is not evidence about itself.
- *Falling back to text or a position when the locator matches nothing or several.* Rejected: rule 8, and the issue's own words.

## Decision

1. **A screen model is a file of `screens/`** for an `mcp` surface: `screen`, its name; `surface`; `read`, the read tool (`tool`), the names of the act's arguments it is given (`args`), and the members of its structured result that lead to the tree's root (`tree`); `fingerprint`, optional, as the pack computes it; and `elements`, each a strict locator `{role, name, resource_id?, nth?}`. Locators live here and nowhere else.
2. **A tool that acts on an element says so in its mapping entry** with `locator`, the name of the argument that takes the locator. A binding of such a tool names `screen` and `element`; the lowering refuses (`mcp.screen_binding`) a locator tool with no element, an element with a tool that takes none, a binding that states the locator's argument itself, a screen or element no file defines, a read tool not mapped as a read, and read arguments the act does not have.
3. **Before the act, a step `check_screen` reads the screen** through its read tool, with every check a call gets (mapped, pinned, not free text, a read), and the run's `_meta` ([decision 0538](0538-an-mcp-call-names-its-run-and-the-chain-it-acts-for-in-its-meta-as-a-label.md)). It refers to the screen's model and fails as `drift`.
4. **The tree is read strictly:** each node an object with `role` as text, `name` and `resource_id` as text or absent, `children` a list or absent; at most 20,000 nodes and 128 levels. Anything else is `response_schema_mismatch`. Bounds, values, focus, and every other member are not read; the tree is kept nowhere.
5. **The fingerprint** is SHA-256 over the canonical JSON of the sorted set of `[parent role, role, resource id or ""]` of the tree's nodes. Names, values, counts, order, and bounds are left out, so a clock, a list's length, and what a person typed (a secret field's value included) never change it.
6. **The element must be there once.** A locator matches a node whose role and name are equal to it, and its resource id when it gives one; with no `nth`, exactly one node must match, with `nth`, more than `nth`. Otherwise the step stops with `screen_changed` (`drift`), answered, before anything acts: its sentence names the screen, the element, the model's locator, the count, and the fingerprint found, and nothing of the tree.
7. **A change elsewhere is a warning:** the check records `screen_fingerprint`, `screen_elsewhere` (`unchanged`, `changed`, or `unpinned`), and `matches` in how the step was done, and the step goes on.
8. **The act is given the model's locator** in the mapping's `locator` argument, and nothing else stands for the control. The driver refuses, unsent, a locator tool with no element, an element with a tool that takes none, and a step whose arguments state the locator. The upstream must refuse a locator that matches nothing or several and never fall back; its refusal, sorted by the mapping's `errors`, is `upstream_drift`.

## Consequences

- A local service's screens can be wrapped with their locators in the target's files, and a window that changed stops the steps that act on it before any press, with a drift mark on the screen's model, while a change that touches no step is seen and does not stop the run.
- A screen's structure is checked against the tree the step reads anyway; there is no second read, no polling, and no upstream version to trust.
- The check and the press are two calls. A window that changes between them is caught by the upstream's strict refusal, never by a guess; the stand's race test proves it.
- Not built: a drafter of screen models from a read tool's tree (a person writes the file and copies the fingerprint a run records); a warning in the run's result rather than in its trace; and the same model for the desktop and device packs, which keep their own locators (row WL6).
- Proven by `crates/a2m-pack-mcp/tests/screens.rs` against the stand's order-entry window, whose clock and list change at every read: the press through the model's locator and its read-back; a renamed control and a doubled control stop with `screen_changed` before any press reaches the stand; a control added elsewhere is recorded as `changed` and the submit goes on; four reads of a moving window give one fingerprint; the stand's refusal of a locator that names nothing is `upstream_drift` and stores nothing; the driver's refusals of a forged compiled target; and the lowering's refusals.

## Would reopen it

- An upstream whose controls have no stable role and name, which would need another strict key.
- A need to stop on any change of the fingerprint, which would be a setting of the screen, not a change of the default.
