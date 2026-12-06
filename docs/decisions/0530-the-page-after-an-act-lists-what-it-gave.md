# 0530. The page after an act lists what it gave

**Status:** Accepted. A design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-06

**Changes:** `crates/a2m-local/src/surface.rs` (the act's answer page), `crates/a2m-local/src/pages/answer.html`, and the Windows Hello prompt's sentence in `crates/a2m-local/src/presence/windows_hello.rs`.

## Context

Field test 12 found that the page a person sees after carrying out an act, such as a publish, showed the act's result as raw JSON inside a sentence, cut off at 2,000 characters ([field test results](../reviews/field-tests.md), finding 3). A publish's result holds the evidence of every gate it passed, so the cut fell inside that evidence, and the person read a fragment where a sentence belonged. The same field test found that the Windows Hello prompt can open behind the browser while the page waits, and that the page did not say so (finding 2). Both are on the first screen a new person sees after their first approval, and the project is preparing its first public launch.

**Alternatives weighed.**

- *A sentence written for each action.* A publish would read "Version 1.0.0 of `example` is published". It reads best, but it puts knowledge of each action into the person surface, which then has to change with every action's result; knowledge lives in one place (rule 8).
- *Keep the JSON and raise the limit.* A long result is still unreadable, and some limit is still needed.
- *A list of the result's fields* (chosen). It holds for every action with no knowledge of any, shows a publish's version, tools, and state plainly, and never cuts a structure part way.

For the Windows prompt, bringing the dialog to the front was weighed: Windows lets a background process take the foreground only in narrow cases, and the ways around that imitate the person's input, which this project does not do (rule 5); nor could any change be tried on Windows from the build session. Saying where to look can be tested everywhere.

## Decision

1. **The page after an act lists what the act gave.** Each field of the result is shown by its name: a plain value as text (`yes` or `no` for a truth value), a list of plain values one after another, and a deeper structure by its size, with the words that the program that asked has it whole. A null field is not shown. At most 40 fields are listed, then a line names how many more there are. A single value longer than 2,000 characters is cut with a mark that says so. Every value is escaped; nothing from the result is markup.
2. **The sentence above the list says what happened,** names the action, and says the program that asked can call it again to be told.
3. **Where the prompt is Windows Hello, the pages say it can open behind other windows** and that it is then on the taskbar, as Windows Security. The sentence is part of the prompt's description of itself, which the approval and act pages already show above the buttons.

## Consequences

- A publish's page shows its target, version, tools, and `current` as a person reads them, and its gate evidence as a count. A test holds the list to that, to escaping, and to showing no raw JSON.
- Finding 3 of field test 12 is closed. Finding 2 stays open for the dialog itself: the page now says where to look, and the dialog still opens where Windows puts it.
- A person who wants the whole result reads it from the program that asked, as before.
