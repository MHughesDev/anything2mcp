# 0501. A client's TOML file is edited in one table with `toml_edit`

**Status:** Accepted. Design decision, taken on 2026-11-28 by an agent; the owner has not read it.

**Date:** 2026-11-28

**Changes:** `client.connect` in `a2m-actions`; the workspace's dependencies (`toml_edit` added); `Cargo.lock`; the notices file.

## Context

Decision 0496 ships client profiles for five MCP clients. One of them keeps its servers as tables `[mcp_servers.<name>]` in a TOML file that also holds the person's other settings, with their comments. `client.connect` must set one table there and keep every other byte's meaning. The workspace's `toml` crate reads and writes values only: a file written back through it loses its comments, its order, and its layout.

## Decision

1. A profile's `format` may be `toml`. The command reads the file twice: as a document with `toml_edit`, which keeps every byte of what it does not change, and as values with `toml`. It sets the one table at `key` and the entry's name, written as a table header, with the built fields first.
2. Before writing, it reads the edited text again as values and compares them with the file's values with only that entry set. Any other difference refuses `client_config_refused`, and nothing is written. A key on the way that is not a table written as a header, such as an inline table, is refused the same way.
3. `toml_edit` 0.25.19 is added to the workspace, with only its `parse` and `display` features. It is from the same project as `toml` and uses that crate's parser, writer, and date types, already in the tree. It adds one crate to `Cargo.lock`. Its licence is MIT OR Apache-2.0, on the closed list in `deny.toml`. It is maintained (releases through November 2026) and carries no code for one system.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Write the file back through `toml` | It drops the person's comments and reorders their settings |
| Splice the table into the text by hand, found by its header | A second TOML parser of our own, with the edge cases a maintained one already handles; the values check of point 2 would still be needed |
| Print the block for a TOML client and write nothing | The person would edit the file by hand, which is what the command exists to spare them |

## Revisit if

`toml` itself gains a document form that keeps layout, or a carried profile needs a TOML shape point 2 refuses.
