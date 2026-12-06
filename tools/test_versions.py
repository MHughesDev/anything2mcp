#!/usr/bin/env python3
"""Proves tools/versions.py fails on each kind of version that differs from the workspace's."""
import contextlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import versions as v  # noqa: E402

REPO = Path(__file__).resolve().parent.parent


class Versions(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="versions-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        for relative in (v.CARGO, v.PYPROJECT, v.LAUNCHER, v.PLATFORM_TEMPLATE, v.MARKETPLACE, v.SERVER, v.PIP_PAGE,
                         *v.PLUGIN_MANIFESTS):
            (self.root / relative).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / relative, self.root / relative)
        (self.root / v.AGENT / "README.md").write_text("No pin here: anything2mcp@anything2mcp.\n", encoding="utf-8")
        self.version = v.workspace_version(self.root)

    def run_tool(self):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = v.main(["--check", "--root", str(self.root)])
        return code, out.getvalue()

    def edit_json(self, relative, change):
        file = self.root / relative
        value = json.loads(file.read_text(encoding="utf-8"))
        change(value)
        file.write_text(json.dumps(value), encoding="utf-8")

    def assert_fails(self, *said):
        code, out = self.run_tool()
        self.assertEqual(code, 1, out)
        for words in said:
            self.assertIn(words, out)

    def test_the_repository_carries_one_version(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(v.main(["--check"]), 0)
        self.assertEqual(self.run_tool()[0], 0)

    def test_a_pip_package_on_another_version_fails(self):
        file = self.root / v.PYPROJECT
        file.write_text(file.read_text(encoding="utf-8").replace('version = "', 'version = "9.', 1), encoding="utf-8")
        self.assert_fails(v.PYPROJECT, "every package carries the same version")

    def test_a_workspace_crate_named_by_another_version_fails(self):
        file = self.root / v.CARGO
        text = file.read_text(encoding="utf-8")
        held = 'a2m-core = { path = "crates/a2m-core", version = "'
        self.assertIn(held, text)
        file.write_text(text.replace(held, held + "9.", 1), encoding="utf-8")
        self.assert_fails("`[workspace.dependencies]` `a2m-core` is 9.")

    def test_the_npm_launcher_or_a_platform_dependency_on_another_version_fails(self):
        self.edit_json(v.LAUNCHER, lambda p: p.update(version="9.9.9"))
        self.assert_fails(f"{v.LAUNCHER} `version` is 9.9.9")
        shutil.copy(REPO / v.LAUNCHER, self.root / v.LAUNCHER)
        def one(p):
            name = sorted(p["optionalDependencies"])[0]
            p["optionalDependencies"][name] = "9.9.9"
        self.edit_json(v.LAUNCHER, one)
        self.assert_fails("optional dependency", "is 9.9.9")

    def test_a_platform_template_that_names_a_version_fails(self):
        file = self.root / v.PLATFORM_TEMPLATE
        file.write_text(file.read_text(encoding="utf-8").replace("{{version}}", self.version), encoding="utf-8")
        self.assert_fails(f"{v.PLATFORM_TEMPLATE} does not take its version from `{{{{version}}}}`")

    def test_each_plugin_manifest_on_another_version_fails(self):
        for manifest in v.PLUGIN_MANIFESTS:
            shutil.copy(REPO / manifest, self.root / manifest)
            self.edit_json(manifest, lambda m: m.update(version="9.9.9"))
            self.assert_fails(f"{manifest} `version` is 9.9.9")
            shutil.copy(REPO / manifest, self.root / manifest)

    def test_a_marketplace_plugin_on_another_version_or_on_none_fails(self):
        self.edit_json(v.MARKETPLACE, lambda m: m["plugins"][0].update(version="9.9.9"))
        self.assert_fails(f"{v.MARKETPLACE} plugin `anything2mcp` is 9.9.9")
        self.edit_json(v.MARKETPLACE, lambda m: m["plugins"][0].pop("version"))
        self.assert_fails("names no version")

    def test_a_pinned_entry_under_agent_on_another_version_fails_and_the_same_one_passes(self):
        entry = self.root / v.AGENT / "mcp-entry.json"
        entry.write_text(json.dumps({"args": ["-y", f"anything2mcp@{self.version}", "stdio"]}), encoding="utf-8")
        self.assertEqual(self.run_tool()[0], 0)
        entry.write_text(json.dumps({"args": ["-y", "anything2mcp@9.9.9", "stdio"]}), encoding="utf-8")
        self.assert_fails("agent/mcp-entry.json pin `anything2mcp@9.9.9` is 9.9.9")
        entry.write_text(json.dumps({"command": "uvx", "args": ["anything2mcp==9.9.9", "stdio"]}), encoding="utf-8")
        self.assert_fails("pin `anything2mcp==9.9.9`")

    def test_the_registry_entry_or_its_package_on_another_version_fails(self):
        self.edit_json(v.SERVER, lambda e: e.update(version="9.9.9"))
        self.assert_fails(f"{v.SERVER} `version` is 9.9.9")
        shutil.copy(REPO / v.SERVER, self.root / v.SERVER)
        self.edit_json(v.SERVER, lambda e: e["packages"][0].update(version="9.9.9"))
        self.assert_fails(f"{v.SERVER} package `anything2mcp` is 9.9.9")

    def test_a_package_that_does_not_name_the_registry_entry_fails(self):
        page = self.root / v.PIP_PAGE
        text = page.read_text(encoding="utf-8")
        name = json.loads((REPO / v.SERVER).read_text(encoding="utf-8"))["name"]
        self.assertIn(f"mcp-name: {name}", text)
        page.write_text(text.replace(f"mcp-name: {name}", f"mcp-name: {name}."), encoding="utf-8")
        self.assert_fails(f"does not carry `mcp-name: {name}`")
        page.write_text(text, encoding="utf-8")
        self.edit_json(v.LAUNCHER, lambda p: p.update(mcpName="io.github.someone/else"))
        self.assert_fails("`mcpName` is 'io.github.someone/else'")

    def test_a_missing_file_fails(self):
        (self.root / v.PLUGIN_MANIFESTS[1]).unlink()
        self.assert_fails(f"{v.PLUGIN_MANIFESTS[1]} is missing")


if __name__ == "__main__":
    unittest.main()
