"""Fails when a public rule has no caller anywhere in the tree.

A rule the port has finished is a rule something calls: a system, another rule, or a test. A `pub fn` that nothing names is one of exactly three things, and all three want a human's eyes
before they land:

* **a rule waiting for its caller** - named in `docs/parity.md`, allowed here with the reason;
* **a leftover from a rename** - dead code, which should go;
* **a second implementation of a rule that already has one** - the failure this check exists for. Round 1358 wrote `melee::wear_chance` beside the already-ported
  `melee::melee_wear_chance`, and the only signal that anything was wrong was that nothing called the new one.

The check counts identifiers rather than parsing, which is enough for the question "does anything name this at all", and cheap enough to ride along with every gate run.
"""

import collections
import pathlib
import re
import sys

#: Rules that are ported and gated but whose caller is not written yet, with the reason they are allowed to be uncalled. Every entry is also named in `docs/parity.md`, because a
#: ledger that lives only in a script is a second source of truth about what is missing.
ALLOWED = {
}

DECLARATION = re.compile(r"^pub fn ([a-z_][a-z0-9_]*)", re.M)
IDENTIFIER = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
TYPE_DECLARATION = re.compile(r"^pub (struct|enum) ([A-Z][A-Za-z0-9_]*)", re.M)


def main() -> int:
    counts: collections.Counter[str] = collections.Counter()
    sources = {}
    for path in sorted(pathlib.Path("crates").rglob("*.rs")):
        text = path.read_text()
        sources[str(path)] = text
        counts.update(IDENTIFIER.findall(text))
    problems = []
    for path, text in sources.items():
        if "/tests/" in path or path.endswith("/tests.rs"):
            continue
        for name in DECLARATION.findall(text):
            # **Two is the threshold, not one**: the declaration itself is one occurrence, so a rule nothing calls has exactly one and a rule called once has two.
            if counts[name] <= 1 and name not in ALLOWED:
                problems.append(f"{path}: pub fn {name} has no caller and no ledger entry")
    # **A ledger entry that stopped being needed is an error**, which is the same discipline `#[expect]` gets from `unfulfilled_lint_expectations`: a list of
    # exceptions nobody removes grows into a record of things that were once true. `is_friendly` sat here for rounds after the charm tests started calling it.
    for name, reason in sorted(ALLOWED.items()):
        if counts[name] > 1:
            problems.append(
                f"{name} now has a caller, so its ledger entry is stale: {reason}"
            )
    for problem in problems:
        print(problem)
    # **Unused public types too**, which the rule scan above cannot see: a struct nobody builds is the same claim about the model as a function nobody
    # calls, and three of them sat in the tree - a marker component nothing inserted, and two shapes nothing constructed.
    for path, text in sources.items():
        if "/tests/" in path or path.endswith("/tests.rs"):
            continue
        for kind, name in TYPE_DECLARATION.findall(text):
            if counts[name] <= 1:
                problems.append(f"{path}: pub {kind} {name} has no user")
    if problems:
        for problem in problems:
            print(problem)
        print(
            f"\n{len(problems)} dead declaration(s). Either call it, delete it, or add it to ALLOWED here **and** to docs/parity.md with the reason it waits.",
            file=sys.stderr,
        )
        return 1
    print(f"no uncalled rules outside the ledger ({len(ALLOWED)} allowed)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
