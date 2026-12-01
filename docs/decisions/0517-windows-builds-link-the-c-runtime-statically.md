# 0517. Windows builds link the C runtime statically

**Status:** Accepted. Design decision, taken on 2026-12-01 by the lead from the owner's Windows check. Any agent may supersede it with evidence.

**Date:** 2026-12-01

**Changes:** `.cargo/config.toml` (new); CI's Windows tester kit steps; [the Windows guide](../plan/trying-the-preview-on-windows.md); the changelog.

## Context

The owner's Windows check (roadmap 3.6, OS5) ran the tester kit on a clean Windows 11 Home laptop. Both `anything2mcp.exe` and `example-app.exe` exited at once with `0xC0000135` (`STATUS_DLL_NOT_FOUND`) and printed nothing: Rust's default on `*-pc-windows-msvc` links the Visual C++ runtime dynamically, and `vcruntime140.dll` was not on the machine. CI's Windows runners have the runtime installed, so no test could see it. Once the runtime was installed by hand, both programs ran and the check went on. The guide promises that nothing else need be installed, and pip and npm deliver the same binary to people who will not know what the runtime is.

## Decision

1. On `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc`, every build of the workspace links the C runtime statically (`-C target-feature=+crt-static`), set once in `.cargo/config.toml`. The binary in the wheel, the npm package, the archive, and the tester kit is that build.
2. CI's Windows job refuses a kit whose `anything2mcp.exe` or `example-app.exe` names `vcruntime140.dll`, `vcruntime140_1.dll`, or `msvcp140.dll`, the DLLs a dynamic build imports.

## Alternatives

| Alternative | Why not |
| --- | --- |
| Document the runtime as a prerequisite | Every person on a clean machine meets a silent exit first; the guide's promise and pip's one-step install would both be false |
| Ship `vc_redist` in the kit and the archives | An installer a person must run, with administrator rights, for every route; and the wheel and npm package cannot run it |
| Set `RUSTFLAGS` in the workflows only | A build from source, and any job that forgets it, would differ from the release; the config file holds every build of the workspace |

## What would change it

A dependency that cannot link with a static runtime, found by CI's Windows build; or a measured cost in size or start time that matters more than a clean machine starting.
