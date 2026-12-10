#!/usr/bin/env python3
"""**Find the scar tissue a mutation leaves behind.**

A mutation is a deliberate break made to watch a test fail. The restore is the part that goes wrong: string
surgery on a file a formatter also writes silently matches nothing, and the broken code ships while the record
says the rule is there. Round 305 of this port did exactly that - `match None::<String>`, unreachable, committed,
described in `parity.md` as present.

This is a **screen**, not a proof. It knows the shapes a leftover mutation takes, not the meaning of the code, so
a hit is a question ("was this deliberate?") and a clean run is only the absence of these shapes.

    python3 tools/leftovers.py            # report, and exit 1 when anything is found

Every hit must be read by a person. The one thing it can promise is that it never edits anything.
"""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

# **The shapes a leftover looks like**, each with the reason it is suspicious rather than a defect. A construct
# that is legitimately used somewhere gets its site listed in ALLOWED with a reason, so the screen stays quiet
# without being silenced.
SHAPES: list[tuple[str, str, str]] = [
    (r"match\s+None::<", "a match on a constant answer: the arms are unreachable, which is a disabled rule"),
    (r"\bif\s+false\b", "a branch that can never run"),
    (r"&&\s*false\b", "a conjunct that can never hold"),
    (r"\|\|\s*true\b", "a disjunct that always holds"),
    (r"\bunimplemented!\(", "a rule that panics instead of deciding"),
    (r"\btodo!\(", "a rule that is not written"),
    (r"\bdbg!\(", "a debug print left in the code"),
    (r"\b_unused\b", "a name that admits it is not used"),
    # **`let _ =` is not on the list**: discarding the answer of a write is ordinary, and a screen that flags the
    # ordinary is a screen nobody reads. What is left is the shapes that have no innocent reading.
]

ALLOWED: dict[str, str] = {}


def sites() -> list[tuple[str, int, str, str]]:
    """Every hit, as (path, line number, the line, why it is suspicious)."""
    found: list[tuple[str, int, str, str]] = []
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        relative = path.relative_to(ROOT).as_posix()
        for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
            stripped = line.strip()
            if stripped.startswith("///") or stripped.startswith("//!"):
                continue
            for shape, reason in SHAPES:
                if re.search(shape, line):
                    found.append((relative, number, stripped, reason))
    return found


def main() -> int:
    """Report every hit, and fail when one is unread."""
    found = sites()
    unexplained = [hit for hit in found if f"{hit[0]}:{hit[1]}" not in ALLOWED]
    for path, number, line, reason in unexplained:
        print(f"{path}:{number}: {reason}")
        print(f"    {line}")
    print(f"\n{len(found)} hits, {len(unexplained)} unread.")
    if unexplained:
        print("READ EACH ONE. If it is deliberate, add it to ALLOWED with the reason.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
