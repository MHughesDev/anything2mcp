# 0522. Process-scoped observation at build time

**Status:** Accepted. Design decision, taken on 2026-12-01 by an agent on the owner's direction of that day; any agent may supersede it with evidence. The owner has not read this record. Designed, not built.

**Date:** 2026-12-01

**Revisits** point 9 of [decision 0276](0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md) and **designs** its point 11; **closes** point 6 of [decision 0279](0279-what-the-three-surveys-left-open-against-decision-0276-is-settled.md). **Changes** [SCOPE.md](../../SCOPE.md), [section 405](../spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md), and the [roadmap](../plan/roadmap.md) (packages RE4 and RE5). Made with [decision 0521](0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md).

## Context

Decision 0276, point 9, kept out anything that injects code into a program, attaches a debugger to a program the developer did not build, relaxes a system's protection in order to trace, or installs a trust root for the whole system, and SCOPE.md labelled the line "Choice, resting on rule 5". Point 11 allowed, for later, tracing a program the person starts by means that do not inject, and reading a saved capture. Decision 0279, point 6, left open an interception authority trusted by one process the person starts.

A program that speaks HTTPS to its own service shows nothing to a reader of its files and nothing to the web pack. The way to learn its interface is to watch its traffic, and that needs the program to trust a certificate the engine made. Doing so for one process the person starts, and only that one, changes neither the machine nor the program's code.

## Decision

1. **Process-scoped interception is allowed at build time.** A person may start one program through the engine with an interception proxy the engine runs, and an authority the engine made for that run, trusted by that one process only: given to it through the program's own documented setting for a proxy and a certificate file (an environment variable or an argument its documentation names), never added to the system's or the user's trust store. The authority's key lives in the engine's own data folder, is made for one capture, and is destroyed when the capture ends. The traffic is kept as a traffic capture: structure and never a value, through the provider contract's one check, held to [decision 0322](0322-a-capture-never-infers-required-and-types-a-parameter-from-every-value.md). A program that does not take the proxy, or refuses the authority (by pinning its certificates, for one), is a named stop; nothing tries to get past it. Package RE4 builds it.
2. **Non-injecting tracing is allowed at build time.** A person may have the engine start one program under the system's own tracing of the calls a process makes to the operating system or the files it opens (event tracing on Windows, a system-call tracer on Linux, the system's own tracing facility on macOS where it works without relaxing a protection), limited to that process and its children. What is kept is which files, keys, addresses, and services it reached, never what it read or wrote. Package RE5 builds it.
3. **Both start only by a person, on the engine's own page, for one program the person names, and never by default.** An agent may ask for one, as it asks for a capture today ([decision 0442](0442-a-persons-use-is-watched-by-web-use-and-what-it-saw-twice-is-drafted-held.md)); the person begins and ends it. Neither runs during a tool call (rule 1), and neither is offered on a server.
4. **Still kept out, as choices with their reasons:**
   - **Injecting code into another program.** It changes the program observed, so what is seen is not what the program does, and it is the means by which a protection is defeated. Choice; for a protection, rule 5.
   - **Attaching a debugger to a program the person did not build.** Attaching reads and can change another process's memory and is denied by the protections modern systems give processes; a program the person builds is already open to them. Choice; for a protection, rule 5.
   - **Relaxing a system's protection in order to trace.** Rule 5.
   - **A trust root for the whole system or the user's account.** It weakens every other program's connections for as long as it stays, and a person cannot see which program used it. Choice.
   These replace the single label "Choice, resting on rule 5" that SCOPE.md gave decision 0276, point 9.
5. **What either finds is evidence, at `discovered` at most.** Traffic and calls the running program was seen to make are observations ([section 219](../spec/2-kernel/219-the-evidence-ladder.md)); a tool drafted from them is tried and published like any other ([decision 0521](0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md), point 2).

## What this inferred, for the owner to correct

- That "process-scoped" means trusted through the one program's own setting, and not through a per-process trust store that some systems lack.
- That a program which pins its certificates is a stop and not a reason to patch the program.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep point 9 as it was and leave 0279 point 6 open | It leaves every program that speaks HTTPS to its own service out of reach, though watching one process the person starts changes nothing outside it |
| A trust root for the user's account during the capture | Every other program the person runs trusts it while it stays; a crash leaves it behind |
| Tracing by injection, as dynamic instrumentation does | It changes the program observed and is the usual means of defeating a protection |

## Revisit if

A system offers no documented per-process way to trust a certificate, so that RE4 reaches too few programs to be worth it; or a tracing facility turns out to need a protection relaxed on a system the product supports.
