"""Fails when a blocked term appears in a PR or a push to main (issue #133).

The terms come from the environment variable BLOCKED_TERMS (the Actions
secret of the same name), one per line; blank lines and lines starting with
`#` are ignored. A term matches as a whole word, case-insensitively, like
`grep -i -w`.

Checked: the PR title and body (PR_TITLE, PR_BODY), the message of every
commit in BASE_SHA..HEAD_SHA, and the path and added lines of every file in
the diff BASE_SHA...HEAD_SHA.

This repo and its CI logs are public, so a hit prints only its place (`PR
title`, `PR body`, `commit <sha>`, `<file>` or `<file>:<line>`), never the
term or the line. With no terms the check fails: a check that cannot check
must not pass.

Run: BLOCKED_TERMS=... BASE_SHA=... HEAD_SHA=... python3 scripts/check_blocked_terms.py
Standard library only.
"""

import os
import re
import subprocess
import sys

HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@")


def load_terms(raw):
    terms = [t.strip() for t in (raw or "").splitlines()]
    return [t for t in terms if t and not t.startswith("#")]


def matcher(terms):
    words = "|".join(re.escape(t) for t in sorted(terms, key=len, reverse=True))
    return re.compile(rf"(?<!\w)(?:{words})(?!\w)", re.IGNORECASE)


def git(*args, cwd=None):
    return subprocess.run(
        ["git", "-c", "core.quotePath=false", *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=True,
    ).stdout


def commit_messages(base, head, cwd=None):
    """Yields (short sha, message) for each commit in base..head."""
    out = git("log", "--format=%h%x00%B%x01", f"{base}..{head}", cwd=cwd)
    for record in out.split("\x01"):
        record = record.strip("\n")
        if record:
            sha, _, message = record.partition("\x00")
            yield sha, message


def added_lines(base, head, cwd=None):
    """Yields (path, line number or None for the path itself, text)."""
    out = git("diff", "--no-color", "--no-ext-diff", "--unified=0", f"{base}...{head}", cwd=cwd)
    path, number = None, 0
    for line in out.splitlines():
        if line.startswith("+++ "):
            target = line[4:]
            path = None if target == "/dev/null" else target.removeprefix("b/")
            if path is not None:
                yield path, None, path
        elif line.startswith("@@"):
            match = HUNK.match(line)
            number = int(match.group(1)) if match else 0
        elif line.startswith("+") and path is not None:
            yield path, number, line[1:]
            number += 1


def hits(terms, title="", body="", base=None, head=None, cwd=None):
    """Returns (places with a hit, number of texts checked)."""
    pattern = matcher(terms)
    found, checked = [], 0
    for place, text in (("PR title", title), ("PR body", body)):
        if text:
            checked += 1
            if pattern.search(text):
                found.append(place)
    if base and head:
        for sha, message in commit_messages(base, head, cwd):
            checked += 1
            if pattern.search(message):
                found.append(f"commit {sha}")
        for path, number, text in added_lines(base, head, cwd):
            checked += 1
            if pattern.search(text):
                found.append(path if number is None else f"{path}:{number}")
    return found, checked


def main():
    terms = load_terms(os.environ.get("BLOCKED_TERMS"))
    if not terms:
        print("BLOCKED_TERMS is empty or missing, so nothing could be checked.")
        print("Set the Actions secret (and the Dependabot secret) BLOCKED_TERMS.")
        return 1
    base, head = os.environ.get("BASE_SHA"), os.environ.get("HEAD_SHA")
    found, checked = hits(
        terms,
        title=os.environ.get("PR_TITLE", ""),
        body=os.environ.get("PR_BODY", ""),
        base=base,
        head=head,
    )
    if checked == 0:
        print("Nothing was checked: no PR title, body, commit or diff. Set BASE_SHA and HEAD_SHA.")
        return 1
    for place in found:
        print(f"blocked term at: {place}")
    if found:
        print(f"{len(found)} hit(s). Remove the term; the list is the BLOCKED_TERMS secret.")
        return 1
    print(f"OK: {len(terms)} terms, {checked} texts checked, no hit")
    return 0


if __name__ == "__main__":
    sys.exit(main())
