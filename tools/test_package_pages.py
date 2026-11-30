#!/usr/bin/env python3
"""Proves tools/package_pages.py writes the package pages' opening from the README, and fails when it differs."""
import contextlib
import io
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import package_pages as pp  # noqa: E402

REPO = Path(__file__).resolve().parent.parent


class Pages(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="package-pages-"))
        self.addCleanup(shutil.rmtree, self.root, True)
        for relative in (pp.README, pp.CARGO, *pp.PAGES):
            (self.root / relative).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / relative, self.root / relative)

    def run_tool(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = pp.main([*args, "--root", str(self.root)])
        return code, out.getvalue()

    def text(self, relative):
        return (self.root / relative).read_text(encoding="utf-8")

    def write(self, relative, text):
        (self.root / relative).write_text(text, encoding="utf-8")

    def test_the_repository_pages_are_current(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pp.main(["--check"]), 0)
        self.assertEqual(self.run_tool("--check")[0], 0)

    def test_the_part_is_the_description_and_the_quickstart_with_full_links(self):
        part = pp.generated(self.root)
        readme = self.text(pp.README)
        description = next(p for p in readme.split("\n\n") if p.startswith(pp.DESCRIPTION_START))
        self.assertIn(description.strip(), part)
        self.assertIn(pp.SECTION, part)
        self.assertIn("/plugin install anything2mcp@anything2mcp", part)
        # The quickstart ends where the next section begins.
        self.assertNotIn("## Status", part)
        # No link is left relative to the repository.
        for target in pp.LINK.findall(part):
            self.assertRegex(target, r"^https?://", target)
        self.assertIn("https://github.com/MHughesDev/anything2mcp/blob/main/agent/README.md", part)
        self.assertIn("https://github.com/MHughesDev/anything2mcp#try-it-from-source", part)

    def test_a_changed_readme_leaves_both_pages_stale_until_written(self):
        readme = self.text(pp.README)
        self.write(pp.README, readme.replace("**The agent calls the new tool.**", "**The agent calls its new tool.**", 1))
        code, said = self.run_tool("--check")
        self.assertEqual(code, 1, said)
        for page in pp.PAGES:
            self.assertIn(f"{page}: its generated part is not what README.md gives", said)
        self.assertEqual(self.run_tool()[0], 0)
        self.assertEqual(self.run_tool("--check")[0], 0)
        for page in pp.PAGES:
            self.assertIn("**The agent calls its new tool.**", self.text(page))

    def test_an_edit_inside_the_part_fails_and_an_edit_outside_it_is_kept(self):
        page = pp.PAGES[0]
        text = self.text(page)
        self.write(page, text.replace("**You open the link and approve,**", "**You approve,**", 1))
        code, said = self.run_tool("--check")
        self.assertEqual(code, 1, said)
        self.assertIn(page, said)
        self.assertEqual(self.run_tool()[0], 0)
        kept = self.text(page) + "\nA line of the package's own.\n"
        self.write(page, kept)
        self.assertEqual(self.run_tool("--check")[0], 0)
        self.assertEqual(self.run_tool()[0], 0)
        self.assertEqual(self.text(page), kept)

    def test_a_page_without_its_markers_or_a_readme_without_its_section_stops(self):
        page = pp.PAGES[1]
        self.write(page, self.text(page).replace(pp.END, "", 1))
        code, said = self.run_tool("--check")
        self.assertEqual(code, 1)
        self.assertIn("needs the two markers", said)
        shutil.copy(REPO / page, self.root / page)
        self.write(pp.README, self.text(pp.README).replace(pp.SECTION, "## Use it", 1))
        code, said = self.run_tool("--check")
        self.assertEqual(code, 1)
        self.assertIn(f"the heading `{pp.SECTION}` is not there once", said)


if __name__ == "__main__":
    unittest.main()
