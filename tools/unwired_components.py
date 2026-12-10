#!/usr/bin/env python3
"""Screens the store for components that are written and never read, or read and never written.

Why this exists: rounds 293-299 of this port each found the same species of defect by hand - a rule
whose parts were all present and never wired. A parameter nobody passed, a pool nobody refilled, a
component nobody wrote (\`Wielding\`), a component nobody read (\`LastAim\`). Each was invisible to the
suite because a test can only fail if it asks the question.

**This is a screen, not a proof.** It reads source text, so it cannot follow a component through a
generic helper, a tuple insert more than a few lines from the name, or a table keyed by name. Every
hit must be hand-checked before it becomes a round's work - the two confirmed hits so far were found
by grepping the name afterwards and reading every site.

    python3 tools/unwired_components.py           # the screen
    python3 tools/unwired_components.py --name T  # every site of one component

Exit code is always 0: this reports, it does not judge.
"""
from __future__ import annotations

import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent / "crates" / "sim" / "src"
DERIVE = re.compile(
    r"#\[derive\([^)]*Component[^)]*\)\]\s*(?:#\[[^\]]*\]\s*)*pub struct (\w+)"
)
WRITE_MARKERS = ("insert(", "get_mut::<", "spawn(")
READ_MARKERS = ("get::<", "With<", "query", "Without<")


def component_names() -> list[str]:
    names = set()
    for path in ROOT.rglob("*.rs"):
        names.update(DERIVE.findall(path.read_text()))
    return sorted(names)


def classify() -> tuple[dict[str, int], dict[str, int]]:
    writes = collections.Counter()
    reads = collections.Counter()
    sources = list(ROOT.rglob("*.rs"))
    texts = {path: path.read_text() for path in sources}
    for name in component_names():
        for text in texts.values():
            for found in re.finditer(r"\b" + name + r"\b", text):
                window = text[max(0, found.start() - 300):found.start()].split(";")[-1]
                if any(marker in window for marker in WRITE_MARKERS):
                    writes[name] += 1
                elif any(marker in window for marker in READ_MARKERS):
                    reads[name] += 1
    return writes, reads


def show_sites(name: str) -> None:
    for path in sorted(ROOT.rglob("*.rs")):
        for number, line in enumerate(path.read_text().splitlines(), start=1):
            if re.search(r"\b" + name + r"\b", line):
                print(f"{path.relative_to(ROOT.parent.parent.parent)}:{number}: {line.strip()}")


def main() -> None:
    if "--name" in sys.argv:
        name = sys.argv[sys.argv.index("--name") + 1]
        show_sites(name)
        return
    writes, reads = classify()
    every = set(writes) | set(reads)
    print(f"{len(every)} components in the store\n")
    written_unread = sorted(
        (writes[n], n) for n in every if writes[n] and not reads[n]
    )
    read_unwritten = sorted((reads[n], n) for n in every if reads[n] and not writes[n])
    print("=== written, never read (a rule that may be decorative) ===")
    for count, name in written_unread:
        print(f"  {name:34} writes={count}")
    print()
    print("=== read, never written (a rule that may see nothing) ===")
    for count, name in read_unwritten:
        print(f"  {name:34} reads={count}")
    print()
    print("Every line above is a question, not a finding: rerun with --name <T> and read the sites.")


if __name__ == "__main__":
    main()
