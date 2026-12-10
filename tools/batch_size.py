#!/usr/bin/env python3
"""**One measurement of what a push carries, used by everything that judges one.**

The first batching guard was defeated eleven ways in a minute: it measured HEAD while pushing a branch, counted
test attributes in Markdown, and let three empty tests pass. The lesson is not 'count better' - a local heuristic is
advisory whatever it counts. This file is the single implementation, so the hook, momentum push and **CI** cannot
drift apart, and CI is the copy nobody can --no-verify past.

    python3 tools/batch_size.py --base <ref> --head <ref>

Exit 0 when the range is a batch or carries an exception trailer, 1 when it is thin, 2 when it cannot be measured -
**failing closed**, because an unanswerable base is exactly when a thin push would otherwise slip through.

What counts:

- **tests** - test functions added, net of removed, that can actually fail: a body reaching assert!, assert_eq!,
  panic!, expect( or unwrap(, or a should_panic attribute. A test with none of those cannot fail, so it is not a test -
  and crates/sim/tests/sim_suite/a_test_that_cannot_fail.rs enforces the same rule over the tree.
- **lines** - non-blank, non-comment lines added under crates/, tools/, docs/, oracle/.
- **commits** - for the report, not for the verdict.

The exception is a **trailer in the pushed commit**, not an environment variable and not a flag:
'Batch-Exception: <one sentence>'. CI prints it into the job summary, so every exception is visible on the commit
forever and countable. That is the whole mechanism: a push cannot be thin *and* silent.
"""

from __future__ import annotations

import re
import subprocess
import sys

# **The thresholds, in one place.** Three tests or forty lines: a rule normally brings its test, and a refactor normally
# brings its lines. Both are counted net, so a swap is not a batch.
TESTS_REQUIRED = 3
LINES_REQUIRED = 40

FAILING_CALLS = ("assert!", "assert_eq!", "assert_ne!", "panic!", "expect(", "unwrap(")
TEST_ATTR = re.compile(r"^\s*#\[(?P<attr>(?:tokio::)?test|should_panic)\b")


def git(root, *args):
    """The stdout of one git command, stripped, or empty when it fails."""
    done = subprocess.run(["git", *args], cwd=root, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        return ""
    return done.stdout


def test_functions_added(root, base, head):
    """Test functions the range adds, net of those it removes, counting only ones that can fail.

    A chunk per added attribute, closed by the next one: brace counting was tried and broke immediately on the
    closing brace of a struct literal inside the test body, which ended the function before its assertion and
    scored a real test as zero. The chunk is coarse - it can swallow the lines of a following test that was not
    touched - and coarse in the safe direction, because the ledger test alongside it forbids a test that cannot
    fail at all.
    """
    body = git(root, "diff", "-U0", base + ".." + head)
    counted = {"+": 0, "-": 0}
    chunk = {"+": [], "-": []}
    for line in body.splitlines():
        if line.startswith("+++") or line.startswith("---") or not line[:1] in ("+", "-"):
            continue
        sign = line[0]
        text = line[1:]
        if TEST_ATTR.match(text):
            if a_test_that_can_fail(chunk[sign]):
                counted[sign] += 1
            chunk[sign] = [text]
            continue
        chunk[sign].append(text)
    for sign in ("+", "-"):
        if a_test_that_can_fail(chunk[sign]):
            counted[sign] += 1
    return counted["+"] - counted["-"]


def a_test_that_can_fail(chunk):
    """Whether these lines are a test function with a way to fail in it."""
    if not any(line.strip().startswith("fn ") for line in chunk):
        return False
    return any(any(call in line for call in FAILING_CALLS) for line in chunk)


def lines_added(root, base, head):
    """Non-blank, non-comment lines added, which is what 'the push wrote something' means."""
    diff = git(root, "diff", "--numstat", base + ".." + head)
    total = 0
    for entry in diff.splitlines():
        parts = entry.split("\t")
        if len(parts) != 3:
            continue
        added, _removed, path = parts
        # **Production lines only.** Documentation and test bodies were inflating the count by ninety lines a round,
        # which is how a one-test push looked like a batch: the helmet round added 96 lines and two of them were the
        # rule. A path counts when it is crate source or a tool, and never when it sits under a tests directory.
        if added == "-" or not ("/src/" in path or path.startswith("tools/")):
            continue
        if "/tests/" in path or not path.endswith((".rs", ".py")):
            continue
        body = git(root, "diff", base + ".." + head, "--", path)
        for line in body.splitlines():
            if not line.startswith("+"):
                continue
            text = line[1:].strip()
            if not text or text.startswith(("//", "/*", "*", "#", "<!--")):
                continue
            total += 1
    return total


def exception_of(root, head):
    """The sentence a commit carries when it means to be a batch of one, or empty."""
    body = git(root, "log", "-1", "--format=%B", head)
    for line in body.splitlines():
        if line.lower().startswith("batch-exception:"):
            return line.split(":", 1)[1].strip()
    return ""


def measure(root, base, head):
    """The whole answer: what the range carries, whether it is thin, and the exception if it names one."""
    if not git(root, "rev-parse", "--verify", base + "^{commit}"):
        return {"error": "the base " + base + " does not resolve"}
    if not git(root, "rev-parse", "--verify", head + "^{commit}"):
        return {"error": "the head " + head + " does not resolve"}
    commits = [line for line in git(root, "rev-list", base + ".." + head).splitlines() if line]
    tests = test_functions_added(root, base, head)
    lines = lines_added(root, base, head)
    thin = tests < TESTS_REQUIRED and lines < LINES_REQUIRED
    return {
        "commits": len(commits),
        "tests": tests,
        "lines": lines,
        "thin": thin,
        "exception": exception_of(root, head),
    }


def main(argv):
    """Print the answer, and exit 0 (a batch), 1 (thin and silent), or 2 (cannot measure)."""
    root = "."
    base = "origin/main"
    head = "HEAD"
    index = 0
    while index < len(argv):
        if argv[index] == "--base":
            base = argv[index + 1]
            index += 2
            continue
        if argv[index] == "--head":
            head = argv[index + 1]
            index += 2
            continue
        if argv[index] == "--root":
            root = argv[index + 1]
            index += 2
            continue
        raise SystemExit("unknown argument: " + argv[index])
    shape = measure(root, base, head)
    if shape.get("error"):
        print("batch: " + shape["error"])
        return 2
    print("batch: " + str(shape["commits"]) + " commit(s), " + str(shape["tests"]) + " test(s), +"
          + str(shape["lines"]) + " line(s) from " + base + " to " + head)
    if shape["exception"]:
        print("exception: " + shape["exception"])
        return 0
    if shape["thin"]:
        print("thin: fewer than " + str(TESTS_REQUIRED) + " failing-capable tests and fewer than "
              + str(LINES_REQUIRED) + " lines")
        print("settle another unit or two and push once, or put 'Batch-Exception: <why>' in the commit")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
