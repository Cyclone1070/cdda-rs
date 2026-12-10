# AGENTS.md — what this repo is, what to read, what not to break

A Rust port of *Cataclysm: Dark Days Ahead*, built on `bevy_ecs`. Baseline: tag `0.I-1`,
commit `7b2efa5cea38e4d4d97dd0e63b28b9148623da59`. Desktop only — macOS, Linux, Windows, one
codebase.

## The one rule

**The architecture is absolute. This port translates the reference's logic, never its structure.**

| Comes across | Does not come across |
|---|---|
| what a rule decides, and the numbers it uses | the classes, members and containers it decides them in |
| the data's meaning | per-square arrays, parallel containers, caches beside the truth |
| the order the game's own steps depend on | a turn function that calls twenty subsystems in code |

Read [docs/01-architecture.md](docs/01-architecture.md) before touching code. If a task seems to
need a second store, a global or a per-square array, the task is understood wrongly, not the
architecture.

## Docs

| Doc | What it settles |
|---|---|
| [01-architecture.md](docs/01-architecture.md) | the store, the index, components, systems, the gates |
| [02-turn-loop.md](docs/02-turn-loop.md) | the shape of a turn and where the systems sit |
| [03-decisions.md](docs/03-decisions.md) | every decision with its rationale, and what it rejects |
| [04-validation.md](docs/04-validation.md) | what "the same behaviour" means and how it is proven |
| [05-roadmap.md](docs/05-roadmap.md) | the phases, in order, with what each closes |
| [06-inventory.md](docs/06-inventory.md) | the code surface being ported |
| [07-entity-component-map.md](docs/07-entity-component-map.md) | what is an entity, a component, a prototype, a cache |
| [08-workflow.md](docs/08-workflow.md) | how work is organised day to day |
| [09-testing-plan.md](docs/09-testing-plan.md) | the gates a change must pass |
| [10-task-breakdown.md](docs/10-task-breakdown.md) | the task list behind the roadmap |
| [11-oracle-harness.md](docs/11-oracle-harness.md) | building the reference and dumping ground truth |
| [12-platforms.md](docs/12-platforms.md) | the desktop targets |
| [13-test-inventory.md](docs/13-test-inventory.md) | the reference's tests, file by file |
| [14-test-porting.md](docs/14-test-porting.md) | how a reference test becomes a port test |
| [15-overmap-terrain-ids.md](docs/15-overmap-terrain-ids.md) | how overmap terrain ids are made |
| [parity.md](docs/parity.md) | the running record of what is ported and what is not |

## Gates

All builds run on `cyc@elitedesk`; nothing heavy runs on this machine.

| Command | Checks | Cost |
|---|---|---|
| `python3 tools/remote_test.py` | **the edit loop**: the packages and modules the working tree changed, their clippy, formatting | 9.5 s if nothing changed, ~23 s for an edit |
| `python3 tools/remote_test.py --all` | the whole workspace's suite and clippy, docs, oracle patch, formatting | ~4 min |
| `python3 tools/remote_test.py --slow` | adds the modules that cost minutes (`eoc_programs`: 30 s and 138 s) | ~3 min |
| `python3 tools/remote_test.py --docs` | every doc link, anchor and `file:line` citation | 4 s |
| `python3 oracle/apply_harness_patches.py --verify` | the oracle's patches still apply byte for byte | 12 s |
| `./tools/oracle_sync.sh --dump-<name>` | rebuilds the reference and dumps new ground truth | minutes |

**The focused run is the default and the full run is for before a push.** CI runs everything, including the slow
modules, so nothing is skipped anywhere that matters - it is only skipped where it would cost ten minutes to answer
a question a one-file edit did not ask.

Green means: suite passes, clippy quiet, docs consistent, oracle patches verified.

## The cycle

Every cycle is the same shape, and it ends when CI is green — not when the commit exists.

1. **Red.** A failing test first, from an oracle dump or a transcribed upstream case
   ([14-test-porting.md](docs/14-test-porting.md)). In the reference's order: dump, gate, port.
2. **Green.** The smallest change that passes it.
3. **Refactor**, then **mutation-check**: break the rule on purpose, watch the focused test fail,
   restore. A test that cannot fail proves nothing.
4. **Gate**: `python3 tools/remote_test.py` for the edit loop (focused, ~20 s), `--all` before a push.
   Read the exit status; a piped gate is not a gate.
5. **Commit** with the receipt in the message: suite counts, clippy, docs citations, QA results.
6. **Push, then poll CI until green.** A red run is the next cycle's work; nothing advances on it.

   ```bash
   git push
   sleep 300
   gh run view $(gh run list --limit 1 --workflow foundation \
     --json databaseId -q '.[0].databaseId') \
     --json headSha,status,conclusion \
     -q '"head=" + .headSha[0:8] + " status=" + .status + " conclusion=" + .conclusion'
   ```

   A run takes 10–15 minutes; poll every ~5 and keep working in between. Green means **the head SHA you
   pushed** is green — check the SHA, not just `conclusion`.

7. **Update the record**: [parity.md](docs/parity.md) and [13-test-inventory.md](docs/13-test-inventory.md).
   There is no handoff document: this file and the running record are the state.

### Velocity is a requirement

Green is necessary and **not sufficient**: the port only finishes if finding out whether you are green is cheap.
**Time from edit to answer should be seconds, not minutes.**

- **Two gates, two jobs.** The focused run (~10–25 s) is the edit loop; `--all` (~7–13 min) is only for before a
  push. Never run `--all` to answer a question the focused run can answer.
- **Long gates run in the background**, then you read the tail. A ten-minute gate must not block the next edit.
- **A lint needs a sweep, not a sync.** `cargo clippy -D warnings` only fails on diagnostics it *emits*, and a crate
  whose fingerprint has not moved is not re-checked, so the full gate touches the sources **when `clippy.toml` or the
  toolchain changed** - and only then, because sweeping every run made every run a cold build.
- **Read the exit status.** `… > log 2>&1; echo "exit=$?"`. A piped gate reports the pipe's status.
- **Commit early, push once.** A commit is instant; a push starts a 10–15 minute CI run.
- **Never re-run a green gate** whose inputs did not change.
- **Delegate the independent, serialise the shared** — subagents for reading and dumping; never two edits to one file.
- **One question per round**, written down before the code. If a gate takes ten minutes, the fix is usually to make
  the *change* smaller, not to run the gate less often.
- **Batch to the gate, not to the thought.** One question per round is a rule about *thinking*, not about
  committing: settle two or three related questions, then pay one gate. `--all --receipt` is the median **305 s**
  and a round is about **11 min**, so a gate per single small unit spends **~45 %** of the cycle waiting - and
  measured over the 2026-12-10 session that pattern produced **22 commits, +15 tests and ~12 rules in four hours**.
  The batch is coherent when the units share a module or a single rule's chain (a field, its loader and the rule
  that spends it); it is not a licence to mix unrelated subsystems, because then a red gate says nothing about
  which unit broke. **Enforced, not advised:** the pre-push hook and `momentum push` refuse a ref whose range adds
  fewer than three test functions and fewer than forty lines (`momentum.py:batch_of`), `momentum log` prints the
  current batch every time, and the escape is a sentence - `--reason <sha>:<why>` or `CDDA_PUSH_REASON` - recorded
  in the run log. **The three layers are one measurement:** `tools/batch_size.py` is run by the hook, by
  `momentum push` and by a CI job, so `--no-verify` changes nothing about the answer, and an empty `#[test]` is
  itself a gate failure (`architecture.rs:no_test_is_written_without_a_way_to_fail`). What still gets through: a
  `Batch-Exception:` trailer, and a rename whose lines are a refactor with no test. It makes the thin push loud,
  not impossible.
- **A fixture is part of the unit.** Before writing a rule, ask whether a test can *state* what the rule needs. A
  rule that lands with no way to be shown wrong is not shipped, it is hoped - and finding that out afterwards has
  cost whole rounds.
- **Never two gates at once.** They share one cargo lock and six cores on the build host, so a second run does not
  halve the wait - it doubles both and makes every timing measured under it meaningless.
- **Measure before optimising.** `python3 tools/momentum.py log --durations` reports the median of every stage of
  every run, failures included. The numbers that matter today: **clippy 8 s, build 6 s, the suite 530 s**, and the
  suite is dominated by the `cdda-cli` scenario and frame cases (60-180 s each), not by the port own tests.

### How the gate is enforced, and what is not enforced

| Layer | Mechanism | Defeated by |
| --- | --- | --- |
| formatting at commit | `.githooks/pre-commit` checks the **index snapshot** (`git checkout-index`), locally, offline, <2 s | `--no-verify` |
| the push | `.githooks/pre-push` judges **every ref** with the checker from **origin/main**, not from the commit being pushed | `--no-verify` |
| the receipt | written only by `remote_test.py --all --receipt`; a dirty worktree mints none, and no command can type one | a doctored gate |
| the bypass | `CDDA_PUSH_REASON=<full sha>:<why>` must name the sha it is about, and is recorded in the run log | an untrue reason |
| the batch | **one measurement** (`tools/batch_size.py`) run by the hook, by `momentum push` **and by a CI job**, so `--no-verify` changes nothing; counts failing-capable tests net and production lines net; the escape is a `Batch-Exception:` **trailer in the commit**, printed into the CI summary | a `Batch-Exception` line, or a rename with no test |
| a test that cannot fail | `architecture.rs:no_test_is_written_without_a_way_to_fail` scans all 3,724 tests for a body with no assertion and no call, which is the only way to fake a batch with empty tests | a test that calls a helper which asserts nothing |
| the mutation restore | `tools/mutate.py` puts back the file's **own bytes**, journals before mutating, and treats a non-landing or non-failing mutation as an error | a kill -9 with the journal removed by hand |
| the server | a ruleset refuses deletion and force-push on `main`; CI runs the suite, clippy and the documents on every push | a `--no-verify` push can still land **red** on main: the check is not required |

The first four keep the habit honest; **only the last one stops a lie**, and it only does that once `main` requires
the check. Nothing local is bulletproof, and anything that says otherwise is a promise, not a mechanism.

### One gate per tree, enforced

`tools/momentum.py` turns "never re-run a green gate" from advice into a mechanism. The full gate writes a receipt when
it passes (`--all --receipt`), keyed by the **tree** it tested, captured before anything is copied. `momentum push`
refuses to push a tree without one and costs nothing when the tree has one; `.githooks/pre-push` asks the same question,
so `git push` cannot skip it by accident. `git config core.hooksPath .githooks` installs the hook.

A focused gate is the edit loop and mints nothing: only `--all` may write a receipt, because a receipt for a tree says
the whole workspace passed on exactly that content - and a tree with uncommitted changes mints none, because a receipt
for HEAD would certify content that never ran. Receipts are kept per tree, so a push of two refs is judged on both.
When the build host is down, `CDDA_PUSH_REASON=<full sha>:<why>` pushes and lets CI be the authority: the reason must
name every pushed sha, so it cannot be set once and forgotten, and the run log records each use.

`python3 tools/momentum.py status` answers "is this tree already green" in a second. `python3 tools/remote_test.py
--preflight` answers "is the host alive" in ten, and exits 2 when it is not, instead of letting a gate wait out its
timeout on a dead link.
## What CI must run

`.github/workflows/foundation.yml`, on every push and pull request:

| Step | Command |
|---|---|
| formatting | `cargo fmt --all -- --check` |
| lints | `cargo clippy --workspace --all-targets -- -D warnings` |
| tests | `cargo test --workspace` |
| documents | `python3 tools/check_docs.py`, plus the generated inventory diff |

The runner fetches the reference's **data** at the pinned commit (shallow, cached by the pin) and links
it where the binary looks, because 149 tests read it and it is gitignored. A checkout that still lacks
it — a machine without network, a fresh clone — skips those tests with a line saying so rather than
panicking; the local gate on `cyc@elitedesk` always has it. A skip is a weaker gate than a pass.

`.github/workflows/port-validation.yml` holds the oracle replays, fuzzing and visual diffs; every job
is skipped until the repository variable `PORT_CI=on` is set.

The audit lints live in `plan-audit.md` and belong in `Cargo.toml`, so CI enforces them on every push
instead of relying on a remembered flag.

## Lints: where the rules actually live

- `clippy::all` and `clippy::pedantic` are `warn` workspace-wide and the gate runs `-D warnings`, so
  every pedantic lint that fires is an error.
- **`restriction` and `nursery` lints are off by default** — that is where most of the code-quality
  antipatterns hide (`as_conversions`, `wildcard_enum_match_arm`, `print_stdout`, `redundant_clone`).
  Enable them per name, never as a group: `restriction` wholesale is thousands of hits, most of them
  deliberate.
- Use `#[expect(lint, reason = "...")]` rather than `#[allow]`: an expectation that stops being
  needed fails `unfulfilled_lint_expectations` under `-D warnings`, so stale suppressions delete
  themselves.
- Some classes have no lint and never will — an authoritative global, a second source of truth,
  absence read as zero, clone cost, file size, TDD order. Those are enforced by the source ledgers in
  `architecture.rs`, by behaviour tests, or not at all; do not pretend a lint covers them.

## Working rules

- **Test first, one or two at a time.** Red, then the smallest green, then refactor, then the next
  test. A feature with no test that needs it does not get written.
- **The corpus is the red gate.** Behaviour is pinned against dumps from the reference, not against
  what the code looks like it should do.
- **Mutation-check every rule.** Break the rule deliberately and watch the test fail; a test that
  cannot fail proves nothing.
- **Counts prove non-vacuity.** A test that asserts on a corpus says how many cases it saw.
- **Architecture gates are tests too.** `crates/sim/tests/sim_suite/architecture.rs` builds a real
  world and checks the shape dynamically: the index matches the store in both directions, a drifted
  index is caught, a destroyed thing leaves no ghost, a thing is whatever components it carries, a
  query never sees what it did not ask for. Two source ledgers sit beside them: the global list may
  only shrink, and the simulation may hold no pointer or shared ownership.
- **Ask before any destructive git command.** `status`, `diff` and `log` need no permission;
  `commit`, `push`, `reset`, `rebase` and branch deletion do.
- **Never guess.** If a value is not in the source, the data or a dump, say so and get it.
