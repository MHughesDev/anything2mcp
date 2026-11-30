# 0497. The home-server shape is the next release, and a person approves there with a passkey

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this session's direction, and this record states the design the owner's direction set, in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It is a design for the next release ([decision 0495](0495-the-first-release-is-the-solo-shape-with-its-core-loop-and-six-packs-and-the-rest-is-preview-next-or-held.md), group 3); nothing in it is built in this session. For the home-server shape only, it supersedes the inward half of [decision 0208](0208-the-first-release-reaches-what-the-persons-machine-reaches-and-serves-on-that-machine-only.md) (the engine serves on that machine only) and the sentence of [spec section 216](../spec/2-kernel/216-the-vault-and-its-keys.md) that the engine never keeps a key on disk in the clear. The solo shape keeps both.

**Date:** 2026-11-28

**Changes:** [spec section 601](../spec/6-running-it/601-deployment-configurations.md) (a home-server row and its design), [section 216](../spec/2-kernel/216-the-vault-and-its-keys.md) (where the root key lives on a headless Linux machine), [section 503](../spec/5-security/503-approval-and-sign-in-surfaces.md) by reference (how presence is proved in this shape), the roadmap's rows for the next release.

## Context

A person who has a machine of their own at home, always on, wants their tools served from it and reached from a laptop or a phone. Spec section 601 already designs the workstation service: one background service on a machine, with local HTTP beside stdio. Three things stop that shape from serving a person from another device: the approval prompt is the operating system's own, which a person on another device cannot see; a headless Linux machine has no key store for the root key; and nothing yet authenticates a caller that comes over the network.

## Decision

1. **The configuration.** The home server is the workstation-service shape of section 601, on a machine the person owns, served over Streamable HTTP (package 6.2) behind TLS.
   - The `use` toolset is served on the network.
   - The `build` toolset is served on the loopback address only, unless a protected setting allows it on the network. Changing that setting is a person's act, with proof of presence.
2. **Approval from another device, by passkey.** In this shape only, the approval page and the sign-in page are served to the person's signed-in device, and presence is proved by a WebAuthn assertion with user verification required, from a passkey the person registered for this server, in place of the operating system's prompt.
   - The approval is still bound to the hash of the diff it approves ([decision 0012](0012-approvals-happen-out-of-reach-of-the-agent-and-bind-to-the-diff.md)): the WebAuthn challenge carries it.
   - No agent can approve: the passkey ceremony needs the person's device and its user verification, which no tool reaches.
   - The solo shape keeps the operating system's presence prompt.
3. **The root key on a headless Linux machine.**
   - Where a TPM is present: the root key is sealed with `systemd-creds` to the TPM, and the service unit hands it to the engine at start.
   - Where none is: a root-key file that only an administrator can read. The engine refuses to start when any other account can read the file or its folder, and `doctor` reports this store as weaker than a TPM.
4. **Callers authenticate.**
   - A remote connector authenticates with OAuth, with the engine as the resource server, as section 6.2 designs.
   - A home-built agent authenticates with a pairing token the person makes on the engine's page.
   - Both are revocable and listed, with when each was last used.
5. **A target moves from laptop to home server** through git, or as a signed `bundle`, as section 601 already says ("build once, promote anywhere"). The home server publishes it with its own gates and its own person's approval.

## What was inferred

- "Passkey approval from another device" is read as WebAuthn with user verification required, the passkey registered to this server's relying-party identifier; a passkey without user verification is refused.
- The pairing token is a bearer secret the person sees once on the engine's page; the agent's configuration holds it. It is one of the secrets the redactor knows.
- Serving the `build` toolset on the network is off by default and protected, because a manipulated agent elsewhere on the network could otherwise draft and try against the person's systems.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Keep the OS prompt and require the person at the machine | The machine is headless; the person is elsewhere |
| A one-time code sent to the person | A code can be read and typed by an agent with access to the person's messages |
| A passphrase-derived root key typed at each start | A home server restarts unattended |

## Revisit if

A common browser or device cannot complete a WebAuthn ceremony with user verification; or `systemd-creds` is unavailable on a common distribution.
