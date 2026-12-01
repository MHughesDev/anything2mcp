# 0521. Agent-driven reverse engineering for interoperability is in scope at build time

**Status:** Accepted. Design decision, taken on 2026-12-01 by an agent on the owner's direction of that day; any agent may supersede it with evidence. The owner has not read this record.

**Date:** 2026-12-01

**Supersedes** the words "or recommend it" of point 7 of [decision 0276](0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md), for reverse-engineering programs served over MCP; the rest of point 7, and the withdrawal of package E6 by [decision 0279](0279-what-the-three-surveys-left-open-against-decision-0276-is-settled.md), point 5, stand. **Changes** [SCOPE.md](../../SCOPE.md), [section 405](../spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md), which is new and holds the stance, [section 101](../spec/1-product/101-summary.md), [section 106](../spec/1-product/106-what-it-latches-onto.md), the README, and the [roadmap](../plan/roadmap.md) (packages RE1, RE2, and RE3).

## Context

The owner directed on 2026-12-01 that the project accept that reverse-engineering tools have become popular and practical for coding agents, and serve the North Star of [decision 0519](0519-the-north-star-an-mcp-server-that-gives-the-agent-the-tools-to-create-mcp-servers.md) with them: the agent learns how a system behaves, by any means at build time, and Anything2MCP turns what it learned into deterministic, verified tools.

By the end of 2026 a coding agent can drive the common reverse-engineering programs through MCP servers of their own: Ghidra through [GhidraMCP](https://github.com/LaurieWired/GhidraMCP) and [ReVa](https://github.com/cyberkaida/reverse-engineering-assistant), IDA Pro through [ida-pro-mcp](https://github.com/mrexodia/ida-pro-mcp), radare2 through [r2mcp](https://github.com/radareorg/radare2-mcp), which has a read-only mode, Binary Ninja through an MCP server of its own, and Frida through MCP servers offered for authorized dynamic analysis. A browser's own developer tools are served the same way ([Chrome DevTools MCP](https://developer.chrome.com/blog/chrome-devtools-mcp)), and [Playwright MCP](https://github.com/microsoft/playwright-mcp) hands an agent a page's accessibility tree. Tools that turn recorded traffic into an interface description are surveyed in [research note 36](../research/36-inferring-endpoints-from-recorded-traffic.md).

The repository already reads a program at build time ([decision 0276](0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md)), has a contract for an installed decompiler ([decision 0343](0343-the-decompiling-engine-is-a-discoverer-of-the-provider-contract-that-starts-only-a-pinned-program-and-reads-one-form.md)), inspects firmware ([decision 0316](0316-firmware-is-inspected-by-an-optional-provider-and-updated-by-one-operation-through-the-devices-own-sequence.md)), infers from captures by stated rules ([decision 0322](0322-a-capture-never-infers-required-and-types-a-parameter-from-every-value.md)), and learns from a person's watched use ([decision 0392](0392-a-page-that-reads-by-a-method-that-may-write-is-learned-from-a-persons-watched-use-and-read-through-an-asserted-request.md), [decision 0442](0442-a-persons-use-is-watched-by-web-use-and-what-it-saw-twice-is-drafted-held.md)). What it lacked was one stated stance: these pieces read as exceptions to a caution, and decision 0276 said the product would not recommend an outside reverse-engineering project.

The law treats reverse engineering for interoperability as a recognised purpose in two large jurisdictions: [Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24), Articles 6 and 7, and [17 U.S.C. §1201(f)](https://www.law.cornell.edu/uscode/text/17/1201); the [EFF's FAQ](https://www.eff.org/issues/coders/reverse-engineering-faq) explains the American position. This is background for the design, not legal advice, and it does not change what a person's own licence or terms allow.

## Decision

1. **Reverse engineering for interoperability is in scope at build time.** An agent, or a person, may learn how a system behaves by any means they are entitled to use: reading what it publishes, watching its traffic, reading its files, decompiling it, and tracing a program the person starts within the limits of [decision 0522](0522-process-scoped-observation-at-build-time.md). Anything2MCP's documents say so plainly, in [section 405](../spec/4-building-tools/405-discovery-by-observation-and-reverse-engineering.md), and stop presenting the existing pieces as exceptions.
2. **The lines that hold.**
   - **No AI at run time (rule 1).** Reverse engineering is build-time work. A run carries out a compiled target and nothing else; no reverse-engineering program is started, asked, or consulted during a tool call.
   - **Operate openly (rule 5).** Nothing learned is used to get past a sign-in, a bot defence, a licence check, or a device's protection, and nothing imitates another application's client. A block found while learning is a named stop, as at run time.
   - **Evidence is held to its source.** What reverse engineering yields is a finding no higher than `inferred` when it was read from a file without running it ([decision 0343](0343-the-decompiling-engine-is-a-discoverer-of-the-provider-contract-that-starts-only-a-pinned-program-and-reads-one-form.md), point 6), and no higher than `discovered` when the running system was seen to do it ([section 219](../spec/2-kernel/219-the-evidence-ladder.md)). It rises only as any draft does: tried, gated, and published by a person.
   - **Nothing learned runs unverified.** A tool drafted from reverse engineering is drafted, tried against the live system or a test stand, and published by a person like any other; its writes are recorded first and read back (rule 3).
   - **Only software the person is entitled to use.** The product works through access the person already has, on the systems the person chooses. It does not judge a licence, and the person answers for the use, as the README's "Use it responsibly" already says.
3. **A person may map a reverse-engineering MCP server through the MCP pack, as a discovery source.** GhidraMCP, ida-pro-mcp, and r2mcp are the named examples. The mapping has `purpose: discovery` ([section 304](../spec/3-packs/304-the-mcp-pack.md)), so none of its tools is ever bound to an operation; it maps only tools the person declares read-only (for r2mcp, its read-only mode); and its results are findings at `inferred`, the level [decision 0279](0279-what-the-three-surveys-left-open-against-decision-0276-is-settled.md), point 5, gives a `discovery` mapping. Package RE2 builds the example and the documentation. This supersedes "or recommend it" in decision 0276, point 7: the documents may name these servers as inputs the scout can take.
4. **Package E6 stays withdrawn.** The product still does not depend on, bundle, or start an outside reverse-engineering project on its own; a person installs and maps one. The installed decompiler of decision 0343 (package X6, built) is the product's own way in, and finishing it with a first engine is package RE3, which raises X6's open part.
5. **A traffic capture a person made elsewhere is a scout input.** A HAR file or a mitmproxy flow file handed to the scout from the project's `inputs` folder is read as a capture, held to [decision 0322](0322-a-capture-never-infers-required-and-types-a-parameter-from-every-value.md)'s rules, with its values withheld as every capture's are. Package RE1 builds it. This is the "reading a saved capture of traffic" that decision 0276, point 11, left for later.
6. **An agent's own use of such a program is outside the product.** An agent may run any reverse-engineering program in its own client; the product neither sees nor forbids that. What reaches the product is a draft, held to point 2.

## What this inferred, for the owner to correct

- That "accept that reverse-engineering tools have become popular and practical" means a stance of welcome at build time, bounded by the ten rules, and not a change to any rule.
- That the results of a mapped reverse-engineering server are `inferred`, not `discovered`: the direction said "no higher than `discovered`", and the kernel gives `discovered` only to what a running system was seen to do, so a decompiler's reading of a file is `inferred`, as decision 0343 already holds.
- That "only software the person is entitled to use" is a statement of whose responsibility it is, not a check the product makes.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep decision 0276's caution and add nothing | Agents already drive these programs; a document that reads as a refusal steers the next agent away from the evidence the North Star needs, while the rules that bound it are unchanged |
| Bundle a reverse-engineering server (revive E6) | The reasons of decision 0276, point 7 still stand: size, licences this project does not take, and a tool surface that changes often. Mapping one the person installed costs the product nothing |
| Allow a mapped server's tools as operation bindings | A decompiler's answer about a file is not an interface of the system the person uses; nothing could be verified against it at run time |

## Revisit if

A mapped reverse-engineering server's tools turn out to write, or to start the program they analyse, despite a read-only mode; or the law in a jurisdiction the product ships to narrows the interoperability purpose.
