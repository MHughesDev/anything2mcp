# Removals, and a key from the host

**Date:** 2026-12-09
**Session:** one builder of several, given items 3 and 4 of [issue 49](https://github.com/MHughesDev/anything2mcp/issues/49) by the lead, with `a2m-actions` and `a2m-vault`; other builders had the MCP pack and the target's address at the same time.

## What happened

- **The owner's direction is recorded** in [decision 0535](../decisions/0535-a-target-and-a-stored-secret-are-removed-through-the-registry.md), point 1: a local service that serves devices over MCP keeps no automations of its own, and Anything2MCP wraps it and owns them, closing what it needs generically. The later records for issue 49 can cite that point.
- **Package LW3, removals** (decision 0535). `target.remove` and `secret.remove`, one row each in the catalog and so four faces each. Drafts never published and a secret no sign-in names are removed for any caller the role allows; a published target, or a secret a sign-in uses, is a person's act whose page says what it affects. Each removal is in the audit log before and after, and is read back (`stale`/`removal_undone`). The issue's `vault remove` is `secret.remove`, the word the other secret actions use. `a2m-auth`, outside this builder's crates, gained the one function a removal needs, `StoredCredentials::remove`.
- **Package LW4, a key from the host** ([decision 0536](../decisions/0536-the-vault-takes-its-root-key-from-a-key-its-host-gives.md)). `vault.backend = "host_key"`: the key comes on `serve --host-key-from-stdin`, or from `A2M_VAULT_HOST_KEY` of the command that starts the engine, which hands it on the same pipe, or from the keychain entry `vault.host_key_entry` names. Keyed BLAKE2b gives the root; `blake2` was already in the build through `argon2`, and the keychain through `keyring-core`, so `deny.toml`'s list is unchanged and says why. The product crate's start path, outside this builder's crates, carries the key the way it carries a passphrase.

## Measured

Nothing with a budget. The host-key derivation is one BLAKE2b call; the passphrase route's Argon2id is unchanged.

## Alternatives weighed

A person need that the dispatcher decides from what a removal affects, against asking inside the handler as `binding.promote` does: the handler was chosen, because it changes no face. HKDF and the key as the root itself, against keyed BLAKE2b: both in decision 0536.

## Not done

Only macOS and Windows can prove the keychain read against the real Keychain and Credential Manager; here it is proven against the crate family's in-memory store. The product test of the host-key route runs on Linux, as the passphrase route's do. Moving an installation from one route to another waits on `vault.rotate`. A published target's versions stay in the store when it is removed; deleting them is not designed.

## Next

The other items of issue 49 are other builders'. Their rows go in the roadmap's section for the issue beside LW3 and LW4.
