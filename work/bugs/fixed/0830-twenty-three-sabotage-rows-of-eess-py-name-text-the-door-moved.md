# Bug 0830: twenty-three sabotage rows of eess-py name text the door moved, and nothing checks a row finds its text

## Status

- **State:** Fixed — 2026-12-19, on `eess-py-host-door`.
- **Severity:** Medium — a false green in the guard itself: a row that finds its text no time breaks nothing, so it
  guards nothing, and no run of CI would say so. No verdict of eess-py's is wrong.
- **Origin:** self-found · the flakes agent, on `eess-py` at `5d367475`, after
  [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) merged (pull request
  #396)
- **Reported:** 2026-12-19

## Symptom

Each row of `native/crates/eess-py-native/tests/sabotage.py` replaces one text that must be in its file exactly once.
On `eess-py` at `5d367475`, 28 of its 824 rows found their text there no time at all:

- five of `src/judge.rs`, left by the change that names a finding's file absolutely (pull request #393), whose fix
  (`94bc0ed1`, on `eess-py-flakes`, with its own record there) had not reached `eess-py`;
- twenty-three left by [plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s move of eess-py's disk reads into the kernel's door: the walk's three rows in
  the kernel's `file_walk.rs` ("walk: a folder it cannot read passed over", "walk: a folder left out walked", "walk: a
  link to a folder followed"), "a link not followed" in `resolve.rs`, eight rows of `project.rs`'s rule and left-out
  counts, the identity, settled, binds and cycles rows of `modules.rs` and `project.rs`, "targets: a glob that names no
  file passed over" in `imports.rs`, and two runs rows of `judge.rs`.

## Reproduction

Count each row's text in its file, as the matrix does before it runs a row (`sabotage.py --check` since this fix).

## Root cause

[Plan 0795](../../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) rewrote each line these rows name: every disk call now asks the project's read (`reading.is_file`,
`reading.real_path`, `walk_marked(reading, …)`), the walk lists through a `Lister`, and a link's kind is asked in
`disk.rs`. The rows still named the lines as they were. Nothing checks that a row finds its text: the matrix runs by
hand, and stops on such a row only when that row is asked for.

## Fix

- Each of the 23 rows names the code that does its job now: the same break, at the line that does it. "a link not
  followed" names `disk.rs`, where a kind is now asked of the door (`symlink_metadata` for `metadata`); the walk's
  three rows name the kernel's `file_walk.rs` lines as they are, still run by the kernel's `file_walk` tests.
- The five rows of `judge.rs` are taken as `94bc0ed1` wrote them (its row edits alone, not its record), so the matrix applies
  whole here; the same change merges cleanly when `eess-py-flakes` lands.
- The cause: `sabotage.py --check` runs nothing, and says whether every row finds its text exactly once in its file in
  the checkout; CI runs it on every pull request (`sabotage-rows` in `.github/workflows/ci.yml`). The matrix's own check
  before a run now names every row that does not apply, not the first alone.

## Verification

- `sabotage.py --check`: 824 rows, each finds its text once; with one row made dead ("runs: a run of no folder read"
  naming `if !run.folder.is_dir() {`), red: "1 of 824 rows of the sabotage matrix find their text other than once".
- RED_RESULT
