#!/usr/bin/env python3
"""Write, or check, the agent packages: the Claude Code plugin and its marketplace, and the Agent Plugins 1.0 package.

Usage, from the repository root:

    python3 tools/agent_packages.py              # write every generated file
    python3 tools/agent_packages.py --check      # exit 1 and name each file that is stale, missing, or not valid
    ... --root DIR                               # work on another copy of the repository

Decision 0496 packages Anything2MCP for agents from one source. The sources are:

- `agent/skills/<name>/`: the portable skills, each a folder with `SKILL.md` (the open Agent Skills form);
- `agent/mcp-entry.json`: the one MCP server entry, its `name`, `command`, and `args`;
- `agent/plugin-source.json`: the packages' description, keywords, author, homepage, and marketplace;
- the workspace's `version`, `license`, and `repository` in `Cargo.toml`.

From them it writes:

- `.claude-plugin/marketplace.json`, so that the repository is a Claude Code plugin marketplace;
- `agent/claude-code/`: `.claude-plugin/plugin.json`, `.mcp.json`, and a copy of every skill under `skills/`;
- `agent/agent-plugin/`: `plugin.json` naming the Agent Plugins 1.0 schema, `mcp.json`, and the same skills.

Every generated manifest is held to its schema in `agent/schemas/` by a small checker of the part of JSON
Schema those files use, the Agent Plugins schemas being the canonical files; a schema with any other keyword
is refused by name. Each skill's front matter is
held to the Agent Skills rules: a `name` of at most 64 lowercase letters, digits, and single hyphens that
matches its folder, and a `description` of 1 to 1024 characters. The handoff called this "an xtask"; it is
a Python tool like the repository's other generators, standard library only (decision 0502).
"""
import json
import re
import sys
import tomllib
from pathlib import Path

SKILLS = "agent/skills"
ENTRY = "agent/mcp-entry.json"
SOURCE = "agent/plugin-source.json"
SCHEMAS = "agent/schemas"
MARKETPLACE = ".claude-plugin/marketplace.json"
CLAUDE_CODE = "agent/claude-code"
AGENT_PLUGIN = "agent/agent-plugin"
AGENT_PLUGINS_SCHEMA = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"
AGENT_PLUGINS_MCP_SCHEMA = "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json"

# The schema each generated file is held to.
HELD_TO = {
    MARKETPLACE: "claude-code-marketplace.schema.json",
    f"{CLAUDE_CODE}/.claude-plugin/plugin.json": "claude-code-plugin.schema.json",
    f"{CLAUDE_CODE}/.mcp.json": "claude-code-mcp.schema.json",
    f"{AGENT_PLUGIN}/plugin.json": "agent-plugins-1.0.0-plugin.schema.json",
    f"{AGENT_PLUGIN}/mcp.json": "agent-plugins-1.0.0-mcp.schema.json",
}

SKILL_NAME = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")

# The part of JSON Schema the checker reads, and the words it passes over.
CHECKED = {"type", "required", "properties", "additionalProperties", "items", "const", "enum", "pattern",
           "minLength", "maxLength", "minItems", "minProperties", "$ref", "oneOf", "not", "propertyNames"}
IGNORED = {"$comment", "$schema", "$id", "title", "description", "$defs"}
TYPES = {
    "object": lambda v: isinstance(v, dict),
    "array": lambda v: isinstance(v, list),
    "string": lambda v: isinstance(v, str),
    "boolean": lambda v: isinstance(v, bool),
    "integer": lambda v: isinstance(v, int) and not isinstance(v, bool),
    "number": lambda v: isinstance(v, (int, float)) and not isinstance(v, bool),
    "null": lambda v: v is None,
}


class Fault(Exception):
    pass


def schema_faults(schema, value, at="$", root=None):
    """Every way `value` breaks `schema`, each naming where; a keyword outside the subset raises Fault.
    `$ref` is read only as a pointer into the same file's `$defs`, `#/$defs/<name>`."""
    if not isinstance(schema, dict):
        raise Fault(f"{at}: a schema is an object")
    root = schema if root is None else root
    unknown = set(schema) - CHECKED - IGNORED
    if unknown:
        raise Fault(f"{at}: the schema uses {', '.join(sorted(unknown))}, which this checker does not read")
    faults = []
    if "$ref" in schema:
        ref = schema["$ref"]
        name = ref[len("#/$defs/"):] if isinstance(ref, str) and ref.startswith("#/$defs/") else None
        if name is None or name not in root.get("$defs", {}):
            raise Fault(f"{at}: the schema's $ref {json.dumps(ref)} is not one of this file's $defs")
        faults += schema_faults(root["$defs"][name], value, at, root)
    if "oneOf" in schema:
        passed = sum(1 for option in schema["oneOf"] if not schema_faults(option, value, at, root))
        if passed != 1:
            faults.append(f"{at}: matches {passed} of the {len(schema['oneOf'])} shapes it may take, not one")
    if "not" in schema and not schema_faults(schema["not"], value, at, root):
        faults.append(f"{at}: matches a shape the schema forbids")
    if "type" in schema:
        kinds = schema["type"] if isinstance(schema["type"], list) else [schema["type"]]
        if not any(TYPES[kind](value) for kind in kinds):
            return [f"{at}: is not of type {' or '.join(kinds)}"]
    if "const" in schema and value != schema["const"]:
        faults.append(f"{at}: is not {json.dumps(schema['const'])}")
    if "enum" in schema and value not in schema["enum"]:
        faults.append(f"{at}: is not one of {json.dumps(schema['enum'])}")
    if isinstance(value, str):
        if "minLength" in schema and len(value) < schema["minLength"]:
            faults.append(f"{at}: is shorter than {schema['minLength']}")
        if "maxLength" in schema and len(value) > schema["maxLength"]:
            faults.append(f"{at}: is longer than {schema['maxLength']}")
        if "pattern" in schema and not re.search(schema["pattern"], value):
            faults.append(f"{at}: {json.dumps(value)} does not match {schema['pattern']}")
    if isinstance(value, list):
        if "minItems" in schema and len(value) < schema["minItems"]:
            faults.append(f"{at}: has fewer than {schema['minItems']} items")
        if "items" in schema:
            for i, item in enumerate(value):
                faults += schema_faults(schema["items"], item, f"{at}[{i}]", root)
    if isinstance(value, dict):
        for name in schema.get("required", []):
            if name not in value:
                faults.append(f"{at}: lacks `{name}`")
        if "minProperties" in schema and len(value) < schema["minProperties"]:
            faults.append(f"{at}: has fewer than {schema['minProperties']} members")
        if "propertyNames" in schema:
            for name in value:
                faults += [f"{at}: the member name {json.dumps(name)} is not allowed"
                           for _ in schema_faults(schema["propertyNames"], name, at, root)[:1]]
        properties = schema.get("properties", {})
        extra = schema.get("additionalProperties", True)
        for name, member in value.items():
            if name in properties:
                faults += schema_faults(properties[name], member, f"{at}.{name}", root)
            elif extra is False:
                faults.append(f"{at}: `{name}` is not a member the schema allows")
            elif isinstance(extra, dict):
                faults += schema_faults(extra, member, f"{at}.{name}", root)
    return faults


def front_matter(text, shown):
    """The `key: value` lines between the opening `---` lines of a SKILL.md, each value one line of text."""
    lines = text.split("\n")
    if not lines or lines[0] != "---":
        raise Fault(f"{shown}: does not begin with a `---` line of front matter")
    fields = {}
    for number, line in enumerate(lines[1:], start=2):
        if line == "---":
            return fields
        match = re.fullmatch(r"([a-z][a-z-]*): (\S.*)", line)
        if not match:
            raise Fault(f"{shown}: line {number} is not a `key: value` line; write each field on one line")
        key, value = match.groups()
        if key in fields:
            raise Fault(f"{shown}: `{key}` is given twice")
        fields[key] = value
    raise Fault(f"{shown}: its front matter has no closing `---` line")


def skill_faults(folder, text, shown):
    fields = front_matter(text, shown)
    faults = []
    name = fields.get("name", "")
    if not (SKILL_NAME.fullmatch(name) and len(name) <= 64):
        faults.append(f"{shown}: `name` is not 1 to 64 lowercase letters, digits, and single hyphens")
    if name != folder:
        faults.append(f"{shown}: `name` is `{name}`, and its folder is `{folder}`")
    description = fields.get("description", "")
    if not 1 <= len(description) <= 1024:
        faults.append(f"{shown}: `description` is not 1 to 1024 characters")
    return faults


def read_json(root, path):
    try:
        return json.loads((root / path).read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise Fault(f"{path}: does not read as JSON ({error})") from None


def skill_files(root):
    """Each file of each skill, by its path under the skills folder, with its bytes."""
    base = root / SKILLS
    if not base.is_dir():
        raise Fault(f"{SKILLS}: there is no skills folder")
    files = {}
    for path in sorted(base.rglob("*")):
        if path.is_symlink():
            raise Fault(f"{path.relative_to(root).as_posix()}: a link; a skill holds plain files")
        if path.is_file():
            files[path.relative_to(base).as_posix()] = path.read_bytes()
    if not files:
        raise Fault(f"{SKILLS}: holds no skill")
    return files


def as_json(value):
    return (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


def generated(root):
    """Every generated file, by its path from the root, with its bytes."""
    with open(root / "Cargo.toml", "rb") as handle:
        workspace = tomllib.load(handle)["workspace"]["package"]
    entry = read_json(root, ENTRY)
    source = read_json(root, SOURCE)
    for key in ("name", "command", "args"):
        if key not in entry:
            raise Fault(f"{ENTRY}: lacks `{key}`")
    for key in ("name", "description", "keywords", "author", "homepage", "marketplace"):
        if key not in source:
            raise Fault(f"{SOURCE}: lacks `{key}`")
    server = {"command": entry["command"], "args": entry["args"]}
    common = {
        "name": source["name"],
        "version": workspace["version"],
        "description": source["description"],
        "author": source["author"],
        "homepage": source["homepage"],
        "repository": workspace["repository"],
        "license": workspace["license"],
        "keywords": source["keywords"],
    }
    market = source["marketplace"]
    files = {
        MARKETPLACE: as_json({
            "name": market["name"],
            "description": market["description"],
            "owner": market["owner"],
            "plugins": [{
                "name": source["name"],
                "source": f"./{CLAUDE_CODE}",
                "description": source["description"],
                "version": workspace["version"],
            }],
        }),
        f"{CLAUDE_CODE}/.claude-plugin/plugin.json": as_json(common),
        f"{CLAUDE_CODE}/.mcp.json": as_json({"mcpServers": {entry["name"]: server}}),
        f"{AGENT_PLUGIN}/plugin.json": as_json({"$schema": AGENT_PLUGINS_SCHEMA, **common}),
        f"{AGENT_PLUGIN}/mcp.json": as_json({
            "$schema": AGENT_PLUGINS_MCP_SCHEMA,
            "mcpServers": {entry["name"]: {"type": "stdio", **server}},
        }),
    }
    for path, data in skill_files(root).items():
        files[f"{CLAUDE_CODE}/skills/{path}"] = data
        files[f"{AGENT_PLUGIN}/skills/{path}"] = data
    return files


def faults_of(root, files):
    """What is wrong with the generated files themselves: each manifest against its schema, each skill."""
    faults = []
    for path, schema_file in HELD_TO.items():
        schema = read_json(root, f"{SCHEMAS}/{schema_file}")
        faults += [f"{path}: {fault}" for fault in schema_faults(schema, json.loads(files[path]))]
    for path, data in sorted(files.items()):
        if path.startswith(f"{CLAUDE_CODE}/skills/") and path.endswith("/SKILL.md"):
            folder = path.split("/")[-2]
            faults += skill_faults(folder, data.decode("utf-8"), f"{SKILLS}/{folder}/SKILL.md")
    for path in (f"{CLAUDE_CODE}/skills", f"{AGENT_PLUGIN}/skills"):
        if not any(p.startswith(path + "/") for p in files):
            faults.append(f"{path}: would hold no skill")
    return faults


def stale(root, files):
    """Each generated file that differs from what is written, and each file under a generated skills folder
    that nothing generates."""
    found = []
    for path, data in sorted(files.items()):
        target = root / path
        if not target.is_file():
            found.append(f"{path}: missing")
        elif target.read_bytes() != data:
            found.append(f"{path}: not what the sources generate")
    for folder in (f"{CLAUDE_CODE}/skills", f"{AGENT_PLUGIN}/skills"):
        base = root / folder
        if base.is_dir():
            for path in sorted(base.rglob("*")):
                shown = path.relative_to(root).as_posix()
                if (path.is_file() or path.is_symlink()) and shown not in files:
                    found.append(f"{shown}: generated by nothing; remove it")
    return found


def write(root, files):
    for folder in (f"{CLAUDE_CODE}/skills", f"{AGENT_PLUGIN}/skills"):
        base = root / folder
        if base.is_dir():
            for path in sorted(base.rglob("*"), reverse=True):
                if path.relative_to(root).as_posix() not in files:
                    if path.is_dir() and not path.is_symlink():
                        if not any(path.iterdir()):
                            path.rmdir()
                    else:
                        path.unlink()
    for path, data in files.items():
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        if not target.is_file() or target.read_bytes() != data:
            target.write_bytes(data)


def main(argv):
    args = list(argv)
    check = "--check" in args
    root = Path(__file__).resolve().parent.parent
    if "--root" in args:
        at = args.index("--root")
        if at + 1 >= len(args):
            print("--root needs a folder", file=sys.stderr)
            return 2
        root = Path(args[at + 1]).resolve()
    unknown = [a for i, a in enumerate(args) if a not in ("--check", "--root") and (i == 0 or args[i - 1] != "--root")]
    if unknown:
        print(f"unknown argument: {unknown[0]}", file=sys.stderr)
        return 2
    try:
        files = generated(root)
        faults = faults_of(root, files)
    except Fault as fault:
        print(f"agent packages: {fault}", file=sys.stderr)
        return 1
    if faults:
        for fault in faults:
            print(f"agent packages: {fault}", file=sys.stderr)
        print(f"{len(faults)} fault(s) in the generated packages; nothing written", file=sys.stderr)
        return 1
    if check:
        found = stale(root, files)
        for line in found:
            print(f"agent packages: {line}", file=sys.stderr)
        if found:
            print("run `python3 tools/agent_packages.py` to write them", file=sys.stderr)
            return 1
        print(f"{len(files)} generated file(s) current; 0 problem(s)")
        return 0
    write(root, files)
    print(f"{len(files)} generated file(s) written")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
