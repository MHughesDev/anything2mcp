# 0537. An MCP mapping sorts an upstream's error codes into the engine's failure classes

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-09

**Changes:** the mapping file's new field `errors` (`crates/a2m-pack-mcp/src/mapping.rs`), the driver's reading of an error result (`src/driver.rs`), three new failure codes (`upstream_busy`, `upstream_drift`, `upstream_refused`) in the pack's table and manifest; the MCP test stand's fault `tool_error`; [spec section 304](../spec/3-packs/304-the-mcp-pack.md); the crate's [design](../architecture/crates/a2m-pack-mcp.md); the [roadmap](../plan/roadmap.md#wrapping-a-local-service-issue-49), row WL9. No kernel crate changes.

## Context

**The owner's direction, as this builder understands it.** A local MCP service that serves the devices and programs of a person's own machine stops carrying an automation suite of its own. Anything2MCP owns the whole life of those automations, from the draft to the run to the finding that something changed, and the local service only serves its devices over MCP for Anything2MCP to wrap through the MCP pack. Every gap that made the service keep glue is closed in Anything2MCP, generically, for any MCP server it wraps; [decision 0533](0533-the-mcp-pack-reads-an-answer-sent-as-an-event-stream-up-to-its-response.md) recorded the same direction for the first two gaps. Inferred: the service is named nowhere in this repository (rule 9), and a gap is closed only where it is generic.

This record closes item 9 of issue 49. Today every error result an upstream tool gives becomes `rejected`/`app_validation_error`, which stops the run for a person whatever the error says. A device service says more: a person is using the device, it is leased to another run, agents are paused, an element the call named is stale, an approval its person was asked for was denied, a cooldown is running. Each wants a different next step, and the engine already has a class for each: the class alone decides what happens ([section 207](../spec/2-kernel/207-the-engine-loop.md)).

**Alternatives weighed.**

- *The mapping sorts the server's codes into the engine's own classes* (chosen). No new taxonomy: the words a mapping writes are class names, and the pack gives one code for each class it sorts into.
- *A vocabulary of the issue's own words (busy, drift, refused, cooldown), mapped to classes by the pack.* Rejected: a second set of names for what the classes already name, which a reader must translate; `cooldown` and `busy` lead to the same next step.
- *One code per upstream code.* Rejected: codes are declared once in the crate's table, and an upstream's codes are its own and open-ended.
- *Reading the code from the error's text.* Rejected: the text is untrusted and free; rule 7 says a shape with no rule is a stop, never a guess. A code is taken only where the mapping says a structured result holds it.

## Decision

1. **A mapping may state `errors`**, beside `tools`: `code`, the names of the members of an error result's structured content that lead to its code, from the outside in; and `classes`, a map of each code, as text, to `busy`, `drift`, or `policy`. It applies to every tool of the surface's mapping. A code is matched exactly, as text, or as a whole number written as text; nothing is matched by case, prefix, or pattern.
2. **Where the code is read.** From the structured content of a result marked `isError`. For a tool whose `result` is `json_text`, which carries JSON as text, from its first text item that is a JSON object when the result has no structured content. Nowhere else: not from a protocol error, and not from text.
3. **The classes, and why only these three.** `busy`, for what is held by a person, leased, paused for agents, or cooling down: the code `upstream_busy`, which passes by itself, so a run it stops is queued again without a person ([section 223](../spec/2-kernel/223-the-runner-protocol.md)). `drift`, for an element that went stale or anything else that says the system no longer matches the target's files: `upstream_drift`, which stops the run and leaves a drift mark on the knowledge the step refers to ([decision 0380](0380-a-drift-marks-the-knowledge-it-was-seen-in-and-stops-every-binding-that-relies-on-it.md)). `policy`, for an approval the upstream's person denied or a rule of the upstream that refused: `upstream_refused`, which ends the run `failed`. `transient`, `mismatch`, `possible_commit`, and the rest are not offered: an upstream's error result is an answer, so it can never mean that a write's fate is unknown, and a retry of a call that was refused is the engine's to decide by class, not the server's.
4. **Anything not sorted stays `rejected`:** a mapping with no `errors`, an error result with no code where the mapping says, a code of another type, and a code the mapping does not list.
5. **The failure says the mapping's words, never the server's.** Its sentence names the tool and the code as the mapping writes it, which the result matched exactly; the server's own text is carried apart, as for `rejected`, redacted and cleaned. Every sorted failure is answered: the server said what it did, and the engine releases or quarantines a record by the class as for any answered failure ([section 208](../spec/2-kernel/208-runs-the-ledger-and-resume.md)).
6. **One sorting per surface.** Two mapping documents of one surface that say differently where the code is, or sort one code into two classes, do not compile (`mcp.mapping_conflict`). The compiled section leaves `errors` out when it is absent, so a compiled target that sorts nothing keeps its bytes.

## Consequences

- A local service can now say "busy" and have a run rest and come back, say "stale" and have the screen's bindings stopped for repair, and say "denied" and have the run end, without the glue that translated its codes.
- The trust is the same as before: the engine already believed an error result's "I did nothing" when it stopped as `rejected`. Sorting a code changes what happens next, not whether a write is believed undone.
- Not built: a retry time the server gives, which `busy` could carry (`Failure::with_retry_after`). The server's own time is untrusted, and the scheduler's wait already doubles; it can be added as a mapped member with a ceiling.
- Proven by `crates/a2m-pack-mcp/tests/error_classes.rs`: each code of the six the fixture sorts ends in its class, answered, and the stand ran nothing; five error results that do not carry a sorted code stay `rejected`; a write refused as busy stored nothing and is not in doubt; a class outside the three and one code sorted twice do not compile.

## Would reopen it

- An upstream that signals its codes in a protocol error rather than an error result.
- A need to sort into `stale` (a version the server refused), which would want the record's version to be named.
