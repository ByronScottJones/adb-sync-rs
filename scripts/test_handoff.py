"""Tests for handoff.py. Run: python3 -m unittest discover -s scripts -p 'test_*.py'

Every test works in a temporary project, never in the real one.
"""

import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import handoff  # noqa: E402

HANDOFF = """# HANDOFF

Order of the remaining work: H-2, then H-3.

## 4. Outstanding work

<!-- handoff-items:begin (stale) -->
old table
<!-- handoff-items:end -->

## 5. Decisions

- H-2 waits on a decision.
"""

ITEMS = """[[item]]
id = "H-2"
title = "Second"
reason = "r2"
acceptance = "a2"
blocked_by = ""

[[item]]
id = "H-3"
title = "Third | with a pipe"
reason = "r3"
acceptance = "a3"
blocked_by = "H-2"
"""

TEMPLATE = """# Changelog entry template

```markdown
## <branch-name>: <one-line summary>

- Branch: `<branch-name>`, base `<base>`
- Entry written: <ISO 8601 UTC timestamp>
- Outcome: <abandoned>
- Worked on by: <person>
- What it did:
  - <change>
- Spec and docs: <docs>
- Verification: <checks>
- Not exercised: <gaps>
- Notes: <notes>

---
```
"""

CHANGELOG = """# CHANGELOG

---

## old: an older entry

- Branch: `old`, base `main`
- Notes: H-1 removed.

---
"""


class Project(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)
        (self.root / "docs").mkdir()
        (self.root / "HANDOFF.md").write_text(HANDOFF)
        (self.root / "ENGINEERING.md").write_text("Spec names H-3 here.\n")
        (self.root / "CHANGELOG.md").write_text(CHANGELOG)
        (self.root / "docs/handoff-items.toml").write_text(ITEMS)
        (self.root / "docs/changelog-entry-template.md").write_text(TEMPLATE)
        os.environ["HANDOFF_NOW"] = "2026-01-02T03:04:05Z"
        self.addCleanup(os.environ.pop, "HANDOFF_NOW", None)

    def run_tool(self, *arguments):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                status = handoff.main(["--root", str(self.root), *arguments])
            except SystemExit as exit_:
                status = exit_.code
        return status, out.getvalue(), err.getvalue()

    def read(self, name):
        return (self.root / name).read_text()

    def items_text(self):
        return self.read("docs/handoff-items.toml")


class Table(Project):
    def test_check_fails_until_the_table_is_rendered(self):
        self.assertEqual(self.run_tool("check")[0], 1)
        self.assertEqual(self.run_tool("render")[0], 0)
        self.assertEqual(self.run_tool("check")[0], 0)

    def test_render_writes_rows_escapes_pipes_and_says_none_for_no_blocker(self):
        self.run_tool("render")
        text = self.read("HANDOFF.md")
        self.assertIn("| H-2 | Second | r2 | a2 | none |", text)
        self.assertIn("| H-3 | Third \\| with a pipe | r3 | a3 | H-2 |", text)
        self.assertNotIn("old table", text)
        self.assertIn("Order of the remaining work", text, "prose is untouched")
        self.assertIn("- H-2 waits on a decision.", text)

    def test_render_is_idempotent(self):
        self.run_tool("render")
        once = self.read("HANDOFF.md")
        self.run_tool("render")
        self.assertEqual(self.read("HANDOFF.md"), once)

    def test_missing_markers_are_refused_and_nothing_is_written(self):
        (self.root / "HANDOFF.md").write_text("# no markers\n")
        status, _out, err = self.run_tool("render")
        self.assertEqual(status, 1)
        self.assertIn("markers", err)
        self.assertEqual(self.read("HANDOFF.md"), "# no markers\n")

    def test_a_bad_items_file_is_refused(self):
        (self.root / "docs/handoff-items.toml").write_text(
            '[[item]]\nid = "H-2"\ntitle = "t"\n'
        )
        status, _out, err = self.run_tool("check")
        self.assertEqual(status, 1)
        self.assertIn("lacks", err)

    def test_duplicate_ids_are_refused(self):
        (self.root / "docs/handoff-items.toml").write_text(ITEMS + ITEMS)
        self.assertEqual(self.run_tool("check")[0], 1)

    def test_strings_with_quotes_and_unicode_round_trip(self):
        self.run_tool(
            "add", "--title", 'He said "hi" \\ and é', "--reason", "r", "--acceptance", "a"
        )
        titles = [item["title"] for item in handoff.load_items(self.root / "docs/handoff-items.toml")]
        self.assertIn('He said "hi" \\ and é', titles)


class Items(Project):
    def test_add_takes_the_next_unused_id_even_past_finished_ones(self):
        # H-1 is only in the changelog ("H-1 removed"): it must not be reused,
        # and H-3 is in the spec.
        (self.root / "CHANGELOG.md").write_text(CHANGELOG + "\nH-9 removed.\n")
        status, out, _err = self.run_tool(
            "add", "--title", "New", "--reason", "r", "--acceptance", "a", "--blocked-by", "H-3"
        )
        self.assertEqual((status, out.strip()), (0, "H-10"))
        self.assertIn("| H-10 | New | r | a | H-3 |", self.read("HANDOFF.md"))
        self.assertEqual(self.run_tool("check")[0], 0)

    def test_add_refuses_an_id_that_was_used_before(self):
        status, _out, err = self.run_tool(
            "add", "--id", "H-1", "--title", "t", "--reason", "r", "--acceptance", "a"
        )
        self.assertEqual(status, 1)
        self.assertIn("never reused", err)

    def test_remove_drops_the_item_retargets_and_reports_traces(self):
        status, out, _err = self.run_tool("remove", "H-2")
        self.assertEqual(status, 0)
        self.assertNotIn('id = "H-2"', self.items_text())
        self.assertIn("H-3 no longer says it is blocked by H-2", out)
        self.assertIn('blocked_by = ""', self.items_text())
        self.assertIn("HANDOFF.md:3:", out, "the order line")
        self.assertIn("HANDOFF.md:", out)
        self.assertIn("H-2 removed", out)
        self.assertNotIn("old table", self.read("HANDOFF.md"))
        self.assertEqual(self.run_tool("check")[0], 0)

    def test_remove_of_an_unknown_item_is_refused(self):
        status, _out, err = self.run_tool("remove", "H-99")
        self.assertEqual(status, 1)
        self.assertIn("not an open item", err)
        self.assertIn('id = "H-2"', self.items_text())

    def test_split_makes_new_ids_in_place_and_retargets_blockers(self):
        status, out, _err = self.run_tool("split", "H-2", "--into", "Part A", "--into", "Part B")
        self.assertEqual(status, 0, out)
        items = handoff.load_items(self.root / "docs/handoff-items.toml")
        self.assertEqual([i["id"] for i in items], ["H-4", "H-5", "H-3"])
        self.assertEqual(items[0]["title"], "Part A")
        self.assertEqual(items[0]["reason"], "r2")
        self.assertEqual(items[2]["blocked_by"], "H-4, H-5")
        self.assertIn("H-2 removed; H-4, H-5 added", out)
        self.assertIn("HANDOFF.md:3:", out)
        self.assertEqual(self.run_tool("check")[0], 0)

    def test_split_needs_two_parts(self):
        status, _out, err = self.run_tool("split", "H-2", "--into", "Only")
        self.assertEqual(status, 1)
        self.assertIn("at least twice", err)
        self.assertIn('id = "H-2"', self.items_text())

    def test_traces_skip_the_generated_table(self):
        self.run_tool("render")
        _status, out, _err = self.run_tool("traces", "H-3")
        self.assertIn("HANDOFF.md:3:", out)
        self.assertIn("ENGINEERING.md:1:", out)
        self.assertNotIn("Third", out, "the table row is not a trace")

    def test_traces_of_an_unused_id(self):
        _status, out, _err = self.run_tool("traces", "H-77")
        self.assertIn("not named anywhere else", out)

    def test_word_boundaries(self):
        (self.root / "ENGINEERING.md").write_text("see H-20 and H-2x\n")
        _status, out, _err = self.run_tool("traces", "H-2")
        self.assertNotIn("ENGINEERING.md", out)


class ChangelogEntry(Project):
    ARGS = (
        "changelog-entry", "--branch", "feat/x", "--summary", "does x",
        "--worked-by", "Someone (owner); An agent (author)",
        "--did", "Added x", "--did", "Fixed y",
        "--spec-docs", "section 3", "--verification", "all pass",
        "--not-exercised", "windows",
    )

    def test_writes_the_entry_under_the_first_rule_in_template_order(self):
        status, _out, err = self.run_tool(*self.ARGS)
        self.assertEqual(status, 0, err)
        text = self.read("CHANGELOG.md")
        self.assertLess(text.index("## feat/x: does x"), text.index("## old:"))
        entry = text[text.index("## feat/x"):text.index("## old:")]
        self.assertIn("- Branch: `feat/x`, base `main`", entry)
        self.assertIn("- Entry written: 2026-01-02T03:04:05Z", entry)
        self.assertIn("- What it did:\n  - Added x\n  - Fixed y\n", entry)
        positions = [entry.index(f) for f in handoff.ENTRY_FIELDS if f not in ("- Outcome:", "- Notes:")]
        self.assertEqual(positions, sorted(positions))
        self.assertNotIn("- Outcome:", entry, "optional fields are left out")
        self.assertNotIn("<", entry, "no placeholder is left")
        self.assertTrue(text.startswith("# CHANGELOG\n\n---\n\n## feat/x"))

    def test_a_value_with_several_bullets_is_several_bullets(self):
        arguments = [a for a in self.ARGS if a not in ("Added x", "Fixed y", "--did")]
        self.run_tool(*arguments, "--did", "- First thing\n- Second thing")
        entry = self.read("CHANGELOG.md")
        self.assertIn("- What it did:\n  - First thing\n  - Second thing\n", entry)

    def test_long_lines_wrap_at_80(self):
        self.run_tool(*self.ARGS[:-2], "--not-exercised", "word " * 60)
        entry = self.read("CHANGELOG.md")
        self.assertLessEqual(max(len(line) for line in entry.splitlines()), 80)

    def test_a_second_entry_for_the_branch_is_refused(self):
        self.run_tool(*self.ARGS)
        before = self.read("CHANGELOG.md")
        status, _out, err = self.run_tool(*self.ARGS)
        self.assertEqual(status, 1)
        self.assertIn("already has an entry", err)
        self.assertEqual(self.read("CHANGELOG.md"), before)

    def test_a_template_with_other_fields_is_refused(self):
        (self.root / "docs/changelog-entry-template.md").write_text(
            TEMPLATE.replace("- Notes:", "- Remarks:")
        )
        before = self.read("CHANGELOG.md")
        status, _out, err = self.run_tool(*self.ARGS)
        self.assertEqual(status, 1)
        self.assertIn("different fields", err)
        self.assertEqual(self.read("CHANGELOG.md"), before)

    def test_missing_required_options_are_a_usage_error(self):
        status, _out, _err = self.run_tool("changelog-entry", "--branch", "b")
        self.assertEqual(status, 2)


if __name__ == "__main__":
    unittest.main()
