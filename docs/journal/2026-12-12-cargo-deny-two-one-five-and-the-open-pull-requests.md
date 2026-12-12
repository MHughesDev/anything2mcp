# cargo-deny 2.1.5, and the open pull requests

**Date:** 2026-12-12
**Session:** the lead, bringing the open pull requests to a resting point.

## What happened

- **cargo-deny's action moved from v2.1.1 to v2.1.5** (it runs cargo-deny 0.22.2 in place of 0.20.2). Dependabot's pull request 39 made the same change on 2026-12-01 and was 77 commits behind main. Here the new pin comes from the tag itself (`v2.1.5^{}` is `bb119f76`), and cargo-deny 0.22.2 was run against main's `deny.toml` before the push: advisories, bans, licences and sources all pass, and `deny.toml` needed no change. Pull request 39 is replaced by this one.
- **Pull request 50** (removals and the host-supplied vault key) had main merged into it. Only three index files conflicted, and both sides were kept; no decision or journal number was taken twice.
- **Dependabot's pull request 40** (11 Rust updates, three of them major) is being redone on a branch of its own from main, with each update's API changes made at the root.

## Not done

- Pull requests 51 and 54 each wait on one macOS job that GitHub cancelled for lack of runners ("The job was not acquired by Runner of type hosted"). Only the owner can run such a job again.

## Next

Merge 51, then merge main into 54 and merge it; then open the stacked branches' pull requests (screens and classes, exclusive resource and secret names).
