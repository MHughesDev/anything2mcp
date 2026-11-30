#!/usr/bin/env python3
"""Write, or check, the opening of the PyPI and npm package pages from the repository's README.

Usage, from the repository root:

    python3 tools/package_pages.py               # write the generated part of each package page
    python3 tools/package_pages.py --check       # exit 1 and name each page whose generated part differs
    ... --root DIR                               # work on another copy of the repository

Decision 0508, point 8: the PyPI and npm descriptions are generated from the README's plugin-first
quickstart. Each package page, `bindings/python/README.md` and `bindings/npm/anything2mcp/README.md`,
holds one generated part between the markers below, and its own words by hand around it: the title above,
and below, what the package installs and its client's five calls. The generated part is:

- the product's one-paragraph description: the README's first paragraph that begins `Anything2MCP is`;
- the README's section `## Use it from your agent`, whole, to the next heading of its level.

A link the README gives relative to the repository is written as a full link to the repository on GitHub
(its `repository` in `Cargo.toml`, at `blob/main/`), and a link to a heading of the README as a link to
that heading there, because a package page is read away from the repository. A README without the
paragraph or the section, or a page without both markers once each, in order, stops the tool: unknown
means stop. Standard library only.
"""
import argparse
import re
import sys
import tomllib
from pathlib import Path

README = "README.md"
CARGO = "Cargo.toml"
PAGES = ("bindings/python/README.md", "bindings/npm/anything2mcp/README.md")
SECTION = "## Use it from your agent"
DESCRIPTION_START = "Anything2MCP is"
BEGIN = "<!-- Generated from the repository's README.md by tools/package_pages.py: do not edit between these markers. -->"
END = "<!-- End of the part generated from README.md. -->"

LINK = re.compile(r"\]\(([^)\s]+)\)")


class Fault(Exception):
    pass


def read(root, relative):
    path = root / relative
    if not path.is_file():
        raise Fault(f"{relative} is missing")
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def repository(root):
    try:
        url = tomllib.loads(read(root, CARGO))["workspace"]["package"]["repository"]
    except (tomllib.TOMLDecodeError, KeyError, TypeError) as e:
        raise Fault(f"{CARGO}: cannot read `workspace.package.repository`: {e!r}") from None
    return url.rstrip("/")


def absolute(text, repo):
    """Every link relative to the repository made a full link to it on GitHub."""
    def one(m):
        target = m.group(1)
        if re.match(r"^[a-z][a-z0-9+.-]*:", target):
            return m.group(0)
        if target.startswith("#"):
            return f"]({repo}{target})"
        if target.startswith("../"):
            raise Fault(f"{README}: the link `{target}` leaves the repository")
        return f"]({repo}/blob/main/{target.removeprefix('./')})"
    return LINK.sub(one, text)


def generated(root):
    """The generated part, between and with its markers."""
    text = read(root, README)
    paragraphs = text.split("\n\n")
    description = next((p.strip() for p in paragraphs if p.startswith(DESCRIPTION_START)), None)
    if description is None:
        raise Fault(f"{README}: no paragraph begins `{DESCRIPTION_START}`")
    lines = text.split("\n")
    if lines.count(SECTION) != 1:
        raise Fault(f"{README}: the heading `{SECTION}` is not there once")
    start = lines.index(SECTION)
    # The section ends at the next heading of its level or above, outside a fenced block.
    end, fenced = len(lines), False
    for i in range(start + 1, len(lines)):
        if lines[i].startswith("```"):
            fenced = not fenced
        elif not fenced and re.match(r"^#{1,2} ", lines[i]):
            end = i
            break
    section = "\n".join(lines[start:end]).strip()
    repo = repository(root)
    body = absolute(description, repo) + "\n\n" + absolute(section, repo)
    return f"{BEGIN}\n\n{body}\n\n{END}"


def page_with(root, relative, part):
    text = read(root, relative)
    if text.count(BEGIN) != 1 or text.count(END) != 1 or text.index(BEGIN) > text.index(END):
        raise Fault(f"{relative}: needs the two markers of the generated part, once each and in order")
    before, rest = text.split(BEGIN, 1)
    _, after = rest.split(END, 1)
    return before + part + after


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail when a page differs; write nothing")
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args(argv)
    try:
        part = generated(args.root)
        pages = {relative: page_with(args.root, relative, part) for relative in PAGES}
    except Fault as e:
        print(f"  - {e}")
        print("0 page(s) written; 1 problem(s)")
        return 1
    stale = [relative for relative, text in pages.items() if read(args.root, relative) != text]
    if args.check:
        for relative in stale:
            print(f"  - {relative}: its generated part is not what README.md gives; run python3 tools/package_pages.py")
        print(f"{len(pages)} page(s) checked; {len(stale)} problem(s)")
        return 1 if stale else 0
    for relative in stale:
        (args.root / relative).write_text(pages[relative], encoding="utf-8", newline="\n")
    print(f"{len(stale)} page(s) written")
    return 0


if __name__ == "__main__":
    sys.exit(main())
