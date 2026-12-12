# 0541. A secret's name comes only from the target's files

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** the field types file (`secret_name: true`), the lint code `kernel.secret_name_unvetted`, `Model::secret_names`, and `LowerContext::secret_name`, which a pack's lowering calls for an argument it marks as a secret's name, in `a2m-files`; the test pack's call file (`by_reference`). [Section 205](../spec/2-kernel/205-target-files.md), [section 502](../spec/5-security/502-defending-against-a-manipulated-agent.md), the [file formats](../reference/file-formats.md), and the [a2m-files design](../architecture/crates/a2m-files.md). The MCP pack's mapping is not changed here (see Consequences).

## Context

The owner's direction is the one [decision 0533](0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md) records: a local MCP service keeps no automation suite of its own, and the gaps of issue 49 are closed one at a time. Item 11 is this record's.

Some tools of a local service take the name of a secret the service keeps, such as the name of a stored Wi-Fi password, and resolve it themselves. No secret's value passes, so the rule that no pack takes a secret's value ([decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md), point 4) is not broken. The name is still a capability: a caller who picks the name picks which secret the service uses, and where. A manipulated agent that can write `bank_password` where `home_wifi` was meant sends one secret to another place. So the name must come from what a reviewer saw, never from a caller.

**Alternatives weighed.**

- *A field type marked `secret_name: true`, which is a `choice` whose codes are the vetted names, and a rule that a marked argument is given a text constant or an input of such a type, whole* (chosen). The vetted list is in the target's files and its review; the choice's normalizer refuses any other name at run time, as it refuses any unknown code; a constant is in the compiled target.
- *A list of vetted names in the engine's settings.* Rejected: a setting is outside the compiled target, so the review would not show which names a tool can use.
- *Only constants.* Rejected: one tool that connects to one of three networks would need three tools.
- *Store the mark in the compiled target and check it at run time.* Not needed: the choice's normalizer already holds the run-time half, and the compile-time rule needs nothing more. Kept as the way to go if a pack needs to know at run time which argument is a name.

## Decision

1. **A vetted list is a marked choice.** A field type may carry `secret_name: true` only with `base: choice`; its codes are the names a caller may choose among. Anything else is `kernel.secret_name_unvetted`, an error.
2. **A pipeline carries a name whole.** A pipeline gives an input of such a type to a step only as its own input of the same type, `input.<name>`.
3. **A pack's marked argument.** A pack that has an argument for a secret's name lowers it through `LowerContext::secret_name`, which accepts a text constant, or exactly `input.<name>` whose field type is marked; any other expression (another input, free text, a join, an output) is `kernel.secret_name_unvetted`. The test pack's call file shows the shape: `by_reference: [<argument>]`. The key is not named for a secret, because the credential lint reads any key that names one as holding a secret's value.

## Consequences

- A local MCP service that resolves secrets by name declares the names it may be given, and a caller chooses only among them.
- **Left: the MCP pack's half.** The MCP pack's mapping needs a field that lists such arguments of a tool (proposed: `by_reference: [<argument>]` on the tool's entry), which its lowering passes to `LowerContext::secret_name`. That pack is another builder's to change; the roadmap names the row. Until then a mapping cannot mark an argument, and nothing refuses a caller's name there.
- Proven by `crates/a2m-files/src/tests/example.rs`: a name given as an input of the marked choice (by the placeholder's own name or written out) or as a constant compiles; one given the caller's free text, another input, an expression made from a marked input, or a constant joined to free text is refused; a pipeline that gives a marked step input a step's result or its own free-text input is refused; `secret_name` on a type that is not a choice is refused; and the table case for the code.

## Would reopen it

A tool whose names are not knowable when the target is written (a service that creates secrets as it runs), which would need a list the engine reads from the service and shows a person.
