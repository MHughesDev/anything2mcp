# 0551. The December dependency updates, and the Windows crates moved together

**Status:** Accepted. Design decision, made by the worker that took up the dependency group update of 2 December (pull request 40) on a fresh branch. Any agent may supersede it with evidence. The owner had not read this record when it was written.

**Date:** 2026-12-12

**Changes:** point 2 of [record 0146](0146-the-macos-and-windows-presence-prompts-as-built.md), its "no second line of the `windows-sys` family"; the workspace's versions of `windows`, `windows-future`, `saphyr-parser`, and `zbus_polkit`; the design of [`a2m-local`](../architecture/crates/a2m-local.md), its list of outside crates. It leaves `windows-sys` at 0.61, every public contract, and `deny.toml` as they are.

## Context

The dependency bot's pull request 40 raised eleven crates of the Rust group. Eight are compatible releases (`bytes`, `keyring-core`, `zeroize`, `toml`, `toml_edit`, `regex`, `hyper`, `zbus`). Three are breaking: `saphyr-parser` 0.3 to 0.4, `zbus_polkit` 6 to 7, and `windows-future` 0.3 to 0.100. It failed its checks: it did not regenerate the notices file, it did not change the polkit prompt for the new `Subject`, and it raised `windows-future` alone.

`windows-future` cannot move alone. The Windows Hello prompt awaits the `IAsyncOperation` that `windows`' `IUserConsentVerifierInterop` returns, and that type is the `windows-future` of the `windows` release in use. With `windows` 0.62 and `windows-future` 0.100, the two are different types, and `a2m-local` does not compile for Windows (seen here, through a check for `x86_64-pc-windows-msvc`). `windows` 0.100 was never published; `windows` 0.101.0 and `windows-future` 0.101.0 came out together on 2026-11-30, both MIT OR Apache-2.0, with Rust 1.85 as their minimum (the workspace pins 1.100).

## Decision

1. **`windows` and `windows-future` move together, to 0.101.0.** A release of one is taken only with the same release of the other. The code changes are the release's breaking changes as they reach this workspace, and nothing more: a `BSTR` is no longer `Display`, so the desktop pack's UI Automation and WMI readers decode it through `BSTR::display`, which decodes as the old `Display` did (the same UTF-16 decoding with the replacement character); and `HRESULT::from_win32` is gone, so the stand's test maps its Win32 error through `WIN32_ERROR::to_hresult`, the same arithmetic.
2. **A second line of the family's linker crate, in place of point 2 of record 0146.** `windows` 0.101 links through `windows-link` 0.101, and `windows-sys` 0.61, ours and that of Tokio and other crates, through `windows-link` 0.2.1. Both are now in the Windows tree. `windows-implement` and `windows-interface` leave it, and `windows-reference` and `windows-time` join it. *Instead of* also moving the workspace's `windows-sys` to 0.101: the tree would still hold 0.61 for the crates that are not ours, so the second line would stay, at the cost of a change through five more crates that the update did not ask for. Point 3 of record 0146, bindings generated over one `windows-core`, stays rejected for now and is reopened as it says, with the move of `windows-sys`.
3. **`zbus_polkit` 7.1.0.** A `Subject` now borrows, with a lifetime, and takes the process's uid as the signed number polkit reads: the prompt names its own process as a `Subject<'static>` and gives its real uid through `cast_signed`. Nothing else the prompt calls changed in a way it sees. `zbus_polkit` 7 needs `zbus` 6.5, which the lock already holds at 6.6.0. Its new `agent` feature is on by default; the workspace takes no default features, so it stays out.
4. **`saphyr-parser` 0.4.1.** Its one breaking change: a block scalar's place starts at its `|` or `>`, as libyaml has it, not at the first line of its text. A diagnostic about a block scalar in a target file now names the place of its indicator, which is most often on the line of its key. *Instead of* moving the place back to the text in `a2m-files`: the indicator is where the value is written, and the parser's own rule is one less thing to keep. A test holds the new place. 0.4.1 also fixes five places where the parser read valid YAML wrongly or refused it.
5. **The newest patch of each.** `hyper` is taken at 1.13.1, a patch newer than the pull request's 1.13.0; every other crate is at the release the pull request named, the newest on 2026-12-12.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Leave `windows-future` at 0.3, and the `windows` line at 0.62 | Possible, and the smaller change, but the 0.62 line has had no release since October 2025, and the move needed seven one-line changes |
| Take `windows-future` 0.100 alone, as the pull request did | It does not compile: its operation type is not the one `windows` 0.62 returns |
| Move `windows-sys` to 0.101 at the same time | Point 2: the second line stays for crates that are not ours, and the change is five crates wider than the update |

## What was run, and what was not

- On Linux: the repository's gate, `tools/gate.py`: the documentation audit, formatting, and the lints of the whole workspace for Linux and, through its stand-ins for C, for Windows and macOS, all clean. Every test of the workspace, run with `cargo test --workspace`, passed but one sign-in in a window that ran out of its time while other builds loaded the machine, and passed alone. The lints and tests of CI's TLS-off job, clean; `cargo-deny check`, passed; the notices file regenerated and checked.
- Not run: anything on Windows or macOS. The Windows Hello prompt, the desktop pack's UI Automation and WMI readers, and the desktop stand's tests are type-checked and linted for `x86_64-pc-windows-msvc`, not run or linked; CI's Windows job runs their tests, and the prompt itself is a person step. Nothing here is macOS-only code.
