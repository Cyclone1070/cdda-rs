#!/usr/bin/env python3
"""**Break the rule on purpose, and put it back byte for byte.**

The mutation check is the only thing that distinguishes a test from a decoration. Doing it by hand has cost this port
real rounds: a reverse string replacement silently misses when a formatter has reflowed the text, the test passes
against unmutated code, and the honest-looking conclusion - "the test cannot fail" - is wrong. Twice a mutation was
not restored at all and one of them reached `main`.

So this tool removes the two ways that goes wrong:

- **The restore is the file's own bytes**, saved before the write and put back afterwards, never a reverse edit.
- **A mutation that does not land is an error**, not a pass. If the text is not there, the run stops.

    python3 tools/mutate.py --run "<command>" --mutation <file> "<old>" "<new>" [--mutation ...]

The command is run once per mutation and is expected to **fail** - that is the mutation being caught. Its exit status,
its first failing line and the verdict are printed. Exit 0 means every mutation was caught and restored; exit 1 means at
least one was not caught (the test is decorative) or did not land (the spec is wrong).
"""

from __future__ import annotations

import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def split_spec(path: str, old: str, new: str) -> tuple[pathlib.Path, str, str]:
    """A mutation is a file and two texts. **The texts are taken verbatim**: Rust is full of `::`, so a separator
    would have to be escaped, and a spec that mangles `crate::foo` is worse than no spec at all."""
    if not old:
        raise SystemExit("the text to replace is empty")
    return ROOT / path, old, new


def main(argv: list[str]) -> int:
    """Apply each mutation, watch the command fail, restore, and report."""
    command = ""
    timeout = 900
    specs: list[tuple[str, str, str]] = []
    index = 0
    while index < len(argv):
        if argv[index] == "--run":
            command = argv[index + 1]
            index += 2
            continue
        if argv[index] == "--timeout":
            timeout = int(argv[index + 1])
            index += 2
            continue
        if argv[index] == "--mutation":
            specs.append((argv[index + 1], argv[index + 2], argv[index + 3]))
            index += 4
            continue
        raise SystemExit("unknown argument: " + argv[index])
    if not command or not specs:
        raise SystemExit("need --run <command> and at least one --mutation")

    journal = ROOT / ".git" / "mutate-journal"
    if journal.exists():
        raise SystemExit("a journal from an interrupted run is here: " + str(journal) + " - restore it before mutating again")
    problems = 0
    for spec in specs:
        path, old, new = split_spec(*spec)
        original = path.read_bytes().decode()
        if old not in original:
            print("DID NOT LAND: " + str(path.relative_to(ROOT)) + " does not contain the text to replace")
            print("    " + old.splitlines()[0])
            problems += 1
            continue
        resolved = path.resolve()
        if ROOT not in resolved.parents:
            print("REFUSED: " + str(path) + " is outside the repository")
            problems += 1
            continue
        # **The journal is written before the mutation and removed after the restore.** A SIGTERM is the case that
        # made this necessary: the mitigation used to be a `finally`, which a killed process never reaches.
        journal.write_text(str(resolved))
        path.write_text(original.replace(old, new, 1), encoding="utf-8")
        try:
            done = subprocess.run(command, cwd=ROOT, shell=True, capture_output=True, text=True,
                                  check=False, timeout=timeout)
        except subprocess.TimeoutExpired:
            print("TIMED OUT: " + old.splitlines()[0].strip())
            problems += 1
            done = None
        finally:
            # **The bytes go back exactly**, which is the whole reason this tool exists.
            path.write_text(original, encoding="utf-8")
            journal.unlink(missing_ok=True)
        if done is None:
            continue
        if path.read_bytes().decode() != original:
            print("RESTORE FAILED: " + str(path.relative_to(ROOT)))
            problems += 1
            continue
        first = ""
        for line in (done.stdout + done.stderr).splitlines():
            if "FAIL" in line or "panicked" in line:
                first = line.strip()
                break
        # **A build error is not a catch.** The point of the run is that a *test* failed; a command that never
        # compiled would exit non-zero for a reason that says nothing about the rule.
        # **A build error is not a catch**: an `error[E...]` means the mutation never compiled, which says nothing
        # about the rule. Anything else that exits non-zero is a failing test, which is what a mutation is for.
        output = done.stdout + done.stderr
        looked_like_a_test = ("FAIL" in output or "panicked" in output or "test result: FAILED" in output)
        broken_tooling = ("error[E" in output or "command not found" in output or "linker" in output)
        failed_a_test = done.returncode != 0 and looked_like_a_test and not broken_tooling
        if not failed_a_test:
            print("NOT CAUGHT: " + old.splitlines()[0].strip())
            problems += 1
        else:
            print("caught:     " + old.splitlines()[0].strip())
            if first:
                print("    " + first)
    print("")
    print(str(len(specs) - problems) + " of " + str(len(specs)) + " mutations caught and restored.")
    return 0 if problems == 0 else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
