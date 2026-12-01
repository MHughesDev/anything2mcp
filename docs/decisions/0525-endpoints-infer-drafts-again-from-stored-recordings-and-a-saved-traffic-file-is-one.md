# 0525. `endpoints.infer` drafts again from stored recordings, and a saved traffic file is one

**Status:** Accepted. Design decision, made by the worker who built packages E2d and RE1 under the lead's brief, on 2026-12-01. The owner had not read this record when it was merged. Any agent may supersede it with evidence.

**Date:** 2026-12-01

**Changes:** `a2m-actions`, which gains the handler of `endpoints.infer` (`handlers/endpoints.rs`) and the code `input`/`nothing_to_infer`; the action catalog's entry for `endpoints.infer`; the crate design of `a2m-actions`; the `web_endpoints` row of [section 301](../spec/3-packs/301-the-web-pack.md) and of the crate design of [`a2m-pack-web-probe`](../architecture/crates/a2m-pack-web-probe.md).

## Context

`endpoints.infer` was in the catalog with no handler. [Decision 0400](0400-a-capture-ends-as-a-scout-does.md) kept it "for running the inference again over stored findings", and [decision 0456](0456-the-first-release-leaves-out-what-its-first-hour-never-meets-and-a-shortcut-is-offered-only-when-built.md), point 2, put it after the first release. The owner's direction of decision 0521, written beside this one, puts reverse engineering for interoperability, over software the person is entitled to use, in scope at build time, with every finding at `inferred` or `discovered` until it is verified. Endpoint inference from recorded traffic is the first such tool.

What exists: the web probe's discoverers `web_capture` and `web_use` work out endpoints from the exchanges they kept, by the two tiers of [decision 0322](0322-a-capture-never-infers-required-and-types-a-parameter-from-every-value.md), and give `exchange` and `endpoint` findings, structure only. A scout, or the scout of a capture, stores them under its stage 1 `runs` and drafts them by the packs' rules, held ([decision 0442](0442-a-persons-use-is-watched-by-web-use-and-what-it-saw-twice-is-drafted-held.md)).

## Decision

1. **`endpoints.infer` reads a finished scout's stored recordings and drafts them again.** It takes the scout `scout` names, or the newest finished scout of the target by the caller's person in the project, keeps the findings of the kinds `exchange` and `endpoint` that its discoveries stored, and hands them to the drafter of the engine's own registry in the target's folder: the scout's draft stage, the same function. Every question opens once in the unknowns ledger. Nothing reaches the system.
2. **The inference stays the pack's.** The kernel adds no inference: an endpoint's template, its query names, the shapes of its body and answer, and its evidence level are what the pack gave when it found the exchanges. The answer lists each `endpoint` finding with its level, source, coverage, and limitations, and what the pack found under `untrusted`; the draft report, with what was held and what was not drafted and why; and `dependencies`, said to be not looked at, since the tokens one request takes from another's answer are not inferred yet.
3. **What it refuses.** No finished scout: `input`, `not_found`. A scout that stored no `exchange` or `endpoint` finding: `input`, `nothing_to_infer`, a new code. A call outside the project that holds the target's folder: `input`, `not_found`, since a draft is a file of the project.

## Alternatives

| Alternative | Why not |
| --- | --- |
| A new provider capability that hands stored findings back to the pack to infer again | It changes the provider contract, a public one, for a pass whose result is the same as the one the pack made when it found the exchanges; the rules of decision 0322 are the pack's and are run there. Taken up if inference gains a rule that needs exchanges from more than one recording |
| `endpoints.infer` lists the endpoints and drafts nothing | The catalog's word for the action, and the drafts a person must look at, are the point; the draft stage is one call away and writes only new files and its own unchanged drafts |
| Infer in the kernel | Knowledge about one kind of system lives in its pack (rule 8) |

## Proof

`a_person_s_use_is_captured_in_a_watching_tab_and_drafted_held` (`crates/anything2mcp/tests/capture_use.rs`): after the capture's scout drafted, the held drafts are taken away; `endpoints infer example --scout <id>` lists the search behind `POST` by structure (its body's names, each seen in all three requests, no value) and the two orders' totals as two paths, drafts the same three held files again, byte for byte, and the application hears nothing. A target with no finished scout answers `not_found` (`crates/a2m-actions/src/tests/kernel.rs`).
