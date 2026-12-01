---
name: add-a-write
description: Draft a tool that changes data in a wrapped system (creates, updates, or deletes a record) with Anything2MCP, as plain target files that a person reviews and publishes. Use when the person asks for a tool that writes, saves, submits, or sends, over a target that already exists in the project.
license: MIT
---

# Add a write

A write is drafted by you and approved by a person. You write it as plain
target files; you never approve it, publish it, or handle a secret's value.
The server's MCP prompt `add_a_write` says the same for the version it
runs, and `docs.get` with the topic `operations` gives every field.

## 1. Draft the files

Write them with your own file tools in the target's folder, or with
`draft.write`, which refuses a file that does not read as its kind. A write
needs:

- **An operation** in `operations/<tool>.yaml`, named
  `{target}_{module}_{object}_{verb}`, with:
  - `effect`: `write` when the system lets the value be read back,
    `irreversible` when it gives nothing to read back. An irreversible
    operation is approved by a person as that, is never sent twice, and its
    result is never called verified.
  - `hazard`: `none`, or what else it could damage: `data_elsewhere`,
    `sends_outside`, `device_function`, or `physical`. Any hazard but
    `none` needs `effect: irreversible`, and a person approves every run.
  - `key` or `identity`: how the record is found again.
  - `commit_points`: how many times the system saves, at least 1.
  - one binding with `status: draft` and a **read-back**: the read that
    fetches the record after the save so the engine can compare it. Never
    write `status: verified`; only promotion does that.
  - a `description` that says what it changes, its side effects, and when
    to use a neighbouring tool instead.
- **An offline test** in `tests/<tool>.yaml` and **its fixture** under
  `fixtures/`, with synthetic values only. The fixture answers the look
  before the save and the read-back after it, as a list in that order, and
  records the request the save must send in `<step>.request.json`. A write
  test with no request file is not run.

Never put a password, token, cookie, or key in any file. Where the write
needs a credential, the target's `auth.yaml` names it by reference, and a
person enters its value through `a2m_secret_request`'s link.

## 2. Lint and test

1. Call `a2m_draft_lint` and fix every problem.
2. Run the offline tests: `test.run` (through `a2m_action_run`). It runs the
   write in a ledger of its own against the fixture: nothing reaches the
   system. Fix the files until every test passes.

A drafted write is not tried against the system; `a2m_draft_try` is for
reads.

## 3. Hand it to the person

Call `a2m_draft_ready`, or `publish.request` when the write is the only
thing left. Promoting a write's first binding and publishing are a person's
acts: the answer is `needs_person` with a link. **Give the person the link
and stop.** On that page they read exactly what will be published and the
gates' results, and they carry it out with their computer's own prompt.

Afterwards, `a2m_target_status` says where the target stands.

## What you never do

- Approve, promote a write, or publish. There is no tool for it.
- Send a write the person has not approved. Test it offline, against
  fixtures, and on a live system only on the test records the person
  declared.
- Ask for, type, read, or store a secret's value.
