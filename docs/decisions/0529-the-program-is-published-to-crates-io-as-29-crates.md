# 0529. The program is published to crates.io as 29 crates

**Status:** Accepted. Point 1 is an owner decision of 2026-12-02: the direction is the owner's, the wording is a builder's ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)), and only the owner changes it. It supersedes point 16 of [decision 0242](0242-the-owner-takes-the-recommended-answer-to-every-open-question.md). The rest says how, and is a design decision any agent may supersede with evidence. The owner had not read this record when it was merged.

**Date:** 2026-12-02

**Changes:** the root `Cargo.toml` (the workspace's own crates in `[workspace.dependencies]`, with their versions), the manifest of each of the 29 crates, the platform profiles' folder (from `profiles/` to `crates/a2m-pack-web-ui/profiles/`), `.github/workflows/release.yml` (two jobs), `tools/release_files.py` (`crates`), `tools/versions.py`, CI's documents job, and [publishing setup](../plan/publishing-setup.md), [RELEASING.md](../../RELEASING.md), the README, the guide, and [spec section 605](../spec/6-running-it/605-packaging-and-release.md).

## Context

Point 16 of decision 0242 said the product is not published to crates.io; it is installed through pip and npm. On 2026-12-02 the owner directed that it be available as a crate: `cargo install anything2mcp` should work from crates.io.

**What the builder inferred.** The direction is about how a person installs the program, not about offering its crates as libraries. It starts with the next release, 0.1.1. Version 0.1.0 is not published to crates.io after the fact: it is on PyPI and on the release page already, and publishing it again from today's tree would publish other code under its number.

A crate on crates.io may depend only on other crates on crates.io. `cargo tree -p anything2mcp -e normal,build` reaches 29 crates of the workspace: `anything2mcp` and 28 `a2m-*` kernel and pack crates. None of the 29 names was taken on crates.io on 2026-12-02 (each answered 404 on `/api/v1/crates/NAME`).

## Decision

1. **The program is on crates.io, from 0.1.1.** `cargo install anything2mcp` builds and installs it, with every pack and HTTPS, as `cargo build` does. Each release from 0.1.1 on publishes there, from the release workflow, as it publishes to PyPI and npm. (Owner decision.)
2. **Exactly the 29 crates are published.** Their manifests say `publish = true`; the workspace keeps `publish = false`, so the test stands, the benchmarks, the tools, and `a2m-runner`, which the program is not built from, stay unpublished. `python3 tools/release_files.py crates` holds the published set to the crates the program is built from, in CI's documents job.
3. **The workspace's crates are named once, with a version.** Each of the 28 `a2m-*` crates is declared in `[workspace.dependencies]` with its path and the workspace's version, and the crates name one another with `workspace = true` in their normal and build dependencies. `tools/versions.py --check` holds those versions to the workspace's one version. Dev-dependencies keep a path alone, which `cargo package` drops from a published crate, with any feature that names one; the tests are not built from a published crate.
4. **Every file a crate includes is in its own folder.** A published crate holds its folder and nothing else. The platform profiles, which `a2m-pack-web-ui` embeds, move from `profiles/` at the root into `crates/a2m-pack-web-ui/profiles/`: still one place, now the crate that reads them ([decision 0370](0370-platform-profiles-are-data-in-profiles-and-the-first-one-applied-is-the-identifiers-a-platform-makes.md) named the root folder). The `crates` check fails on an `include_str!` or `include_bytes!` in built code that names a file outside the crate.
5. **The release workflow packages, then publishes.** A job `crates-package` runs on every run of the release workflow: it packs each of the 29 crates as crates.io would receive it and builds each from its package alone (`cargo publish --workspace --dry-run`). The release page waits for it, so nothing is published anywhere unless every crate builds from its package. A job `publish-crates` then publishes them, after PyPI, in the environment `crates-io` ([decision 0484](0484-a-release-is-gated-by-its-environments-and-a-person-approves-every-publish.md)): each crate after those it is built from, in the order `crates --order` prints, skipping a version crates.io already has, so that a run that stopped part way can run again.
6. **Trusted publishing, with one stored token for the first publish.** The job exchanges its short-lived OIDC credential for a crates.io token with `rust-lang/crates-io-auth-action`, pinned by commit. crates.io lets a crate trust a publisher only once the crate exists, so the first publish cannot use it. For that one run the owner puts an API token in the `crates-io` environment's secret `CARGO_REGISTRY_TOKEN`; the job uses it only when it is there and says so in a warning. Once every crate trusts the workflow, the owner deletes the secret. The steps are in [publishing setup](../plan/publishing-setup.md).
7. **`cargo binstall` takes the release's archive.** The `anything2mcp` crate's `[package.metadata.binstall]` points at the standalone archive of the machine's target on the release page, with the names `tools/release_files.py archive` gives. cargo-binstall extracts only regular files, and the archive's `a2m` is a link on Linux and macOS and a `.cmd` script on Windows, so binstall finds no `a2m` program in it; `cargo binstall anything2mcp --bin anything2mcp` takes the archive, and without `--bin` binstall falls back to building from source, as `cargo install` does. The short name `a2m` comes with `cargo install` (where it is a second program) and with every other package.

## Consequences

- A person with Rust installs the program with `cargo install anything2mcp`. On Linux it compiles about 200 crates in release mode and needs a C compiler, for SQLite and the TLS library, as building from source does.
- **On Windows, a build from crates.io links the C runtime dynamically.** The repository's `.cargo/config.toml` links it statically ([decision 0517](0517-windows-builds-link-the-c-runtime-statically.md)), and that file does not travel with a published crate. A program built by `cargo install` on Windows needs the Visual C++ runtime, which a machine set up to build with the MSVC toolchain usually has; the program in the wheel, the npm package, and the archive does not need it.
- **The first publish is slow.** crates.io limits how fast one account publishes crates under new names (a few at once, then about one every ten minutes, on 2026-12-02), so the first run of `publish-crates` waits between crates, for up to about four hours; the job waits until the time crates.io names and sends the crate again. Later releases add versions to existing crates and take minutes. The owner may ask crates.io for a higher limit before the first publish.
- **The trusted publisher's token lasts thirty minutes.** A later release publishes 29 crates within it; if one run outlasts it, running the job again publishes the rest.
- The 28 `a2m-*` crates appear on crates.io as crates of their own. Their API is the program's inside and carries no promise of stability; each description says what it is.
- `cargo package` sees each crate's own folder, so a crate that embeds a file must keep it in its folder. The check in CI says so before the release workflow does.

## Alternatives

- **No crates.io; `cargo binstall` from the release page alone.** binstall reads a crate's metadata from crates.io, or guesses names, so it needs the crate published, or a person typing the URL. It also does not give `cargo install anything2mcp`, which the owner asked for. Rejected.
- **One small installer crate that downloads the release's binary when it is built or installed.** A build that fetches from the network is against crates.io's norms and breaks offline and vendored builds, and it would install a binary that `cargo install` did not build. Rejected as bad practice.
- **All 29 crates, each path dependency given `version = "0.1.0"` in place.** It works, but puts the version in about 200 places for each release to change. Declaring each crate once in `[workspace.dependencies]` puts it in 28, beside the workspace's own version, and `versions.py` holds them together. Rejected for that.
- **Fold the 28 crates into the program's crate before publishing.** It would publish one crate, but undo the kernel and pack layering the audit enforces ([AGENTS.md](../../AGENTS.md), code conventions). Rejected.
- **Give the `a2m` program a `required-features` of a default feature, so that cargo-binstall treats it as optional and plain `cargo binstall anything2mcp` takes the archive.** It would leave `a2m` out of every build without default features, which CI's builds of one pack at a time are, and the product's tests use the `a2m` program. Not taken; the `--bin` form serves meanwhile. Putting a regular copy of the program under `a2m` in each archive would double its size. Not taken either.
- **The full publish of 29 crates.** Chosen.

## What would reopen this

- The owner reversing point 1.
- crates.io refusing the 29 crates, or their rate limit making each release's publish fail.
- A way to publish one crate that keeps the layering, such as Cargo's planned support for bundling private crates into a published one.
