# The first public launch

How Anything2MCP is to be shown to the public for the first time: the gates it must pass first, the order of the weeks, and drafts of every post, ready for the owner to edit. It carries out the [adoption plan](adoption.md) for one event and keeps its rules: agents prepare, and the owner posts, submits, and replies ([what agents do not do](adoption.md#5-what-agents-do-not-do)); every claim made in public is one that the adoption plan's [what may be said, and when](adoption.md#4-what-may-be-said-and-when) marks as sayable now, in the words it allows.

Written 2026-12-06 at the owner's request to prepare a launch. The date and every public act are the owner's.

## The date

**Proposed: Tuesday 12 January 2027.** A launch in the second half of December competes with the holidays. Mid-January leaves four weeks for the gates below. If any gate marked as blocking is not passed by Friday 8 January, the launch moves a week; a first impression that fails to install is not recovered.

## The gates

| # | Gate | Why it matters | State on 2026-12-06 | Whose |
| --- | --- | --- | --- | --- |
| G1 | The page after a publish reads as sentences, not cut JSON | It is the last screen of the first approval | **Passed:** [decision 0530](../decisions/0530-the-page-after-an-act-lists-what-it-gave.md) | Agent |
| G2 | The Windows Hello prompt can be found | A person waits on a page that seems stuck | **In part:** the pages say to look on the taskbar (decision 0530); the dialog still opens where Windows puts it | Agent |
| G3 | Version 0.1.1 is released | The README and the guide already describe `cargo install` from 0.1.1, and the registry listing needs a version whose page carries its marker | **Open:** prepared in the repository; the release is the owner's act ([RELEASING.md](../../RELEASING.md)) | Owner |
| G4 | A person with only `pip` reaches a first published tool in five minutes | Most people who try it will have no checkout and no test system to point at; a first try on their own software is the least safe and least likely to work | **Open, and blocking.** Only a build from source has the test application. Package AD2 of the [adoption plan](adoption.md), a `demo` command that starts the test application from the installed program, closes it. A try with the `file` kind on a folder of the person's own CSV files stopped with `path_not_allowed`, and its fix did not say how to allow the folder (see the journal of 2026-12-06) | Agent |
| G5 | A demonstration a visitor understands in thirty seconds | Without it the README asks a visitor to read four paragraphs | **In part:** `docs/assets/demo.gif` heads the README, made from the product's real output against the test application, trimmed, and stopping at the approval page. The recording package AD9 asks for, with a person passing the prompt, is the owner's | Agent, then owner |
| G6 | macOS | Many early readers use a Mac | **Not available.** The owner has no Mac. macOS is presumed ([decision 0515](../decisions/0515-macos-is-presumed-and-windows-is-proven-by-the-owner-by-hand.md)): built and tested in CI, run by no person. Every post says so in those words and asks Mac users for a report | Nobody; said plainly |
| G7 | Listed where people look for MCP servers | Directories bring visitors for months, and give the launch a few stars to start from | **Ready in the repository:** `server.json` and the packages' markers ([decision 0531](../decisions/0531-the-server-is-listed-in-the-mcp-registry-from-its-pip-package.md)); submitting is the owner's, after G3 | Owner |

## The weeks

| Week | What | Whose |
| --- | --- | --- |
| 7 December | G1, G2, G5's GIF, the README's first screen and its questions, the registry entry, this plan | Agent (done) |
| 7 and 14 December | Release 0.1.1 (G3), then list it in the MCP Registry ([publishing setup](publishing-setup.md#listing-in-the-mcp-registry)) | Owner |
| 14 December | Package AD2, the `demo` command (G4), and the guide's first page rewritten around it | Agent |
| 14 December | Set the repository's topics (`mcp`, `model-context-protocol`, `mcp-server`, `ai-agents`, `rust`, `llm-tools`, `automation`), its website link, and its social preview image (`docs/assets/social-preview.png`, uploaded in Settings, General) | Owner |
| 21 December to 3 January | Submit to the directories below. Ask five to ten people to install it from `pip` on a clean machine, and to say where they got stuck; fix what they find | Owner asks; agents fix |
| 4 January | Edit the drafts below; prepare the first comment; open the good first issues | Owner, from agents' drafts |
| Tuesday 12 January | Launch day, below | Owner |
| 13 and 14 January | The Reddit posts, a day apart; the write-up about how the project is built | Owner |
| The week after | This Week in Rust (by pull request to its repository) and newsletters | Owner |
| About 12 February | A release built from what people reported, and a post saying what changed | Owner, from agents' work |

## Directories

Submitted by the owner, under the owner's account, once G3 is done.

- The official MCP Registry: `mcp-publisher publish` from the repository's root ([publishing setup](publishing-setup.md#listing-in-the-mcp-registry)).
- Directories that index the registry or take submissions: Smithery, Glama, PulseMCP, and mcp.so.
- The community lists named `awesome-mcp-servers`, by pull request, each in the section for building or development tools, with the one-line description from `server.json`.
- The Claude Code plugin marketplace entry already exists: `/plugin marketplace add MHughesDev/anything2mcp`.

## Launch day

- **08:30 US Eastern:** the Show HN post, then at once the first comment below. The X and Bluesky thread at the same time.
- **For the first eight to ten hours,** answer every comment, quickly and plainly. Say what is not true yet as readily as what is.
- **A fix release is ready to cut.** If a fault turns up that day, the agents fix it and the owner releases it the same day, and says so in the thread.
- **Nobody is asked to vote.** Hacker News detects coordinated voting and buries the post. Asking people to try it is fine; asking them to upvote is not.

## What is measured

Stars and visitors (the repository's Insights, Traffic), downloads (PyPI's statistics, and npm's once published), how long a first published tool took for the people who said, issues opened and how fast each was answered. In the first week, the speed of answers matters more than any count. The numbers go in the journal a week and a month after.

## Drafts

Each draft keeps to what the adoption plan's [what may be said, and when](adoption.md#4-what-may-be-said-and-when) allows now. The owner edits them into their own voice before posting. None names a real application.

### Show HN

**Title** (80 characters at most): `Show HN: Anything2MCP – your agent builds verified MCP tools for software you use`

**Link:** the repository.

**First comment:**

> I built Anything2MCP because most software my agent could help with offers it no tools: no API it knows, no MCP server from its maker.
>
> It is an MCP server that gives your agent the tools to build MCP tools over systems you already have access to: web apps, HTTP APIs, command-line programs, databases, files, and other MCP servers. The agent explores a system and drafts tools as plain files; the engine tries them in a sandbox and records offline tests; you read exactly what will be published on a page on your machine and approve it with your operating system's prompt. After that, any MCP client can call the tools.
>
> The parts I care most about:
>
> - No model runs when a tool is called. A published tool is compiled from readable files and does the same steps every time; when the software changes underneath it, it stops with a named reason instead of guessing.
> - A write is recorded before it is sent and read back after. A lost answer is reconciled before anything is sent again. On the test systems, a test kills the process at random points during approved writes, resumes, and asks the system what it stored: the write is there exactly once.
> - An agent can ask, but it cannot approve. Publishing and writes wait for you unless you choose to give it more autonomy.
>
> What is not there yet: it has been tested against the built-in test systems and open-source software I run myself, never against a real business application. It runs on one machine. It is proven on Linux, checked by hand on Windows, and on macOS it is built and tested in CI but no person has run it, so a report from a Mac would help a lot.
>
> It is a Rust core in one program, installed with `pip install anything2mcp` or `uvx anything2mcp`. I would like to hear where it breaks.

### Reddit

Each subreddit gets its own post, a day apart, written for its readers. Read each subreddit's rules on self-promotion before posting.

**r/mcp** — *I built an MCP server that lets your agent build MCP servers over software you already use.* The GIF, then three short paragraphs: what it does, the approval step, and what is not true yet. Ask which systems people would point it at first.

**r/ClaudeAI** — *Claude Code can now make MCP tools for software that has none (with your approval for every publish).* Lead with the plugin: `/plugin marketplace add MHughesDev/anything2mcp`, then `/plugin install anything2mcp@anything2mcp`. Show the four skills. Keep to what the plugin does; do not claim anything about other clients being worse.

**r/LocalLLaMA** — *An MCP tool builder where no model runs at call time.* For readers who run their own models: the agent can be any MCP client, and the tools it builds run without a model at all, so a small local model can call them reliably.

**r/rust** — *Building a deterministic MCP runtime in Rust: a kernel, nine packs, and a write ledger.* Not a pitch. The architecture: the kernel and the packs and the boundary between them, the ledger's nine rules each a test, the random-kill test, typed failure codes declared once per crate, and what was hard. Link to [the architecture](../architecture/README.md).

### X and Bluesky thread

1. The GIF, and: *Most software your agent could help with has no API it knows and no MCP server. Anything2MCP lets your agent build the tools itself, over what you can already see and do, and you approve every publish.*
2. *How it works: the agent explores a system and drafts tools as plain files. The engine tries them in a sandbox, records offline tests, and shows you exactly what will be published. You approve with your OS's own prompt.*
3. *No model runs when a tool is called. A published tool does the same steps every time, and stops with a named reason when the software changes.*
4. *Every write is recorded before it is sent and read back after. Lost answers are reconciled, never sent twice.*
5. *Rust, one program, MIT. `pip install anything2mcp`. Proven on Linux, checked by hand on Windows, untested by a person on macOS: Mac reports welcome.* The repository link.

### The write-up (package AD10)

**Working title:** *What a project built by agents looks like after 500 decision records.*

An outline, for the owner to write or have drafted in full:

1. The rule the project started with: agents plan, build, and merge; the owner does not review; machines hold the gates ([decision 0055](../decisions/0055-agents-plan-build-and-merge-without-waiting-for-the-owner.md)).
2. What keeps it honest: every choice a decision record with the alternatives it weighed; a journal entry every session; a register of design bets, with how many were refuted; CI on three systems that no agent may weaken.
3. What went wrong, and how it was caught: the field tests' findings, with numbers.
4. What the owner still does: the person steps, the Windows check by hand, every release and every public act.
5. What this says about building software with agents, and what it does not.

Every number in it is counted from the repository on the day it is written, as the README's "Why you can trust it" does.

## Good first issues

Drafts for the owner to open before the launch, each labelled `good first issue`. Each is small, has a test to write, and touches one place.

1. **A client profile for another MCP client.** A profile is one TOML file in `crates/a2m-actions/clients/`, saying where the client keeps its configuration on each system and the shape of its entry. Add one, with its case in `crates/anything2mcp/tests/client_files.rs`. The client is named only in the profile, as [decision 0516](../decisions/0516-the-owner-confirms-the-answers-to-the-questions-of-2026-11-28.md) allows.
2. **Say how to allow a folder when the file kind stops with `path_not_allowed`.** Wrapping a folder with `--kind file` and no root set stops with a fix that does not say how to set one. Make the fix name the setting and the command, and test the words.
3. **A row in the troubleshooting guide for each failure a new user is likely to meet.** Take the failure codes from the technical reference that a first try can raise, and add each to `docs/guide/troubleshooting.md` with its fix as the program states it.
4. **Bring the Windows Hello dialog to the front without imitating input** (finding 2 of field test 12). Needs a Windows machine; read [decision 0530](../decisions/0530-the-page-after-an-act-lists-what-it-gave.md) first for what was ruled out and why.

## How the GIF was made

The frames were drawn from the product's own output: `anything2mcp add`, `try`, and `ready` run at a terminal against `example-app`, and a screenshot of the real publish page, taken in a headless browser. Lines were trimmed to fit, not changed. The frames were rendered with Playwright and joined with Pillow, in a scratch folder; nothing of that tooling is in the repository. When the product's output changes, make it again the same way, or replace it with the recording of package AD9.
