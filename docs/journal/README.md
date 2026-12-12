# Journal

One entry per working session. An agent starts each session with no memory of the last, so this folder is how work carries over. Read the newest entry first. Write a new one before the session ends.

## Entries

Newest first.

| Date | Entry | In one line |
| --- | --- | --- |
| 2026-12-09 | [Wrapping a local service: an exclusive device and a secret's name](2026-12-09-wrapping-a-local-service-an-exclusive-device-and-a-secrets-name.md) | WL8, an input names a device one run holds at a time (0540); WL11, a secret's name comes only from the target's files (0541); WL11b left for the MCP pack |
| 2026-12-09 | [Wrapping a local service: error classes, the chain, and screen models](2026-12-09-wrapping-a-local-service-error-classes-the-chain-and-screen-models.md) | WL9, WL10, and WL7 done in the MCP pack (0537, 0538, 0539): an upstream's codes sorted into classes, the run and chain in `_meta`, and screen models checked before a step acts |
| 2026-12-12 | [Pull request 58 folded into the event streams](2026-12-12-pull-request-58-folded-into-the-event-streams.md) | A stream held to `max_stream_bytes` and each message to `max_message_bytes`, `max_tool_pages`, a notice on an HTTP answer's stream that has the list read again, which no code had held, a session only from a successful answer, and the stream's type read in any case; decision 0533 extended |
| 2026-12-12 | [cargo-deny 2.1.5, and the open pull requests](2026-12-12-cargo-deny-two-one-five-and-the-open-pull-requests.md) | cargo-deny's action at v2.1.5 (cargo-deny 0.22.2), checked against `deny.toml` before the push; main merged into pull request 50; the Rust updates of pull request 40 redone |
| 2026-12-09 | [Wrapping a local service: event streams and a stable address](2026-12-09-wrapping-a-local-service-event-streams-and-a-stable-address.md) | Issue 49's six gaps as WL1 to WL6; WL1, the MCP pack reads an answer sent as an event stream (0533) |
| 2026-12-09 | [Removals, and a key from the host](2026-12-09-removals-and-a-key-from-the-host.md) | `target.remove` and `secret.remove` through the registry (0535, with the owner's direction that Anything2MCP wraps a local device service); the vault's root key from a key the host gives (0536) |
| 2026-12-12 | [The benchmark's macOS stalls, and three fixes beside them](2026-12-12-the-benchmarks-macos-stalls-and-three-fixes-beside-them.md) | Two stalled UI reads on the new macOS runner image (2 of 5 runs, 0 of 13 on the image before), cause not found; a wait that gives up reads the run again (0553), a look's timeout says what it waited for (0554), and the anti-backgrounding launch flags, not proved to cure it (0555) |
| 2026-12-12 | [The macOS browser silences, counted and named](2026-12-12-the-macos-browser-silences-counted-and-named.md) | Over 60 runs, 5 of 171 macOS test and benchmark jobs failed on a browser that stopped answering and 2 on a sign-in window that did not end, on every runner image and not at a job's first launch; cause not found; a browser silent as it starts now ends its failure with what it last wrote in its log, which is kept while it runs (0556) |
| 2026-12-12 | [The December dependency updates](2026-12-12-the-december-dependency-updates.md) | Pull request 40's eleven updates done again: `zbus_polkit` 7 and `saphyr-parser` 0.4 fixed at the root, `windows` moved with `windows-future` to 0.101 (0552), the notices regenerated |
| 2026-12-12 | [A press on a sign-in lasts until the sign-in has ended](2026-12-12-a-press-on-a-sign-in-lasts-until-the-sign-in-has-ended.md) | `expired_session` failing on macOS traced to a race older than PR #54: a press that ended before its window sign-in asked whether its person was there (0551) |
| 2026-12-12 | [cargo-deny 2.1.5, and the open pull requests](2026-12-12-cargo-deny-two-one-five-and-the-open-pull-requests.md) | cargo-deny's action at v2.1.5 (cargo-deny 0.22.2), checked against `deny.toml` before the push; main merged into pull request 50; the Rust updates of pull request 40 redone |
| 2026-12-09 | [The start gate, the discovery profile, and what a long call says](2026-12-09-the-start-gate-the-discovery-profile-and-what-a-long-call-says.md) | Six follow-ups: the start gate held only to a first answer (0134), a discovery under a session prepared in the discovery profile (0547), `long_running` made true (0548), progress from a call's discoveries (0549), the canary test following its run (0550), and offline tests tied to their runtime (0546) |
| 2026-12-09 | [The door waits for a discovery, and a job stops with its runtime](2026-12-09-the-door-waits-for-a-discovery-and-a-job-stops-with-its-runtime.md) | Two follow-ups of the tests under load: the MCP door follows only a call whose answer is its run (0545), and a job in hand stops when its runtime ends, with no panic (0546) |
| 2026-12-09 | [The tests under load, and what their failures were](2026-12-09-the-tests-under-load-and-what-their-failures-were.md) | The nightly's three failures traced to a wait counted before a browser's start, actions answering from a discovery still running, and a discovery's second browser start (0543, 0544) |
| 2026-12-09 | [Dependency advisories and the macOS permission step](2026-12-09-dependency-advisories-and-the-macos-permission-step.md) | `serde_json` past three advisories and `serde` off a yanked release; the macOS permission step stops the permission service by process and shows it in the log |
| 2026-12-07 | [The agent authorization specification](2026-12-07-the-agent-authorization-specification.md) | The owner's specification recorded (0532), audited against the design, and its four gaps sent to packages AZ1 to AZ7 |
| 2026-12-06 | [Preparing the first public launch](2026-12-06-preparing-the-first-public-launch.md) | The page after a publish lists what it gave (0530); the README's first screen, a GIF, and its questions; the MCP Registry entry (0531); the launch plan, with AD2 `demo` as its blocking gate |
| 2026-12-01 | [0.1.0 published, and five packages merged behind it](2026-12-01-zero-one-zero-published-and-five-packages-merged.md) | 0.1.0 on PyPI and its release page; the release notes' length and the npm path fixed; decisions 0521 to 0526 merged into pull request 42 |
| 2026-12-01 | [The Windows check, the North Star, and the release commit](2026-12-01-the-windows-check-the-north-star-and-the-release-commit.md) | The owner's Windows check passed and its fixes landed; the North Star restated (0519) with a user guide; 0.1.0 prepared on main and waiting on a green run |
| 2026-11-30 | [Agents as the front door, autonomy, and modules](2026-11-30-agents-as-the-front-door-autonomy-and-modules.md) | Decisions 0495 to 0514: the first release cut down, agents as the front door, autonomy levels set by a person, packs as modules; pull requests 30 and 31 |
| 2026-11-26 | [The whole design for the first release](2026-11-26-the-whole-design-for-the-first-release.md) | Pull request 28 merged; the owner puts the whole design, the shared server with it, into the first release (0494) |
| 2026-11-25 | [Handed on to a new session](2026-11-25-handed-on-to-a-new-session.md) | 9.1c and the stretch's fixes in pull request 28; the first release back to its full scope (0493); a page for the next cloud session |
| 2026-11-25 | [The preview made ready](2026-11-25-the-preview-made-ready.md) | FT6 and its four fixes, W2d and W2e, the desktop pack's start and probe, four actions; 0.1 made a preview by the owner, its release commit prepared, and a Windows tester kit from CI; 183 of 212 |
| 2026-11-25 | [The first hour, twice, and faster checks](2026-11-25-the-first-hour-twice-and-faster-checks.md) | H-18 measured twice (about 2 min, then 1 min 13 s); capture through to a scout; three systems' faults; CI in shards; 168 of 203 |
| 2026-11-24 | [The exit tests of the finished phases](2026-11-24-the-exit-tests-of-the-finished-phases.md) | For Phases 1, 2 and 4: the exit test, the test that is it, and its result on three systems; two gaps in Phase 1; what the other phases still lack |
| 2026-11-24 | [A gate before every push](2026-11-24-a-gate-before-every-push.md) | CI's Linux checks run here or in sibling sessions before a push; CI keeps its dependencies; 9.1, 8.4a, E4, 4.4 and 3.6's automated half; 119 of 150 |
| 2026-11-24 | [Many lanes at once](2026-11-24-many-lanes-at-once.md) | Up to twenty workers, one per group of crates; FT4's verified write in a field test; plain names; 81 of 149 |
| 2026-11-23 | [The design settled for the next lead](2026-11-23-the-design-settled-for-the-next-lead.md) | The holding folder, the secret-named field, and eight decisions that settle stages 1 to 4, with the build order written for a lead that takes over |
| 2026-11-23 | [The first field test](2026-11-23-the-first-field-test.md) | The owner makes existing software that the project runs itself a testing surface and hands the open questions to the agents; a runner for field tests; the first one, reads of an HTTP service, makes seven findings |
| 2026-11-18 | [The wider reach](2026-11-18-the-wider-reach.md) | The owner widens the scope to what the machine reaches and names the North Star; sign-in, page writes, shadow bindings, the desktop pack on three systems, the network facts, watches' kernel halves; two safety audit rounds answered; pull request 14 merged after five CI rounds, pull request 15 open |
| 2026-11-17 | [The overnight build](2026-11-17-the-overnight-build.md) | The kernel built layer by layer by parallel agents; six test stands; the harness; two spikes; the first pull requests to run on three operating systems, merged as 12 and 13 |
| 2026-11-17 | [The restructure, configuration, and the bar](2026-11-17-the-restructure.md) | The specification rebuilt as 59 sections in seven parts; the first design archived; one plan; configuration and the bar designed; findings built in the core |
| 2026-11-17 | [The architecture, ahead of the code](2026-11-17-the-architecture-ahead-of-the-code.md) | A spine of who defines and joins every interface; a design for each of the 24 crates; five more packs designed; one roadmap to 1.0; the layers redrawn; no product code changed |
| 2026-11-17 | [The rename, the owner's answers, and the rules for working without waiting](2026-11-17-the-rename-and-the-rules.md) | Everything renamed to Anything2MCP; kernel and packs enforced by the audit; MIT; agents no longer wait; the scout designed; the public files written; the core types built; nothing published |
| 2026-11-17 | [The universal design, sections 53 to 66](2026-11-17-the-universal-design.md) | A deep study of REA from source; fourteen new spec sections; six decision records; nothing built or renamed |
| 2026-11-16 | [The owner renames the product Anything2MCP](2026-11-16-anything2mcp-direction.md) | An audit, the REA study, and one long-term plan; nothing renamed or built yet |
| 2026-11-16 | [Lens 6, then slices 0.1, 0.2 up to the publish, and 0.3](2026-11-16-lens-6-and-slice-0-1.md) | One pipeline walked through the design and its joins fixed; the workspace and CI built; the release workflow ready and nothing published; the test application built |
| 2026-11-15 | [Design handoff](2026-11-15-design-handoff.md) | The design is complete and audited; no code exists; Phase 0 is next |

## What an entry contains

File name: the date, then a few words, such as `2026-11-20-slice-0-1-skeleton.md`. Keep it to one screen where possible.

```text
# Date: what the session was about

## State at the end
Where the project stands, in three or four lines. What works that did not before.

## Done
What was built or changed, with the slice number.

## Learned
What the work showed about the design. Hypotheses tested and their results.

## Changed in the design
Sections corrected, decision records added, hypotheses added.

## Noticed, not acted on
Doubts and ideas about parts not yet built.

## Decided without the owner having read it
Records and choices the owner should know about.

## For the owner
Only what needs the owner's own hands. Nothing here stops the work.

## Next
The first thing the next session should do.
```

An entry records what happened, not what was hoped. If something failed or was left half-done, say so plainly; the next agent has only this to go on.
