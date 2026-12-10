#!/usr/bin/env python3
"""Generate `corpus/sub-body-parts.json` from the pinned CDDA reference checkout.

The reference loads `sub_body_part` prototypes through `sub_body_part_factory`
(`src/subbodypart.cpp:11`), a **file-local** `generic_factory` with no `get_all()` and no
accessor, and `body_part_type::get_all()` never returns one - so unlike every other table
in this corpus, the sub-parts **cannot be dumped from a running reference**. The game's own
JSON is therefore the only source, and it is the same file the reference itself reads:
`data/json/body_parts.json`, filtered to the `sub_body_part` entries.

Nothing is typed by hand and nothing is computed: each entry keeps the fields the port's
rules ask for, with the reference's own defaults applied for the absent ones
(`subbodypart.cpp:61-80`: `secondary` false, `max_coverage` 0, `side` BOTH).

Usage:
    python3 tools/gen_sub_body_parts.py [--ref PATH] [--out PATH]
    python3 tools/gen_sub_body_parts.py --check        # fail if the output is stale

The output is reproducible: entries are sorted by id and carry no timestamps.
"""

import argparse
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
REF = ROOT / "references" / "Cataclysm-DDA"
OUT = ROOT / "corpus" / "sub-body-parts.json"

# `enum class side` (`subbodypart.h:21-26`) as the JSON spells it: a bare integer in the data, and the
# only three values the reference accepts.
SIDES = {0: "BOTH", 1: "LEFT", 2: "RIGHT"}


def build(ref: pathlib.Path) -> dict:
    path = ref / "data" / "json" / "body_parts.json"
    entries = json.loads(path.read_text())
    parts = []
    for entry in entries:
        if entry.get("type") != "sub_body_part":
            continue
        side = entry.get("side", 0)
        if side not in SIDES:
            raise SystemExit(f"sub_body_part {entry['id']}: unknown side {side!r}")
        parts.append(
            {
                "id": entry["id"],
                "parent": entry["parent"],
                "side": SIDES[side],
                "secondary": bool(entry.get("secondary", False)),
                "max_coverage": int(entry.get("max_coverage", 0)),
            }
        )
    parts.sort(key=lambda part: part["id"])
    return {
        "source": "data/json/body_parts.json, filtered to type == sub_body_part",
        "why": "sub_body_part_factory is file-local and has no get_all(), so no dump can reach them",
        "parts": parts,
    }


def render(table: dict) -> str:
    return json.dumps(table, indent=2, sort_keys=True) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--ref", type=pathlib.Path, default=REF)
    parser.add_argument("--out", type=pathlib.Path, default=OUT)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    text = render(build(args.ref))
    if args.check:
        current = args.out.read_text() if args.out.exists() else ""
        if current != text:
            print(f"stale: {args.out} does not match the pin", file=sys.stderr)
            return 1
        print(f"current: {args.out}")
        return 0
    args.out.write_text(text)
    print(f"wrote {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())