# 2026-12-12: The December dependency updates

**Session:** one worker, asked to take the dependency bot's pull request 40 (eleven updates of the Rust group, 2 December, 24 commits behind `main` and red) and do the same updates properly on a fresh branch. Branch `claude/rust-deps-december`, from `main` at `6646e69f`. Not pushed; no pull request opened.

## State at the end

Every update of pull request 40 is in, `hyper` at a newer patch, and `windows` moved with `windows-future` ([decision 0552](../decisions/0552-the-december-dependency-updates-and-the-windows-crates-moved-together.md)). Pull request 40 is superseded by this branch once it is pushed; it was not closed or commented on.

## Done

- **Compatible updates, lock only:** `bytes` 1.12.2, `keyring-core` 1.1.0, `zeroize` 1.9.2, `toml` 1.2.3, `toml_edit` 0.25.21, `regex` 1.13.2, `hyper` 1.13.1 (pull request 40 had 1.13.0), `zbus` 6.6.0. No code change.
- **`zbus_polkit` 6 to 7.1.0.** `Subject` borrows, with a lifetime, and takes the uid as `i32`: `own_process` in `crates/a2m-local/src/presence/polkit.rs` returns a `Subject<'static>` and passes the real uid through `cast_signed`.
- **`saphyr-parser` 0.3.4 to 0.4.1.** A block scalar's place now starts at its `|` or `>`; `a2m-files` takes the parser's place as it is, and a new test, `a_block_scalar_is_placed_at_its_indicator`, holds it. A changelog line.
- **`windows-future` 0.3 to 0.101, with `windows` 0.62 to 0.101.** `windows-future` 0.100 alone, as pull request 40 had it, does not compile: the Hello prompt's operation type is `windows`' own `windows-future`. `BSTR` lost `Display` (six reads in the desktop pack's UI Automation and WMI back ends now use `BSTR::display`), and `HRESULT::from_win32` is gone (the desktop stand's test uses `WIN32_ERROR::to_hresult`). `windows-link` 0.101 now sits beside 0.2.1; decision 0552 replaces point 2 of record 0146 for that.
- **Pull request 57, later the same day.** The bot closed pull request 40 and opened 57, the eleven and nine more. The eight compatible ones are in, lock only: `tokio-postgres` 0.7.19, `bytes` 1.12.2, `rustls` 0.23.48, `rcgen` 0.14.12, `sha2` 0.11.3, `getrandom` 0.4.4 (with `r-efi` 7, UEFI only), `command-fds` 0.3.4 (with `nix` 0.32), `object` 0.41.1. `windows-sys` 0.101 is not, by point 2 of decision 0552. rustls 0.23.48 deprecates `crypto::ring::default_provider` (no post-quantum key exchange), which is why 57 failed its lints: ring stays the provider, as record 0084 chose it, and its three uses (`a2m-auth`'s TLS, the example application's stand and harness) carry `expect(deprecated)` naming decision 0552, point 6.
- `THIRD-PARTY-NOTICES.txt` and its copy regenerated, which pull request 40 had not done; the design of `a2m-local` and the comment in `Cargo.toml` carry the new versions.

## Proof run here, on Linux

- `python3 tools/gate.py`: the documentation audit, failure codes, workflows, contracts, release workflow, formatting, the workspace's lints, and the lints for `x86_64-pc-windows-msvc` and `aarch64-apple-darwin` (with the gate's stand-ins for C) all green; its notices step red until the notices file was regenerated (`python3 tools/notices.py check`: 0 problems after), and its test step died when the disk filled.
- `cargo test --workspace --locked --no-fail-fast`, run again on its own: every test passed but one, `expired_session::an_expired_session_returns_needs_login`, whose sign-in in a window did not end within its 180 seconds while other builds loaded the machine; run alone, it passed in 3 seconds.
- CI's TLS-off job: its `cargo clippy` with warnings denied, clean; its `cargo test`, 572 passed, none failed.
- `cargo-deny` 0.20.2 `check`: advisories, bans, licences, and sources ok. A new duplicate warning, `windows-link` 0.2.1 and 0.101.0, as decision 0552 says.
- `python3 tools/docs_audit.py`: no findings.
- Not run: anything on Windows or macOS. The Hello prompt, the desktop pack's Windows back end, and the desktop stand's Windows tests are type-checked and linted only.

## Learned

- A bot's group update can raise one crate of a family whose types are shared with another crate it leaves behind. The Windows lint, which the gate runs on Linux with stand-ins for C, shows such a break before CI does.
- The disk of this machine filled during the gate's test step (a linker died with a bus error) while a second build ran beside it; the tests were run again on their own.

## Changed in the design

Decision 0552; the design of [`a2m-local`](../architecture/crates/a2m-local.md), its outside crates; a changelog line. No roadmap package is this work.

## Noticed, not acted on

- `windows-sys` stays at 0.61; moving it, and the generated bindings of record 0146 point 3, are one later step.
- The `Cargo.toml` comment over the presence prompt's crates says `windows` is for that prompt "and nothing else"; the desktop pack and its stand use it too.

## Decided without the owner having read it

Decision 0552, a design decision.

## For the owner

Nothing.

## Next

Push the branch, open its pull request, close pull request 40 as superseded, and merge once CI is green on all three systems; the Windows job is the first run of the Hello prompt and the desktop back end on `windows` 0.101.
