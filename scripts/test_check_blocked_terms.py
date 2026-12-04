"""Proves the blocked-terms check (#133) goes red on each place and never prints a term.

Run: python -m unittest discover -s scripts -p "test_check_blocked_terms.py"
"""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_blocked_terms as check

TERMS = ["Zorblax", "Quux Corp"]
ENV_KEYS = ("BLOCKED_TERMS", "PR_TITLE", "PR_BODY", "BASE_SHA", "HEAD_SHA")


def run(cwd, *args):
    subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)


def repo(files, message="add files"):
    """A repo with one base commit and one commit on top; returns (path, base, head)."""
    root = tempfile.mkdtemp()
    run(root, "init", "-q")
    run(root, "config", "user.email", "t@example.com")
    run(root, "config", "user.name", "t")
    Path(root, "README.md").write_text("base\n", encoding="utf-8")
    run(root, "add", ".")
    run(root, "commit", "-q", "-m", "base")
    for name, text in files.items():
        path = Path(root, name)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    run(root, "add", ".")
    run(root, "commit", "-q", "-m", message)
    return root, "HEAD~1", "HEAD"


class BlockedTermsTest(unittest.TestCase):
    def test_a_clean_change_passes(self):
        root, base, head = repo({"src/a.ts": "const zorblaxed = 1;\n"})
        self.assertEqual(check.hits(TERMS, "Fix tray", "Body", base, head, root), ([], 5))

    def test_reports_an_added_line_with_its_number(self):
        root, base, head = repo({"src/a.ts": "one\ntwo\nsee zorblax here\n"})
        self.assertEqual(check.hits(TERMS, base=base, head=head, cwd=root)[0], ["src/a.ts:3"])

    def test_reports_title_body_commit_and_path(self):
        root, base, head = repo({"docs/zorblax.md": "x\n"}, message="like QUUX corp")
        found, _ = check.hits(TERMS, "Zorblax parity", "vs. Quux Corp", base, head, root)
        self.assertEqual(found[:2], ["PR title", "PR body"])
        self.assertRegex(found[2], r"^commit [0-9a-f]{7,}$")
        self.assertEqual(found[3:], ["docs/zorblax.md"])

    def test_whole_words_only(self):
        pattern = check.matcher(TERMS)
        self.assertIsNone(pattern.search("Zorblaxes and quux corporate"))
        self.assertIsNotNone(pattern.search("(zorblax)"))

    def test_terms_skip_blank_and_comment_lines(self):
        self.assertEqual(check.load_terms("# list\n\n Zorblax \n"), ["Zorblax"])

    def test_main_fails_without_terms_and_never_prints_a_term(self):
        root, base, head = repo({"a.txt": "Zorblax\n"})
        cwd = os.getcwd()
        os.chdir(root)
        try:
            for env, code in (
                ({"BLOCKED_TERMS": ""}, 1),
                ({"BLOCKED_TERMS": "\n".join(TERMS), "BASE_SHA": base, "HEAD_SHA": head}, 1),
                ({"BLOCKED_TERMS": "Other"}, 1),
            ):
                out = io.StringIO()
                keep = {k: v for k, v in os.environ.items() if k not in ENV_KEYS}
                with mock.patch.dict(os.environ, {**keep, **env}, clear=True), contextlib.redirect_stdout(out):
                    self.assertEqual(check.main(), code)
                self.assertNotIn("zorblax", out.getvalue().lower())
        finally:
            os.chdir(cwd)


if __name__ == "__main__":
    unittest.main()
