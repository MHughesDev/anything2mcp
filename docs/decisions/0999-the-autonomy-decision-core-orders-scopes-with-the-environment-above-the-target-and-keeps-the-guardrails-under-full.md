# 0999. The autonomy decision core puts the environment above the target, and keeps the guardrails under `full`

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it. Point 2 asks the owner a question, and holds the safer answer until the owner gives one.

**Date:** 2026-11-28

**Builds** the policy half of roadmap packages AU1 to AU4 over [decision 0505](0505-a-person-sets-the-agents-autonomy-level-and-the-agent-can-never-raise-it.md) and [spec section 227](../spec/2-kernel/227-autonomy-levels-and-the-permission-settings.md): the levels, grants and their scope, the outcome by effect, the limits, and the level as one more fact of the policy engine's decision. It **keeps** the guardrails of [section 212](../spec/2-kernel/212-policy-and-approvals.md) and their hash unchanged.

**Changes** `a2m-core` (the vocabulary `AutonomyLevel`, the identifier `GrantId`); `a2m-policy` (the module `autonomy`, `Policy::decide_with`, `decide_alone_with`, `would_with`, four failure codes, the rule kind `autonomy`); the [technical reference](../reference/technical-reference.md)'s table of failure codes; the designs of [`a2m-policy`](../architecture/crates/a2m-policy.md) and [`a2m-core`](../architecture/crates/a2m-core.md).

## Context

Section 227 says the narrowest scope that matches a call wins, and names seven kinds of scope, but not their order. Narrowness is plain within one kind and has no natural meaning across two: a target and an environment each cut the calls along a different line. The order therefore has to be chosen. Decision 0505's headline case is "full everywhere except production": `full` at the default scope and `ask` for `production`.

Decision 0505 also says `full` runs writes without approval. Rule 3 says an irreversible operation is approved by a person as that, and the guardrails `irreversible_needs_a_person` and `hazard_needs_a_person` forbid `WriteWithoutPerson` for an irreversible operation and for any hazard other than `none`. Section 212 still says an irreversible operation never runs without a person's approval.

## Decision

1. **The order of narrowness is operation, environment, target, toolset, caller connection, project, default.** The environment sits above the target so that a grant for a whole target never reaches into an environment a person fenced off: with `full` for the target `example` and `ask` for `production`, a write to `example` in `production` asks. The operation sits above the environment because a grant for one tool is the most deliberate grant a person makes, and is how a person lets one tool run unasked in production. Between grants of the same kind the lower level wins, then the earlier grant; the lowest level is `read-only`, then `dry-run` (which never sends), `ask`, `trusted`, and `full`.
2. **The level is a permit, and the guardrails outweigh it.** Where the level says a write runs without a person, the decision core adds a permit after the guardrails and the toolsets, as a pre-approval rule is one. So under `full` an irreversible write, and a write whose hazard is not `none`, still wait for a person, as rule 3 and section 212 say. `Autonomy::outcome` itself gives decision 0505's table, `full` runs, so that the answer moves to one place if the owner rules the other way. **The question for the owner:** is a person's `full` grant, scoped and expiring, the approval "as that" that rule 3 asks of an irreversible operation? If it is, the two guardrails need a level-aware form and a new revision of the guardrails' hash; until the owner says so, they stand.
3. **`read-only` and `dry-run` refuse a write by name** (`autonomy_read_only`, `autonomy_dry_run`), even one a pre-approval rule allows, and a publish too; a read runs at every level. A refusal the set itself gives is left as it is.
4. **A grant with a record filter is refused by name** (`autonomy_record_filter_not_built`), both when it is checked before storing and when it would count for a call, so no call is decided with part of a grant ignored.
5. **The level enters through a new method, not a new field.** `Policy::decide_with` takes an `AutonomyFact` beside the request; `decide` is `decide_with` with the fact of no grant. A new field of `Context` or `Request` would have changed more than a hundred places across the crates that build one, and the fact is not the caller's claim: `a2m-actions` builds it from the grants it stored.

## Alternatives

| Alternative | Why not |
| --- | --- |
| The target above the environment (the order first proposed) | "`full` for this target" would silently run writes in production past "`ask` for `production`" |
| The environment narrowest of all | No grant could let one tool run unasked in production |
| A scope that combines several kinds, narrowness by how many it names | More than section 227 asks for now; it can be added later as a scope kind of its own |
| Let `full` lift the two guardrails now | Changes what rule 3 and section 212 say without the owner, and moves every version's hash |
| An `autonomy` field on `Context` | Touches every crate that builds a context, for a fact only one question reads |

## What the build showed

Under `ask`, every verdict over every question, effect class, hazard, and binding is the one the set alone gives (`under_ask_every_verdict_is_the_one_the_set_alone_gives`), and the existing tests of the crate pass unchanged. The guardrails' hash did not move.

## Revisit if

The owner answers the question of point 2, or a person finds the order of point 1 surprising in a case the tests do not cover.
