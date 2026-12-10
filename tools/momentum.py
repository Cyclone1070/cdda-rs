#!/usr/bin/env python3
"""The momentum tools: gate once per pushed tree, never per brick.

Why this exists. The full gate (remote_test.py --all) costs minutes on the build host. Running it for every one-file edit
turns a day of work into a handful of bricks, and rounds were lost to a gate that hung on a dead link instead of failing.
The fix is not discipline: it is a receipt the gate writes itself, keyed by the **tree** it tested, so pushing a tree that
has already passed costs nothing and pushing one that has not is refused.

Commands
    status    what the gate knows about HEAD, and whether it is worth running
    push      preflight, refuse or go, then push every ref
    receipt   read the receipt, or write one from what the gate just proved
    log       read the run log, and the numbers that come out of it
    selftest  prove the receipt logic without a host

Python 3.9 is the floor: a hook environment may hand this file /usr/bin/python3 on macOS, which is 3.9.6, and a
SyntaxError there would fail closed on every push.
"""

import json
import os
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
# **The root is the repository the hook is running for, not the directory this file happens to sit in.**
# The pre-push hook runs the *pushed commit's* copy of this file from a temporary directory, precisely so that a
# doctored worktree copy cannot green a push; without this, that copy would ask git about /tmp and resolve nothing.
ROOT = os.environ.get("CDDA_REPO_ROOT") or os.path.dirname(HERE)


def git(*args):
    """The stdout of one git command, stripped, or empty when it fails."""
    done = subprocess.run(
        ["git", *args], cwd=ROOT, capture_output=True, text=True, check=False
    )
    return done.stdout.strip()


def state_dir():
    """The git directory's momentum folder, which a linked worktree places somewhere else entirely.

    **`MOMENTUM_STATE` redirects it**, which is what lets the selftest exercise receipt logic without writing a receipt
    that a real push would then believe: a test that mints a receipt for HEAD's tree greens that tree.
    """
    if os.environ.get("MOMENTUM_STATE"):
        return os.environ["MOMENTUM_STATE"]
    path = git("rev-parse", "--git-path", "momentum")
    if not path:
        return os.path.join(ROOT, ".git", "momentum")
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def receipt_path(tree=""):
    """Where a receipt lives: **one file per tree**. A push of two refs judges two trees, and a single file meant the
    second gate overwrote the first, so the first ref could never be pushed."""
    return os.path.join(state_dir(), "receipts", (tree or "latest") + ".json")


def runs_path():
    """Where the run log lives."""
    return os.path.join(state_dir(), "runs.jsonl")


def tree_of(rev="HEAD"):
    """The tree a revision points at: what the receipt is keyed by, because an amend keeps it."""
    return git("rev-parse", rev + "^{tree}")


def dirty():
    """The paths the worktree has changed, which a receipt may not cover.

    **A git that cannot answer is not a clean tree.** git() turns any failure into empty output, and empty output used to
    read as "nothing changed", so a locked index or an unreadable repository minted a receipt for content nobody saw.
    """
    done = subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        return ["git status failed: the worktree cannot be shown to be clean"]
    return [line for line in done.stdout.splitlines() if line]


def read_receipt(tree=""):
    """The receipt for a tree, or the last one written, or nothing when the gate has never written one."""
    for path in (receipt_path(tree), receipt_path()):
        try:
            with open(path, encoding="utf-8") as handle:
                entry = json.load(handle)
        except (OSError, ValueError):
            continue
        if not tree or entry.get("tree") == tree:
            return entry
    return None


def write_receipt(entry):
    """Records what the gate tested, under the tree it tested."""
    os.makedirs(os.path.dirname(receipt_path(entry.get("tree", ""))), exist_ok=True)
    body = json.dumps(entry, indent=2, sort_keys=True) + chr(10)
    # **Both the tree's own file and the latest one.** The pre-push checker is read from origin/main, which may be an older
    # schema than the local tool that just wrote the receipt: a push right after a receipt-schema change would otherwise be
    # refused by the previous version of this very file, which is a deadlock nobody can push out of.
    legacy = os.path.join(state_dir(), "receipt.json")
    for path in (receipt_path(entry.get("tree", "")), receipt_path(), legacy):
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(body)
    return entry


def remote():
    """The build host, from the environment so a test can point somewhere harmless."""
    return os.environ.get("MOMENTUM_REMOTE", "cyc@elitedesk")


def preflight(host=None, timeout=15):
    """Whether the build host answers at all, in seconds rather than in a gate's own twenty minutes."""
    if shutil.which("ssh") is None:
        return False
    try:
        done = subprocess.run(
            [
                "ssh",
                "-o", "BatchMode=yes",
                "-o", "ConnectTimeout=10",
                "-o", "ServerAliveInterval=5",
                "-o", "ServerAliveCountMax=1",
                host or remote(),
                "true",
            ],
            capture_output=True,
            timeout=timeout,
            check=False,
        )
        return done.returncode == 0
    except (subprocess.TimeoutExpired, OSError):
        return False


def gate_advice():
    """What the gate would have to do for HEAD, in one line a reader can act on."""
    tree = tree_of()
    changed = dirty()
    receipt = read_receipt(tree)
    if changed:
        return "needs gate: the worktree has " + str(len(changed)) + " changed path(s)"
    if receipt and receipt.get("tree") == tree:
        minutes = max(0, (time.time() - receipt.get("when", 0)) / 60.0)
        return (
            "already green for this tree - skip the gate ("
            + str(round(minutes))
            + " min old, "
            + str(receipt.get("suite", "?"))
            + " tests)"
        )
    if receipt:
        return "needs gate: the receipt is for another tree"
    return "needs gate: no receipt has ever been written"


def record(kind, detail):
    """Appends one line to the run log, which is the only place momentum can be read from."""
    os.makedirs(state_dir(), exist_ok=True)
    line = {"when": time.time(), "kind": kind}
    line.update(detail)
    with open(runs_path(), "a", encoding="utf-8") as handle:
        handle.write(json.dumps(line, sort_keys=True) + chr(10))


def command_status(_argv):
    """Prints what the gate knows, which is what a reader needs before paying minutes."""
    receipt = read_receipt()
    print("HEAD tree:    " + (tree_of() or "?"))
    print("origin/main:  " + (tree_of("origin/main") or "?"))
    if receipt:
        age = max(0, (time.time() - receipt.get("when", 0)) / 60.0)
        print("receipt:      " + str(receipt.get("tree", "?")) + "  " + str(round(age)) + " min old")
        print("  tested:     " + str(receipt.get("mode", "?")) + " on " + str(receipt.get("host", "?")))
        print("  counts:     " + str(receipt.get("suite", "?")) + " passed, " + str(receipt.get("skipped", "?")) + " skipped")
    else:
        print("receipt:      none")
    changed = dirty()
    print("dirty:        " + (str(len(changed)) + " path(s)" if changed else "clean"))
    for line in changed[:8]:
        print("  " + line)
    print("")
    print(gate_advice())
    return 0


def batch_of(sha=None, base="origin/main"):
    """**What one pushed ref actually carries**, measured rather than claimed: the commits, the tests added net,
    and the non-blank source lines added between `base` and `sha`.

    This exists because a rule in `AGENTS.md` was satisfied in letter and broken in spirit the very next round: a
    single test plus a document edit *looks* like a batch. The measurement is deliberately coarse - it cannot tell a
    real rule from three empty tests - and it says so in the refusal.

    **The base must resolve.** A missing or stale `origin/main` would make a thin push look fat, so an unanswerable
    base is a refusal with its own message rather than a quiet zero.
    """
    sha = sha or git("rev-parse", "HEAD")
    if not git("rev-parse", "--verify", base + "^{commit}"):
        return {"error": "the base " + base + " does not resolve: fetch it, then measure again", "commits": 0, "tests": 0, "source": 0}
    range_spec = base + ".." + sha
    commits = [line for line in (git("rev-list", range_spec) or "").split(chr(10)) if line]
    diff = git("diff", "--numstat", range_spec) or ""
    tests_added = 0
    source_added = 0
    for line in diff.split(chr(10)):
        parts = line.split(chr(9))
        if len(parts) != 3:
            continue
        added, removed, path = parts
        if added == "-":
            continue
        # **Only a Rust file can carry a test fn**, which is what stops a `#[test]` quoted in a document from
        # counting as a batch.
        if path.endswith(".rs"):
            tests_added += int(added or 0) - int(removed or 0)
        if path.startswith(("crates/", "tools/", "docs/")):
            source_added += int(added or 0)
    # Count the **test functions** the diff adds, net of the ones it removes: three empty `#[test]`s cannot fake a
    # batch, and swapping three real tests for three empty ones cannot either.
    added_fns = 0
    removed_fns = 0
    body = git("diff", "-U0", range_spec) or ""
    pending = {"+": False, "-": False}
    for line in body.split(chr(10)):
        if line.startswith("+++") or line.startswith("---"):
            continue
        if line.startswith("+") or line.startswith("-"):
            sign = line[0]
            text = line[1:].strip()
            if text.startswith("#[test]") or text.startswith("#[tokio::test]"):
                pending[sign] = True
                continue
            if pending[sign] and text.startswith("fn "):
                if sign == "+":
                    added_fns += 1
                else:
                    removed_fns += 1
                pending[sign] = False
            continue
        if not line.startswith(" "):
            pending = {"+": False, "-": False}
    return {"commits": len(commits), "tests": added_fns - removed_fns, "source": source_added}


def batch_advice(sha=None, base="origin/main"):
    """The sentence a push prints about what it is carrying, and whether it is thin."""
    shape = batch_of(sha, base)
    if shape.get("error"):
        return shape["error"], True, shape
    thin = shape["tests"] < 3 and shape["source"] < 40
    line = (str(shape["commits"]) + " commit(s), " + str(shape["tests"]) + " test(s), +"
            + str(shape["source"]) + " line(s) since " + base)
    return line, thin, shape


def command_push(argv):
    """The one way to push: prove the tree first, then push every ref.

    **The arguments are passed through to git, not filtered.** The previous version dropped every argument starting with
    "-", so `momentum push --dry-run` performed a real push and `-u` or `--force-with-lease` were silently discarded - a
    dry run that pushes is worse than no dry run at all.
    """
    reason = ""
    rest = []
    index = 0
    while index < len(argv):
        if argv[index] == "--reason":
            reason = argv[index + 1] if index + 1 < len(argv) else ""
            index += 2
            continue
        rest.append(argv[index])
        index += 1
    if not reason and not preflight():
        print("the build host does not answer. Queue the work, or pass --reason <sha>:<why>.")
        return 2
    advice = gate_advice()
    print(advice)
    # **Every ref named on the command line is judged, not just HEAD.** `momentum push origin otherbranch` used to check
    # whatever HEAD happened to be, which is the one tree it was not pushing.
    named = [argument for argument in rest if not argument.startswith("-")]
    wanted = []
    for spec in named[1:]:
        source = spec.split(":")[0]
        sha = git("rev-parse", "--verify", source + "^{commit}")
        if sha:
            wanted.append(sha)
    if not wanted:
        head = git("rev-parse", "HEAD")
        wanted = [head] if head else []
    missing = [
        sha for sha in wanted
        if (read_receipt(git("rev-parse", sha + "^{tree}")) or {}).get("tree") != git("rev-parse", sha + "^{tree}")
    ]
    head = git("rev-parse", "HEAD")
    if reason and any(not reason.startswith(sha + ":") for sha in wanted):
        print("a reason must name every sha it is about, as <sha>:<why>, one sentence each")
        return 5
    if reason and head not in reason and head:
        print("a reason must name the sha it is about: --reason " + head + ":<why>")
        return 5
    if missing and not reason:
        for sha in missing:
            print("momentum: no receipt for " + sha[:8] + ", which this push would move")
        print("run: python3 tools/remote_test.py --all --receipt")
        return 3
    if advice.startswith("needs gate") and not reason and not missing:
        print("run: python3 tools/remote_test.py --all --receipt")
        return 3
    # **A thin push is refused**, because the batching rule was broken in its first round by a commit that looked
    # full: one test and a document edit. Three tests or forty production lines is a coarse instrument - three trivial
    # tests defeat it - but it makes the thin push loud instead of invisible, and `--reason` records the exception the
    # same way an unverified push is recorded.
    thin = []
    for sha in wanted:
        thin_line, is_thin, _shape = batch_advice(sha)
        print("batch:  " + sha[:8] + "  " + thin_line)
        if is_thin:
            thin.append((sha, thin_line))
    if thin and not reason:
        print("momentum: this push carries fewer than 3 tests and fewer than 40 source lines.")
        print("settle another unit or two, then push once - or pass --reason " + thin[0][0] + ":<why this is one unit>")
        return 6
    if reason:
        record("push", {"ok": None, "unverified": True, "reason": reason, "tree": tree_of()})
    done = subprocess.run(["git", "push", *rest],
                          cwd=ROOT, capture_output=True, text=True, check=False)
    sys.stdout.write(done.stdout)
    sys.stderr.write(done.stderr)
    record("push", {"ok": done.returncode == 0, "tree": tree_of()})
    return done.returncode


def command_receipt(argv):
    """Reads the receipt. **Nothing may write one from arguments**: a receipt is a claim about a gate run, and the gate
    is the only thing that ran it.

    The writer used to accept `receipt mode=all tree=<sha> suite=1` and write exactly that, which made every refusal in
    this file advisory: a push could be greened by typing one line. A receipt now comes from `remote_test.py --all
    --receipt` or it does not exist.
    """
    if argv:
        print("receipts are written by the gate: python3 tools/remote_test.py --all --receipt")
        return 4
    print(json.dumps(read_receipt() or {}, indent=2, sort_keys=True))
    return 0


def command_log(argv):
    """Prints the momentum numbers: gate runs per push, and what a tree cost."""
    durations = bool(argv) and "--durations" in argv
    lines = []
    try:
        with open(runs_path(), encoding="utf-8") as handle:
            for line in handle:
                line = line.strip()
                if line:
                    lines.append(json.loads(line))
    except OSError:
        print("no runs recorded yet")
        return 0
    gates = [entry for entry in lines if entry.get("kind") == "gate"]
    pushes = [entry for entry in lines if entry.get("kind") == "push"]
    print("gate runs: " + str(len(gates)))
    print("pushes:    " + str(len(pushes)))
    if pushes:
        print("gates per push: " + str(round(len(gates) / float(len(pushes)), 2)))
    # **The shape of the last push**, which is the number the batching rule is about: a gate is five minutes and a
    # push of one test is a cycle wasted, so it is printed every time rather than looked up when someone remembers.
    thin_line, thin, _shape = batch_advice()
    print("current batch: " + thin_line + ("  (thin)" if thin else ""))
    recent = [entry for entry in pushes if entry.get("when")]
    if recent:
        age = max(0, (time.time() - recent[-1].get("when", 0)) / 60.0)
        print("last push:     " + str(round(age)) + " min ago")
    # **Where the time goes**, stage by stage, from every run that recorded one: a number nobody can see is a number
    # nobody can improve, and the first thing to measure is which stage is worth attacking.
    if durations:
        runs = [entry for entry in lines if entry.get("kind") == "run"]
        if not runs:
            print("no run has recorded a stage timing yet")
            return 0
        by_stage = {}
        for entry in runs:
            for stage, seconds in (entry.get("stages") or {}).items():
                by_stage.setdefault(stage, []).append(seconds)
        for stage, seconds in sorted(by_stage.items()):
            seconds.sort()
            middle = seconds[len(seconds) // 2]
            print(f"{stage}: median {middle}s over {len(seconds)} runs (max {seconds[-1]}s)")
        total = sum(len(entry.get("stages") or {}) for entry in runs)
        failures = sum(1 for entry in runs if entry.get("ok") is False)
        print(f"runs recorded: {len(runs)} ({failures} failed, {total} stages)")
    return 0


def hook_verdict(text, reason=""):
    """What the pre-push check answers for a git ref-line payload, without pushing anything.

    The payload is git's own: "local ref SP local sha SP remote ref SP remote sha". A test that hand-writes the same
    shape is the only way to notice a parser that reads the fields in the wrong order but happens to work because a
    ref name resolves to the commit its sha names.
    """
    saved = read_receipt()
    try:
        # **The code comes back as it is**, because the refusals are distinct numbers now: 6 is the batching
        # guard and 1 is a missing receipt, and a test that flattened them could not tell which fired.
        return _hook_with_text(text, reason)
    finally:
        if saved is not None:
            write_receipt(saved)


def _hook_with_text(text, reason):
    """Runs the hook body over `text`, reading the environment the way the real hook does."""
    import io
    import contextlib
    saved = os.environ.get("CDDA_PUSH_REASON")
    if reason:
        os.environ["CDDA_PUSH_REASON"] = reason
    elif "CDDA_PUSH_REASON" in os.environ:
        del os.environ["CDDA_PUSH_REASON"]
    stdin, sys.stdin = sys.stdin, io.StringIO(text)
    quiet = io.StringIO()
    try:
        with contextlib.redirect_stdout(quiet):
            return command_hook([])
    finally:
        sys.stdin = stdin
        if saved is None:
            os.environ.pop("CDDA_PUSH_REASON", None)
        else:
            os.environ["CDDA_PUSH_REASON"] = saved


def command_selftest(_argv):
    """Proves the receipt logic without a host: the tree key, the dirty refusal, and the mode rule.

    **In a scratch state directory.** The test writes receipts to prove they are read, and a receipt for HEAD's tree left
    behind in the real store is a green light a push would believe: the test used to mint one on every run.
    """
    import tempfile
    scratch = tempfile.mkdtemp(prefix="momentum-selftest-")
    saved_state = os.environ.get("MOMENTUM_STATE")
    os.environ["MOMENTUM_STATE"] = scratch
    failures = []
    tree = tree_of()
    if not tree:
        failures.append("HEAD has no tree")
    saved = read_receipt()
    try:
        write_receipt({"tree": tree, "when": time.time(), "mode": "all", "suite": "1", "skipped": "0"})
        advice = gate_advice()
        if dirty():
            if not advice.startswith("needs gate"):
                failures.append("a dirty worktree was called green")
        elif not advice.startswith("already green"):
            failures.append("a receipt for HEAD's tree did not satisfy the gate")
        if command_receipt(["mode=fast"]) != 4:
            failures.append("a focused run minted a receipt")
        write_receipt({"tree": "deadbeef", "when": time.time(), "mode": "all"})
        if not gate_advice().startswith("needs gate"):
            failures.append("a receipt for another tree satisfied the gate")
        # **The ref line is git's own shape**, and a parser that reads it in the wrong order still passes by accident:
        # a ref name resolves to the same commit as its sha. These four cases are what tell them apart.
        write_receipt({"tree": tree, "when": time.time(), "mode": "all", "suite": "1", "skipped": "0"})
        head = git("rev-parse", "HEAD")
        gated = "refs/heads/t " + head + " refs/heads/t 0" * 1
        # **The batch guard answers before the receipt one**, so this case names a reason: the tree in the scratch
        # storage is thin by construction, and a real push of it would be refused for exactly that reason.
        if hook_verdict(gated, head + ":selftest") != 0:
            failures.append("a receipt for the pushed sha was refused")
        if hook_verdict(gated) != 6:
            failures.append("a thin push with a receipt was not refused by the batching guard")
        if hook_verdict("refs/heads/t " + "0" * 40 + " refs/heads/t " + head) != 0:
            failures.append("a delete was refused")
        if hook_verdict("refs/heads/t " + "f" * 40 + " refs/heads/t 0") != 1:
            failures.append("a sha with no receipt was allowed")
        if hook_verdict("refs/heads/t " + "f" * 40 + " refs/heads/t 0", head + ":why") != 1:
            failures.append("a reason naming another sha allowed the push")
        if hook_verdict("refs/heads/t " + "f" * 40 + " refs/heads/t 0", "f" * 40 + ":why") != 0:
            failures.append("a reason naming the pushed sha was refused")
    finally:
        if saved is None:
            try:
                os.remove(receipt_path())
            except OSError:
                pass
        else:
            write_receipt(saved)
    if saved_state is None:
        os.environ.pop("MOMENTUM_STATE", None)
    else:
        os.environ["MOMENTUM_STATE"] = saved_state
    import shutil
    shutil.rmtree(scratch, ignore_errors=True)
    if failures:
        for failure in failures:
            print("FAIL: " + failure)
        return 1
    print("momentum selftest: ok")
    return 0


def command_hook(_argv):
    """The pre-push check: every ref being pushed must have a receipt for its own tree.

    Git hands the hook one line per ref, in git's own order: **local ref, local sha, remote ref, remote sha**. The earlier
    parser read the first three fields as sha, sha, ref and appeared to work only because a ref name resolves to the same
    commit as its sha: it would have judged a delete by its ref name and a reason by the wrong field. A delete has an
    all-zero local sha and needs no receipt. A tag points at a commit and is judged by that commit's tree. A push of a tree with no receipt is refused unless
    CDDA_PUSH_REASON names the pushed sha and a reason, which is recorded: CI is then the authority, and the log says so.
    """
    # **A bypass is a sentence, not a flag.** The old boolean environment variable could be set once and forgotten, so
    # every push after it was unverified and nobody could tell. A reason must name the full sha it is about, which makes
    # it impossible to carry over to another commit, and it is written to the run log where it can be counted.
    reason = os.environ.get("CDDA_PUSH_REASON", "")
    lines = [line.split() for line in sys.stdin.read().splitlines() if line.strip()]
    if not lines:
        return 0
    problems = []
    for parts in lines:
        if len(parts) < 4:
            problems.append("a ref line git did not write: " + " ".join(parts))
            continue
        _local_ref, local, ref, _remote_sha = parts[0], parts[1], parts[2], parts[3]
        if set(local) == {"0"}:
            continue
        tree = git("rev-parse", local + "^{tree}")
        if not tree:
            problems.append("cannot resolve " + local + " for " + ref)
            continue
        receipt = read_receipt(tree)
        if receipt is None or receipt.get("tree") != tree:
            problems.append(ref + " at " + local[:8] + " has no receipt for tree " + tree[:12])
    pushed = [parts[1] for parts in lines if len(parts) >= 4 and set(parts[1]) != {"0"}]
    # **The same thin check as `momentum push`, because a guard only one wrapper calls is not a guard.** A plain
    # `git push` runs this hook and must meet the batching rule too; `CDDA_PUSH_REASON` excuses it exactly as it
    # excuses a missing receipt, and the log records the sentence.
    thin = []
    for sha in pushed:
        thin_line, is_thin, _shape = batch_advice(sha)
        print("batch:  " + sha[:8] + "  " + thin_line)
        if is_thin:
            thin.append(sha)
    unverified = bool(reason) and all(sha in reason for sha in pushed)
    if problems and not unverified:
        for problem in problems:
            print("momentum: " + problem)
        print("")
        print("gate it once:  python3 tools/remote_test.py --all --receipt")
        print("or say why:    CDDA_PUSH_REASON=<full sha>:<why> git push")
        return 1
    if thin and not unverified:
        for sha in thin:
            print("momentum: " + sha[:8] + " carries fewer than 3 tests and fewer than 40 lines")
        print("settle another unit or two, then push once - or say why: CDDA_PUSH_REASON=" + thin[0] + ":<why this is one unit>")
        return 6
    if problems:
        record("push", {"ok": None, "unverified": True, "problems": len(problems)})
        print("momentum: pushing unverified, CI is the authority")
    return 0


COMMANDS = {
    "status": command_status,
    "push": command_push,
    "receipt": command_receipt,
    "log": command_log,
    "selftest": command_selftest,
    "hook": command_hook,
}


def main(argv):
    """Dispatches one command, or prints the ones there are."""
    if len(argv) < 2:
        print(__doc__)
        return 0
    handler = COMMANDS.get(argv[1])
    if handler is None:
        print("unknown command: " + argv[1])
        return 1
    return handler(argv[2:])


if __name__ == "__main__":
    sys.exit(main(sys.argv))
