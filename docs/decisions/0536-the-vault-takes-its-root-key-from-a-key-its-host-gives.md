# 0536. The vault takes its root key from a key its host gives

**Status:** Accepted. A design decision under the owner's direction recorded in [decision 0535](0535-a-target-and-a-stored-secret-are-removed-through-the-registry.md), point 1; any agent may supersede it with evidence. It meets item 4 of [issue 49](https://github.com/MHughesDev/anything2mcp/issues/49). The owner had not read this record when it was written.

**Date:** 2026-12-09

**Changes:** [section 216](../spec/2-kernel/216-the-vault-and-its-keys.md) (where the root key lives) and [section 226](../spec/2-kernel/226-configuration.md) (`vault.backend`, `vault.host_key_entry`); the [roadmap](../plan/roadmap.md#a-local-service-wrapped-by-anything2mcp-issue-49) (row LW4); the [technical reference](../reference/technical-reference.md#vault-interface) and its failure codes; `deny.toml`'s note on the vault's crates.

## Context

The vault's root key comes from the operating system's key store, or, where the build has none or the installation asks for it, from a passphrase given at start, through Argon2id and a salt file ([decision 0074](0074-the-vaults-cipher-key-stores-and-other-outside-crates.md), [decision 0220](0220-a-first-run-on-linux-needs-no-administrators-file.md), [decision 0438](0438-the-passphrase-routes-salt-file-records-the-cost-its-root-was-derived-with.md)).

A local application that runs the engine for its person, such as a local MCP service that Anything2MCP wraps, often keeps its own secrets in the operating system's keychain already. It cannot hand the vault a key it holds: it has to invent and keep a passphrase only so that the engine can derive a key from it again, which is the gap issue 49 names.

## Decision

1. **A third route for the root key, `vault.backend = "host_key"`.** Like the passphrase route it is chosen only in the installation's settings file, the one layer `vault.backend` may be set in. Nothing else about the other routes changes: the operating system's store, the passphrase, its floor, its salt file, its cost, and its failures are as they were.

2. **How the key arrives.** The key is 32 bytes. Either:
   - **On the engine's standard input.** `anything2mcp serve --host-key-from-stdin` reads the key from standard input, to its end, as 64 hexadecimal digits in either case, before it opens the vault. A host that starts the engine itself writes the key there and closes the pipe. A command that starts the engine on demand ([decision 0165](0165-a-client-starts-the-engine-on-demand-detached-and-gives-it-the-passphrase-on-a-pipe.md)) reads the key from its own environment variable `A2M_VAULT_HOST_KEY` and hands it on the same pipe, exactly as it hands a passphrase; the engine's environment and arguments never hold it, and the program takes the variable out of its own environment at start so that nothing it starts inherits it.
   - **From a keychain entry the person names.** With the setting `vault.host_key_entry = "<service>/<account>"` (installation layer), the engine reads the entry from the operating system's key store through the crate family it already uses (`keyring-core`, decision 0074): the Keychain on macOS (a generic password with that service and account), the Credential Manager on Windows (a generic credential whose target is `<account>.<service>`, as that store names it). The entry holds the 32 bytes as they are, or the 64 digits as text, in one byte each or, as Windows stores a password, two. On Linux this build has no key store ([decision 0123](0123-the-linux-secret-service-back-end-is-left-out-until-its-store-crate-is-maintained.md)), so a named entry answers `busy`/`key_store_unreachable`, and the pipe is the way.

   No MCP tool, REST route, action, or setting's value carries the key: [rule 4](../../AGENTS.md) keeps secrets out of every face, and the key is the engine's start-up input, not a call.

3. **The derivation is keyed BLAKE2b.** The root is the 48 bytes of BLAKE2b keyed with the host's key, personalized with the 16 bytes `a2m-vault-host/1`, over a fixed label that names the vault's root key and its identifier (`ROOT_LABEL` in `a2m-vault`'s `store/host_key.rs`): the first 32 bytes are the root key, the last 16 the root's identifier, as for the passphrase route. A key of 32 random bytes has its full strength already, so a slow, memory-hard derivation and a salt would only cost time at every start; keyed BLAKE2b is a pseudorandom function, which is what a key derivation from a strong key needs, and the personalization keeps this root apart from anything else the host derives from the same key. There is no salt file: the same key gives the same root on every start and every machine. A test holds the root of a fixed key to a value computed apart from the crate, so that no later build changes it and locks out an installation.

4. **The key is a secret.** It is held in wiped memory and has no `Debug` that shows it. The engine never writes it to a file, a log, a trace, or a result. Its 64 digits are registered with the vault's redactor when the vault is made, so that any text the engine emits is masked in either case. Every failure of the route names what was wrong in fixed words and holds no byte of what was given.

5. **Named failures.** `input`/`vault_host_key_missing` when the route is chosen and no key reached the engine (none on the pipe, none in the variable, no such keychain entry); `input`/`vault_host_key_malformed` when the key is not 64 digits or 32 bytes, or the entry's name is not `<service>/<account>`; `input`/`vault_host_key_mismatch` when the key derives a root whose identifier no wrapped key carries; and `policy`/`vault_host_key_not_enabled` when a key is given, on the pipe or in the variable, and the installation's settings choose another route, so a key is never set aside quietly for a store the host did not mean. While the route cannot be taken the kernel is degraded with the part `vault` and that failure.

6. **The strength is the host's.** `doctor` names the store as "a key given by the host application". Its strength, `host_key`, is not one `StoreStrength::is_weaker` reports: the key is as safe as where the host keeps it, which the engine cannot see. While the engine runs, its process holds the root in memory, as on every route.

7. **No new crate and no new licence.** The keychain is reached through `keyring-core` and its Windows and macOS stores, already in the build. BLAKE2b is `blake2` 0.11, the RustCrypto crate `argon2` already brings, MIT OR Apache-2.0, now a direct dependency of `a2m-vault`. `deny.toml`'s list is unchanged, and records why under it.

## Consequences

- A host that keeps its secrets in the keychain opens the vault with a key it already holds: it writes the 64 digits on the engine's standard input, or names its entry once in the installation's settings.
- Moving an installation between routes is not built: what was wrapped under one root opens under no other, as when the passphrase is changed. That waits on `vault.rotate`.
- The keychain read is proven against the crate family's in-memory store on every machine; against the real Keychain and Credential Manager it runs only on macOS and Windows.

## Alternatives weighed

- **The host's key as the passphrase.** It works today, and costs an Argon2id derivation of a second and 64 MiB at every start, a salt file, and a 16-byte floor written for people, to stretch a key that needs no stretching.
- **HKDF over SHA-256.** As good a derivation, and it would add `hkdf` and `hmac` to the build, where BLAKE2b is already in it.
- **The key as the root itself.** No derivation at all; it would make the root the same bytes as the host's own key, and leave no room for a second use of that key or a later version of this one.
- **A tool or route that takes the key at unlock.** It would put a secret in a call, which rule 4 forbids, and an agent could reach it.
