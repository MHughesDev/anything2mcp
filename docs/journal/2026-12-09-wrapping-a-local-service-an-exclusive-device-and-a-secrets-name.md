# 2026-12-09: Wrapping a local service: an exclusive device and a secret's name

**Session:** one builder, on the branch `claude/exclusive-resource-and-secret-names`, made from `claude/mcp-sse-and-stable-address` before it merged, given items 8 and 11 of issue 49 by a lead. The owner's direction behind the issue is the one [decision 0533](../decisions/0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md) records: a local MCP service carries no automation suite of its own, and Anything2MCP wraps it. The MCP pack belonged to another builder this session, so nothing in it was changed.

## State at the end

A target can say that an input's value names a device one run uses at a time, and the scheduler holds it through every way a run ends. A target can list the names of secrets a system resolves itself, and a pack's argument that takes such a name takes only a constant or an input of that list. Rows WL8 and WL11 of the [roadmap](../plan/roadmap.md#wrapping-a-local-service-issue-49) are done; WL11b, the MCP pack's mapping field for the second, is left ready.

## Done

- **WL8** ([decision 0540](../decisions/0540-an-input-can-name-an-exclusive-resource-that-one-run-holds-at-a-time.md)). `exclusive: <resource>` on an operation's or pipeline's input, carried in the compiled input and left out of its encoding when absent, so no digest of a target compiled before changes. `ResourceKey::of_input` names the thing by target, environment, resource, and normalized value. `a2m-actions` puts the keys in every job of every run kind, reads, tries, resumes, and a watch's or canary's check included. A second run waits its turn up to its queue wait. Release on completion, on a stop with nothing in doubt, through the reconcile on a stop in doubt, a lost lease and a runner whose process ended (across a restart), and on a rest, with the resume taking it again: each proven with a fault injected in `crates/a2m-sched/tests/resource.rs`, and end to end in `crates/a2m-actions/src/tests/exclusive.rs`. Weighed against declaring it in the MCP mapping, refusing a second run at once, holding through a rest, and holding it for writes only.
- **WL11** ([decision 0541](../decisions/0541-a-secrets-name-comes-only-from-the-targets-files.md)). `secret_name: true` on a `choice` field type, whose codes are the vetted names; `LowerContext::secret_name` for a pack's marked argument; a pipeline passes such an input on only whole; `kernel.secret_name_unvetted` for anything else. The test pack's call file shows the shape (`by_reference`).

## Learned

- The scheduler had a latent deadlock in its order: a reconcile that inherited a key could wait behind a job that waited for that key, while that job waited for the reconcile. The mode-declared keys of a write could meet it too. A key a job holds already is now its own, whoever waits.
- The credential lint reads any key that names a secret as holding a secret's value, so a file field that lists secrets' names cannot be called `secret_names`; the test pack's is `by_reference`. The MCP pack's field should take the same care, as should its surface fields, which the product's test of pack fields refuses by name.
- Lint codes are their own vocabulary: neither rule needed a failure code, since a run on a held device ends with `busy`/`resource_in_use` and a name off the list with the choice's own refusal.

## Noticed, not acted on

- Two targets that wrap one service do not share a device's key, since the key names the target. A resource named across targets would need a setting; recorded as residual in decision 0540.

## Decided without the owner having read it

Decisions 0540 and 0541.

## Next

WL11b: the MCP pack's mapping lists a tool's arguments that are secrets' names and lowers each through `LowerContext::secret_name`.
