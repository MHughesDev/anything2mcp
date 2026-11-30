# 0508. Every door gets every change, and the agent plugin serves one combined toolset

**Status:** Accepted. Owner decision, taken on 2026-11-28: the owner gave the lead authority over every decision of this direction, and this record states it in the lead's words ([decision 0231](0231-the-owners-direction-is-written-in-exact-words-of-the-agents-own.md)). It sharpens [decision 0496](0496-agents-are-the-front-door-and-the-engine-is-the-gated-runtime-behind-them.md) points 2, 3, and 6, and [decision 0498](0498-one-binary-and-pip-and-npm-are-launchers-of-it.md) point 2.

**Date:** 2026-11-28

**Changes:** spec sections [220](../spec/2-kernel/220-actions-and-the-authoring-interface.md), [221](../spec/2-kernel/221-the-tool-surface-agents-see.md), [222](../spec/2-kernel/222-front-doors-and-the-local-engine.md), and [605](../spec/6-running-it/605-packaging-and-release.md); the bindings' generators; the agent packages; CI.

## Decision

1. **Every capability is an action.** Every new capability, the task-shaped build tools and the autonomy tools among them, is an action in `a2m-actions`, so the command line, REST, MCP, and the generated clients all get it. Nothing is MCP-only but the instructions and the prompts.
2. **Tool names are the generated faces of actions,** `a2m_<noun>_<verb>`, as section 222 maps them. The task-shaped tools are `a2m_target_wrap`, `a2m_scout_report`, `a2m_draft_lint`, `a2m_draft_try`, `a2m_draft_ready`, `a2m_target_status`, `a2m_secret_request`, and `a2m_drift_report`, and the autonomy tool is the face of `autonomy.request`. A test holds that every listed authoring tool resolves to an action.
3. **Sign-in keeps its existing name.** The direction gave a sign-in request a tool name of its own, `signin_request`. The action that does it exists already as `session.login`, whose face `a2m_session_login` is in noun-verb form and is a public interface since its phase shipped. It is kept, and no second action of the same meaning is added: the glossary allows one name for one thing (AGENTS.md, "One vocabulary").
4. **The instructions and prompts on the command line.** Their text has one source, the guides of `a2m-actions`. `docs.get` serves the guides already; the four prompts' guides and the instructions become its topics, and `anything2mcp guide [topic]` is a shortcut for `docs.get`.
5. **One combined toolset for the agent plugin.** The entries of the Claude Code plugin and the Agent Plugins package start `anything2mcp stdio --toolset agent`: the authoring tools of `build`, the control tools of `use`, and the published tools, with the published list capped by a setting, 50 by default, and the rest reached through `a2m_tool_search` and `a2m_tool_call`. The `build` and `use` toolsets stay, for the HTTP door and for a person who wants either alone.
6. **The thin clients' surface is an input to their generators.** The generators take the trimmed surface (search, call, get a run, resume, cancel) as a list, so a regeneration cannot add the rest; the generic `call(action, input)` stays. A test holds the list.
7. **One version source.** The workspace's version in `Cargo.toml` is the one version: the wheel, the npm packages, both plugin manifests, and the pinned `npx` and `uvx` entries take it, and a CI check fails when any differs.
8. **Package pages from the README.** The PyPI and npm descriptions are generated from the README's plugin-first quickstart, and a check fails when they differ from what the generator writes.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Add `signin.request` beside `session.login` | Two names for one act |
| Two plugin entries, `build` and `use` | Two servers in the client, against decision 0506 |
| List every published tool in the combined toolset | An agent's context fills with definitions; tool choice degrades past about 30 to 50 (section 221) |
