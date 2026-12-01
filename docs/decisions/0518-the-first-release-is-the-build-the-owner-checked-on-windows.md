# 0518. The first release is the build the owner checked on Windows

**Status:** Accepted. Owner decision, taken on 2026-12-01 in conversation. The wording is the lead's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It carries out [decision 0493](0493-the-first-release-has-its-full-scope-again-and-the-prepared-preview-is-not-tagged.md), which left the prepared commit of [decision 0479](0479-agents-keep-building-while-0-1-waits-and-0-1-is-released-from-its-prepared-commit.md) untagged and the 0.1.0 section unreleased, and names the commit that is released.

**Date:** 2026-12-01

**Changes:** the changelog's 0.1.0 section; `contracts/0.1.0/`; [RELEASING.md](../../RELEASING.md), "The first release, 0.1.0".

## Context

Decision 0479 made release 0.1.0 the commit that prepared it on 2026-11-25; decision 0493 then left that commit untagged until the full scope was met. Since then main gained the agent front door, autonomy levels, the switches for packs, doors and toolsets, and the rest of what [decision 0495](0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md) puts in the first release; the prepared commit has none of it. On 2026-12-01 the owner ran the Windows check on a clean laptop from a kit built on main at `56eb59b` (2026-11-29), the newest kit whose checks were then all green, and it found that the program needed the Visual C++ runtime, fixed by [decision 0517](0517-windows-builds-link-the-c-runtime-statically.md). The owner then directed that the first release be finished that night with everything ready to use.

## Decision

1. Release 0.1.0 is the commit on main that holds decision 0517 and this record, once CI has passed on it: the line of builds the owner checked on Windows, with the fixes that check called for. The commits between the kit and the release are the agent front door and its switches, each proven in CI on Windows.
2. The changelog's 0.1.0 section takes in everything that was under Unreleased, and is dated the day of this record. `contracts/0.1.0/` is written again from that commit. Neither was published, so nothing kept is broken.
3. From the tag on, the rule of 0479 holds: later merges go under Unreleased, and the 0.1.0 section and the kept contract are never changed.

## What was inferred

- "First release on everything ready to go and use" is read as: release what main holds now, which is what the owner tested, and not the commit of 2026-11-25.
- npm is not a condition of the release: its first publish needs the owner's account nine times and a machine with Node. 0.1.0 goes to the release page and PyPI first, and to npm when the owner has done npm's steps.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Release the commit of 2026-11-25 | It lacks the agent front door that decision 0496 makes the way a person reaches the product, and the Windows fix; the owner tested a later build |
| Release the prepared commit as 0.1.0 and the current main as 0.2.0 the same night | Two releases where one is wanted, and the first would be one nobody should install on Windows |
