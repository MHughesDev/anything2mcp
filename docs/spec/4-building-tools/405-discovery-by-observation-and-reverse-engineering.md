# 405. Discovery by observation and reverse engineering

An agent builds a tool over a system by first learning how the system behaves. Where the system says little about itself, the agent may learn by watching it and by taking it apart: its traffic, its files, its compiled code, and the calls a program makes to the operating system. Reverse engineering for interoperability is in scope at build time ([decision 0521](../../decisions/0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md)). This section is the one place that stance lives; the pieces it gathers are designed in the records and sections it links.

## The lines that hold

| Line | What it means here | Kind |
| --- | --- | --- |
| No AI at run time | Reverse engineering is build-time work. A run carries out a compiled target; no reverse-engineering program is started or asked during a tool call | Rule 1 |
| Operate openly | Nothing learned gets past a sign-in, a bot defence, a licence check, or a device's protection, or imitates another application's client. A block found while learning is a named stop | Rule 5 |
| Evidence is held to its source | A finding read from a file without running it is `inferred` at most; one the running system was seen to make is `discovered` at most ([section 219](../2-kernel/219-the-evidence-ladder.md)) | Choice ([decision 0343](../../decisions/0343-the-decompiling-engine-is-a-discoverer-of-the-provider-contract-that-starts-only-a-pinned-program-and-reads-one-form.md), point 6) |
| Nothing learned runs unverified | A tool drafted from reverse engineering is tried and published by a person like any other, and its writes are recorded first and read back | Rule 3 |
| Only software the person is entitled to use | The product works through the person's own access. It does not judge a licence; the person answers for the use | Choice ([decision 0521](../../decisions/0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md), point 2) |

## The means, and where each stands

| Means | What it gives | Where it is designed | State |
| --- | --- | --- | --- |
| What a program publishes about itself: management-class schemas, COM type libraries, scripting dictionaries, D-Bus introspection, manual pages, completion files, PowerShell help | Its calls, and whether the publication marks each as a read | [Decision 0276](../../decisions/0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md), points 1 and 2; [decision 0319](../../decisions/0319-a-publications-mark-that-a-call-only-reads-is-a-published-claim-and-silence-is-not-a-read.md) | Built in part; [SCOPE.md](../../../SCOPE.md) says which |
| A page's own requests, watched in the engine's browser | The requests behind a screen | [Section 301](../3-packs/301-the-web-pack.md) | Built |
| A person's use of a web application, watched | What the person did, drafted when seen twice | [Decision 0392](../../decisions/0392-a-page-that-reads-by-a-method-that-may-write-is-learned-from-a-persons-watched-use-and-read-through-an-asserted-request.md), [decision 0442](../../decisions/0442-a-persons-use-is-watched-by-web-use-and-what-it-saw-twice-is-drafted-held.md) | Built up to the drafter |
| Interface descriptions inferred from a capture | Paths, parameters, and types, by stated rules | [Decision 0322](../../decisions/0322-a-capture-never-infers-required-and-types-a-parameter-from-every-value.md), [research note 36](../../research/36-inferring-endpoints-from-recorded-traffic.md) | Designed; the action that drafts from it has no handler yet |
| A saved HAR file or mitmproxy flow file, handed to the scout | The same as a capture | [Decision 0521](../../decisions/0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md), point 5 | Designed, not built (package RE1) |
| A reverse-engineering MCP server the person mapped, such as GhidraMCP, ida-pro-mcp, or r2mcp | Decompiled text, symbols, and cross-references, at `inferred` | [Decision 0521](../../decisions/0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md), point 3; a `discovery` mapping of [section 304](../3-packs/304-the-mcp-pack.md) | The mapping is built; the documentation and example are package RE2 |
| An installed decompiling engine | Decompiled text of a file the person handed the scout, at `inferred` | [Decision 0343](../../decisions/0343-the-decompiling-engine-is-a-discoverer-of-the-provider-contract-that-starts-only-a-pinned-program-and-reads-one-form.md) | Contract built (package X6); the first engine's adapter is package RE3 |
| A firmware image | What the image holds, read as a file | [Decision 0316](../../decisions/0316-firmware-is-inspected-by-an-optional-provider-and-updated-by-one-operation-through-the-devices-own-sequence.md) | Designed |
| One program's traffic, through an interception proxy that only that program trusts | The program's requests to its own service | [Decision 0522](../../decisions/0522-process-scoped-observation-at-build-time.md), point 1 | Designed, not built (package RE4) |
| One program's calls to the operating system, traced without injecting | Which files, keys, addresses, and services it reached | [Decision 0522](../../decisions/0522-process-scoped-observation-at-build-time.md), point 2 | Designed, not built (package RE5) |

[REA (Reverse Engineer Anything)](https://github.com/morluto/rea), an MIT-licensed command-line tool and MCP server for understanding software without its source, is the prior work this design learned most from. It was studied from source at one commit ([research note 16](../../research/16-rea-methods.md)), and its methods are adopted afresh in this design's terms, with no code taken and no dependency ([decision 0053](../../decisions/0053-rea-is-studied-for-method-and-used-only-as-an-optional-provider.md)). Like any reverse-engineering MCP server, a person may map it through the MCP pack as a read-only discovery source, whose findings are `inferred`; the product does not bundle or start it ([decision 0276](../../decisions/0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md), point 7, as [decision 0521](../../decisions/0521-agent-driven-reverse-engineering-for-interoperability-is-in-scope-at-build-time.md), point 3, amends it). Where the two differ on purpose, this design enforces effects and verifies every write.

An agent may also run any reverse-engineering program in its own client. The product neither sees nor forbids that; what reaches it is a draft, held to the lines above.

## Who starts what

Process-scoped interception and tracing start only by a person, on the engine's own page, for one program the person names, and never by default; an agent may ask for one, as it asks for a capture. A mapped reverse-engineering server and an installed decompiler are off until a person maps or installs one. Nothing here is offered on a server.

## Kept out

| It does not | Because | Kind |
| --- | --- | --- |
| Inject code into another program | It changes the program observed, and it is the usual means of defeating a protection | Choice ([decision 0522](../../decisions/0522-process-scoped-observation-at-build-time.md)); rule 5 for a protection |
| Attach a debugger to a program the person did not build | It reads and can change another process's memory, which modern systems protect | Choice ([decision 0522](../../decisions/0522-process-scoped-observation-at-build-time.md)); rule 5 for a protection |
| Relax a system's protection in order to trace | It defeats a protection | Rule 5 |
| Install a trust root for the whole system or the user's account | It weakens every other program's connections while it stays | Choice ([decision 0522](../../decisions/0522-process-scoped-observation-at-build-time.md)) |
| Bundle or start an outside reverse-engineering project on its own | Size, licences this project does not take, and a tool surface that changes often ([decision 0276](../../decisions/0276-what-the-scout-may-learn-from-a-program-itself-and-by-which-means.md), point 7) | Choice |
| Bind a reverse-engineering server's tool to an operation | Its answer about a file is not an interface of the system, and nothing could be verified against it | Choice ([section 304](../3-packs/304-the-mcp-pack.md)) |

## The law, as background

Reverse engineering for interoperability is a recognised purpose in [Directive 2009/24/EC](https://eur-lex.europa.eu/eli/dir/2009/24), Articles 6 and 7, and in [17 U.S.C. §1201(f)](https://www.law.cornell.edu/uscode/text/17/1201); the [EFF's FAQ](https://www.eff.org/issues/coders/reverse-engineering-faq) explains the American position. This is background for the design, not legal advice. A person's licence, a system's terms, and an organization's policy still apply, and the person answers for them.
