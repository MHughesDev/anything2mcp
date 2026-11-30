# 0515. macOS is presumed, and Windows is proven by the owner by hand

**Status:** Accepted. Owner decision, taken on 2026-11-30 in conversation. The wording is the lead's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It **amends** [decision 0495](0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md) where that record names the systems of the first release and the person steps each one waits for. Everything else in 0495 stands.

**Date:** 2026-11-30

**Changes:** AGENTS.md's description of the first release; SCOPE.md's release row; the README; [spec section 703](../spec/7-project/703-open-questions.md) and [section 704](../spec/7-project/704-readiness.md); the roadmap's rows 3.6, OS5, and 5.6; [open questions for the owner](../plan/open-questions-for-the-owner.md).

## Context

Decision 0495 named macOS and Linux as the first release's systems, with Windows to join once a person had passed its presence prompt by hand. It held macOS to the same person step (package 3.6) before the release could claim it. The owner has no Mac to run that step on, and has a Windows laptop.

## Decision

1. **macOS is presumed.** The first release ships for macOS. On macOS it is built, linted, and tested in CI on GitHub's macOS runners, as for every change. No person has run it on a real Mac: the macOS presence prompt (Touch ID or password) has not been passed by hand, and the read copy test has not been run there. The release notes and the README say that in those words. Packages 3.6 and OS5 no longer wait on macOS, and the release does not wait for them there.
2. **Windows is proven by the owner, by hand.** On a Windows machine the owner passes the presence prompt for one publish and one write (3.6), runs the read copy test (OS5), and times the first hour with an agent in the loop (5.6). When those are done, the release claims Windows. Until they are done, Windows is built and tested in CI and is not claimed, as 0495 already said.
3. **Linux stays proven.** Its presence prompt is proven against a real polkit in CI, as before.
4. **What "presumed" does not change.** Every check in CI still runs on macOS, and a macOS failure still blocks a merge. A finding from a person on a real Mac later is a finding like any other, and moves macOS from presumed to proven.

## What was inferred

- "We just presume it will work" is read as: macOS ships and is described honestly as untested by a person, not dropped. The lead did not take it to mean that macOS leaves CI.
- "I can test this on my Windows laptop" is read as: the person steps that 0495 set for macOS now fall on Windows, and Windows becomes a claimed system once they pass.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Drop macOS from the first release | The owner said to presume it works, not to leave it out, and CI already builds and tests it there |
| Claim macOS as proven | No person has passed its prompt. Calling it proven would be untrue |
