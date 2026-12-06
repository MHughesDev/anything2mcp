#!/usr/bin/env python3
"""Hold every version the product carries to the one version source, the workspace's in `Cargo.toml`.

Usage, from the repository root:

    python3 tools/versions.py --check            # exit 1 and name each place that differs
    ... --root DIR                               # check another copy of the repository

Decision 0508, point 7: the workspace's `version` in `Cargo.toml` is the one version. This check fails
when any of these differs from it:

- the version each of the workspace's own crates is named by in `[workspace.dependencies]` of
  `Cargo.toml`, which is the version a crate published to crates.io names the others by (decision 0529);
- the pip package's `project.version` in `bindings/python/pyproject.toml`;
- the npm launcher's `version` in `bindings/npm/anything2mcp/package.json`, and the version of each of its
  optional dependencies, the platform packages;
- the platform package template, `bindings/npm/platform/package.json.template`, which must take its
  version from the placeholder `{{version}}` that `assemble-platform.js` fills, and name no version itself;
- both generated plugin manifests, `agent/claude-code/.claude-plugin/plugin.json` and
  `agent/agent-plugin/plugin.json`, and the version of every plugin in `.claude-plugin/marketplace.json`;
- every pinned `anything2mcp@x.y.z` or `anything2mcp==x.y.z` in a file under `agent/`, such as an `npx` or
  `uvx` entry that names the version it starts;
- the MCP Registry entry, `server.json`: its `version` and the `version` of each package it lists.

The registry entry's `name` is held too, since the registry takes a package as the server's only when the
package names it: the pip package's page, `bindings/python/README.md`, must carry `mcp-name: <name>`, and the
npm launcher's `mcpName` must be the name.

A file that is missing, or that cannot be read, is a fault too: unknown means stop. Standard library only.
"""
import argparse
import json
import re
import sys
import tomllib
from pathlib import Path

CARGO = "Cargo.toml"
PYPROJECT = "bindings/python/pyproject.toml"
LAUNCHER = "bindings/npm/anything2mcp/package.json"
PLATFORM_TEMPLATE = "bindings/npm/platform/package.json.template"
PLUGIN_MANIFESTS = ("agent/claude-code/.claude-plugin/plugin.json", "agent/agent-plugin/plugin.json")
MARKETPLACE = ".claude-plugin/marketplace.json"
AGENT = "agent"
SERVER = "server.json"
PIP_PAGE = "bindings/python/README.md"
TEMPLATE_VERSION = '"version": "{{version}}"'

# A pinned version of the program, as an npm or a pip specifier writes it: `anything2mcp@0.1.0`,
# `anything2mcp==0.1.0`. A plugin named in its marketplace, `anything2mcp@anything2mcp`, is no pin.
PIN = re.compile(r"\banything2mcp(?:@|==)(\d+\.\d+\.\d+(?:[-+.][0-9A-Za-z.+-]*)?)")


class Fault(Exception):
    pass


def read(root, relative):
    path = root / relative
    if not path.is_file():
        raise Fault(f"{relative} is missing")
    return path.read_text(encoding="utf-8")


def read_json(root, relative):
    try:
        return json.loads(read(root, relative))
    except json.JSONDecodeError as e:
        raise Fault(f"{relative} is not JSON: {e}") from None


def workspace_version(root):
    try:
        return tomllib.loads(read(root, CARGO))["workspace"]["package"]["version"]
    except (tomllib.TOMLDecodeError, KeyError, TypeError) as e:
        raise Fault(f"{CARGO}: cannot read `workspace.package.version`: {e!r}") from None


def carried(root):
    """Every (place, version) the product carries, and the faults found in reading them."""
    places, faults = [], []

    def take(what, read_it):
        try:
            places.extend(read_it())
        except Fault as e:
            faults.append(str(e))
        except (KeyError, TypeError, tomllib.TOMLDecodeError) as e:
            faults.append(f"{what}: cannot read its version: {e!r}")

    def workspace_crates():
        shared = tomllib.loads(read(root, CARGO))["workspace"].get("dependencies") or {}
        return [(f"{CARGO} `[workspace.dependencies]` `{name}`", spec.get("version"))
                for name, spec in shared.items()
                if isinstance(spec, dict) and str(spec.get("path", "")).startswith("crates/")]
    take(CARGO, workspace_crates)

    take(PYPROJECT, lambda: [(f"{PYPROJECT} `project.version`",
                              tomllib.loads(read(root, PYPROJECT))["project"]["version"])])

    def launcher():
        package = read_json(root, LAUNCHER)
        found = [(f"{LAUNCHER} `version`", package["version"])]
        found += [(f"{LAUNCHER} optional dependency `{name}`", version)
                  for name, version in package.get("optionalDependencies", {}).items()]
        return found
    take(LAUNCHER, launcher)

    def template():
        text = read(root, PLATFORM_TEMPLATE)
        if TEMPLATE_VERSION not in text:
            raise Fault(f"{PLATFORM_TEMPLATE} does not take its version from `{{{{version}}}}`")
        return []
    take(PLATFORM_TEMPLATE, template)

    for manifest in PLUGIN_MANIFESTS:
        take(manifest, lambda manifest=manifest: [(f"{manifest} `version`", read_json(root, manifest)["version"])])

    def marketplace():
        plugins = read_json(root, MARKETPLACE)["plugins"]
        found = []
        for plugin in plugins:
            if "version" not in plugin:
                raise Fault(f"{MARKETPLACE}: the plugin `{plugin.get('name')}` names no version")
            found.append((f"{MARKETPLACE} plugin `{plugin.get('name')}`", plugin["version"]))
        return found
    take(MARKETPLACE, marketplace)

    def server():
        entry = read_json(root, SERVER)
        found = [(f"{SERVER} `version`", entry["version"])]
        found += [(f"{SERVER} package `{package['identifier']}`", package["version"])
                  for package in entry["packages"]]
        return found
    take(SERVER, server)

    agent = root / AGENT
    if not agent.is_dir():
        faults.append(f"{AGENT}/ is missing")
    else:
        for path in sorted(p for p in agent.rglob("*") if p.is_file()):
            try:
                text = path.read_text(encoding="utf-8")
            except UnicodeDecodeError:
                continue
            for m in PIN.finditer(text):
                places.append((f"{path.relative_to(root).as_posix()} pin `{m.group(0)}`", m.group(1)))
    return places, faults


def registry_name(root):
    """Each fault in how the packages name the MCP Registry entry they belong to."""
    try:
        name = read_json(root, SERVER)["name"]
        page = read(root, PIP_PAGE)
        launcher = read_json(root, LAUNCHER)
    except Fault as e:
        return [str(e)]
    except (KeyError, TypeError) as e:
        return [f"{SERVER}: cannot read its `name`: {e!r}"]
    faults = []
    # The registry reads the marker only where a space, a tag, or the end of a line follows it.
    if not re.search(r"mcp-name: " + re.escape(name) + r"(?=\s|<|-->|$)", page, re.MULTILINE):
        faults.append(f"{PIP_PAGE} does not carry `mcp-name: {name}`, the name in {SERVER}")
    if launcher.get("mcpName") != name:
        faults.append(f"{LAUNCHER} `mcpName` is {launcher.get('mcpName')!r}, and {SERVER} names `{name}`")
    return faults


def check(root):
    """Every fault: each place whose version is not the workspace's, and each that could not be read."""
    try:
        version = workspace_version(root)
    except Fault as e:
        return [str(e)]
    places, faults = carried(root)
    faults += registry_name(root)
    for place, found in places:
        if found != version:
            faults.append(f"{place} is {found}, and the workspace is {version}; every package carries the same version")
    return faults


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail when any version differs (the only mode)")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args(argv)
    if not args.check:
        parser.error("pass --check: this tool changes nothing")
    faults = check(args.root)
    for fault in faults:
        print(f"  - {fault}")
    places, _ = carried(args.root)
    print(f"{len(places)} version(s) checked; {len(faults)} problem(s)")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
