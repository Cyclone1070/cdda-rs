#!/usr/bin/env python3
"""Cuts one chunk's dice out of a trace, so a replay's fixture is exactly what the generator spent.

The reference's trace interleaves every draw the process makes. `mapgen_forest` now writes a `mark forest_mapgen_start`
before its square loop and a `mark forest_mapgen_end` after its item placement (`src/mapgen_functions.cpp`), so the draws
that belong to one chunk can be cut without guessing where the next chunk begins.

    tools/cut_dice_slice.py <trace> <out> [--which N]

`--which N` picks the N-th forest chunk in the trace (0 is the first). The output is a `Recording` the port replays: mark
lines are dropped, draw lines are kept verbatim.

Why this exists: the previous fixture was cut at a fixed line count and therefore ran past the end of its chunk, which made
"the replay consumed every draw" impossible to assert. The fixture now ends where the chunk ends, and the test asserts it.
"""

import argparse
import pathlib
import sys

START = "mark forest_mapgen_start"
END = "mark forest_mapgen_end"


def cut(trace: pathlib.Path, which: int) -> list[str]:
    """The draw lines of one forest chunk, in order, with the mark lines removed."""
    lines = trace.read_text().splitlines()
    seen = -1
    inside = False
    kept: list[str] = []
    for line in lines:
        if line == START:
            seen += 1
            if seen == which:
                inside = True
            continue
        if line == END:
            if inside:
                return kept
            continue
        if inside:
            kept.append(line)
    raise SystemExit(f"trace has only {seen + 1} forest chunks; asked for {which}")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=pathlib.Path)
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--which", type=int, default=0, help="which forest chunk, 0 is the first")
    options = parser.parse_args()
    kept = cut(options.trace, options.which)
    options.out.write_text("\n".join(kept) + "\n")
    print(f"{len(kept)} draws -> {options.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
