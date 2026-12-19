# Bug 0830: thirty sabotage rows of eess-py name text that moved, and nothing checks a row finds its text

## Status

- **State:** Fixed — 2026-12-19, on `eess-py-host-door`.
- **Severity:** Medium — a false green in the guard itself: a row that finds its text no time breaks nothing, so it
  guards nothing, and no run of CI would say so. No verdict of eess-py's is wrong.
- **Origin:** self-found · the flakes agent, on `eess-py` at `5d367475` (23 rows), and again at `df6b2909` after
  pull request #397 merged, after
  [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) merged (pull request
  #396)
- **Reported:** 2026-12-19

## Symptom

Each row of `native/crates/eess-py-native/tests/sabotage.py` replaces one text that must be in its file exactly once.
On `eess-py` at `df6b2909`, 30 of its 831 rows find their text there no time at all:

- five of `src/judge.rs`, left by the change that names a finding's file absolutely (pull request #393), whose fix
  (`94bc0ed1`, on `eess-py-flakes`, with its own record there) had not reached `eess-py`;
- twenty-three left by [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s move of eess-py's disk reads into the kernel's door: the walk's three rows in
  the kernel's `file_walk.rs` ("walk: a folder it cannot read passed over", "walk: a folder left out walked", "walk: a
  link to a folder followed"), "a link not followed" in `resolve.rs`, eight rows of `project.rs`'s rule and left-out
  counts, the identity, settled, binds and cycles rows of `modules.rs` and `project.rs`, "targets: a glob that names no
  file passed over" in `imports.rs`, and two runs rows of `judge.rs`;
- two left by pull request #397 (the runs a handle keeps), which made a run's choice of files a lookup by place
  and the cycles' places shared: "runs: a file judged in its own run alone" in `judge.rs` and "cycles: a root that is
  not given is not looked for" in `cycles.rs`; it also rewrote the line "runs: every run judges every file" names, one
  of the five above.

## Reproduction

Count each row's text in its file, as the matrix does before it runs a row (`sabotage.py --check` since this fix).

## Root cause

[Plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) rewrote each line these rows name: every disk call now asks the project's read (`reading.is_file`,
`reading.real_path`, `walk_marked(reading, …)`), the walk lists through a `Lister`, and a link's kind is asked in
`disk.rs`; pull request #397 rewrote two more, and one of the five. The rows still named the lines as they were, and
each pull request's own sabotage run asked only for its own rows. Nothing checks that a row finds its text: the matrix runs by
hand, and stops on such a row only when that row is asked for.

## Fix

- Each of the 25 rows names the code that does its job now: the same break, at the line that does it. "a link not
  followed" names `disk.rs`, where a kind is now asked of the door (`symlink_metadata` for `metadata`); the walk's
  three rows name the kernel's `file_walk.rs` lines as they are, still run by the kernel's `file_walk` tests.
- Four of the five rows of `judge.rs` are taken as `94bc0ed1` wrote them (its row edits alone, not its record), and
  the fifth ("runs: every run judges every file") names the run's filter as #397 left it; `eess-py-flakes` meets the
  same lines when it merges, and keeps whichever text the file still holds.
- The cause: `sabotage.py --check` runs nothing, and says whether every row finds its text exactly once in its file in
  the checkout; CI runs it on every pull request, as a step of the `test` job in `.github/workflows/ci.yml`, which merges need (first a
  job of its own, which they did not: the enforcement review of #399, its I3). Since that review it also refuses a
  matrix under its floor of rows, a row that changes nothing, and a `dead_rows` that cannot report one, each shown red. The matrix's own check
  before a run now names every row that does not apply, not the first alone.

## Verification

- `sabotage.py --check`: 831 rows, each finds its text once; with one row made dead ("runs: a run of no folder read"
  naming `if !run.folder.is_dir() {`), red, exit 1: "1 of 831 rows of the sabotage matrix find their text other than
  once". It runs in well under a second and builds nothing.
- The thirty rows, run alone on the tree merged with `df6b2909` (`sabotage.py` with their names, which also picks "runs: a
  file judged in its own run alone, the law"): baseline green (289 s), then 31 of 31 rows red, 65 minutes in all at
  `nice -n 15` with two build jobs, on a machine shared with other runs. Each names the test that holds it: the walk's
  three rows by eess-py's `judge::tests` and `project::tests` over the kernel's walk, "a link not followed" by
  `disk::tests::a_listed_folders_entries_are_answered_from_the_listing`, the runs rows by `judge::tests`, and the
  identity, binds and cycles rows by `the_verdicts_written_by_hand_hold`.
