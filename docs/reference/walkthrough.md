# Walkthrough: your agent builds an MCP server over an order system

What a session with Anything2MCP looks like, end to end, on one machine, against the built-in test application, an imaginary order system with a sign-in. Your agent is connected over MCP with the `agent` toolset ([connecting agents](../guide/connecting-agents.md)); you only answer when it gives you a link. Outputs are shortened. Every tool named here exists; this page is illustrative, and the flow it shows is tested end to end in CI by `crates/anything2mcp/tests/quickstart.rs` and the tests of each step.

## 1. You ask

> Use anything2mcp to make tools for the order system at http://127.0.0.1:4010. I want to read orders and add line items.

## 2. The agent wraps the system

The agent calls `a2m_target_wrap` with the address, the kind (`web`), and a name. One call makes the folder a project if it is not one, adds the target, and runs the scout, which identifies the system, reads what it publishes about itself, and looks at it live. It writes nothing to the system.

```json
{"ok": true, "result": {"target": "example", "surfaces": ["web"],
  "sign_in": "form", "state": "needs_person"},
 "next": {"tool": "a2m_session_login", "args": {"target": "example"},
          "when": "the scout needs a signed-in session to look further"}}
```

## 3. You sign in, once

The agent calls `a2m_session_login`, which answers with a link. You open it and sign in to the order system on the engine's own page, in a browser profile Anything2MCP owns. Your password goes into the vault; the agent never sees it.

## 4. The agent reads the report

`a2m_scout_report` says what was found, what was drafted as plain files, which reads were tried and proved, and what the agent should look at first. The agent reads only the parts it needs.

```text
Drafted reads: 6: 5 proven, 1 failed, 0 not tried.
Look at first: the read `example_orders_stock_get` failed 1 of 3 trials.
```

## 5. The agent drafts what needs judgment

The agent names the reads, removes the one it does not want, and drafts the write you asked for, `example_line_item_upsert`, as plain files in the target's folder. `a2m_draft_lint` checks every file and names each problem with its fix; the agent fixes them until lint passes. `a2m_draft_try` runs a drafted read against the live system in a sandbox.

## 6. The agent prepares the publish

`a2m_draft_ready` records an offline test for each proven read (a real read, every value replaced by an invented one), promotes each binding on that evidence, runs the checks, and asks you to publish:

```json
{"ok": true, "result": {"state": "needs_person",
  "publish": {"link": "http://127.0.0.1:52817/act/…",
              "tools": ["example_orders_get", "example_orders_list"]}}}
```

The write takes the path of the `add_a_write` prompt: the scout drafts reads only, and a drafted write cannot yet be tried before it is published, so the agent writes its offline test by hand against a test record the target declares, and asks you to promote its binding and to publish it.

## 7. You approve

The page lists what will go live, ordered by risk, and which checks ran. You press **Carry out** and confirm with your operating system's prompt. The version is published, and immutable. The write's promotion and publish come to you on the same kind of page.

## 8. The agent reads

```json
{"ok": true, "result": {"run_id": "r_41c0", "tool": "example_orders_get", "status": "completed",
  "result": {"order_id": "A-100", "status": "draft", "lines": 3}}}
```

## 9. The agent writes, and you approve the change

The agent calls `example_line_item_upsert` to add three lines to order A-102. Nothing is sent yet:

```json
{"ok": true, "result": {"run_id": "r_8f21", "status": "needs_approval",
  "summary": "3 line items: 3 to create. Waiting for approval.", "link": "http://127.0.0.1:52817/approve/…"}}
```

You open the link, read the change record by record, press **Approve**, and confirm with the prompt. The agent calls `a2m_run_resume`: the engine records the intent, sends the write once, reads each line back from the order system, and compares.

```json
{"ok": true, "result": {"run_id": "r_8f21", "status": "completed",
  "summary": "3 line items verified: 3 created."}}
```

## 10. Again

The same call with the same input returns `completed` with every record unchanged, and writes nothing. Resuming the finished run sends nothing either.

## What this shows

- You signed in once, approved the publish, and approved the write. Nothing else needed you.
- You wrote no file by hand, and changed no setting.
- Every answer told the agent what to do next, and nothing large entered its context.
- The write was recorded before it was sent and read back after; the second run changed nothing.

The same guarantees are held by tests on Windows, macOS, and Linux, and by field tests against open-source software the project runs itself; the [README](../../README.md#why-you-can-trust-it) gives the evidence.

Every step has a command-line form for people, such as `anything2mcp target wrap`, `anything2mcp scout report`, `anything2mcp ready`, and `anything2mcp call`; the [README](../../README.md#try-it-from-source) shows them.
