# Plan 0795: eess-py reads each file once, through the kernel's door

## Status

- **State:** Done — built 2026-12-18 on `eess-py-reads`, each piece its own commit, green before the
  next; closed in the same group. Before that: Ready — the design of [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md),
  decided 2026-12-18 ("build its four pieces", in the record's order, each piece its own commit,
  green before the next).
- **Priority:** High — a held handle hands out a stale project today
  ([bug 0796](../../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)): a file edited
  between two checks of one handle is not read again, and its finding is not given.
- **Effort:** Medium — four pieces of about an hour to two each.
- **Created:** 2026-12-18
- **Context:** [spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md),
  its lessons from [bug 0716](../../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md),
  [bug 0717](../../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md),
  [bug 0718](../../bugs/fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md),
  [bug 0720](../../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md) and
  [bug 0721](../../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md),
  and [plan 0686](../0686-eess-py-the-python-dialect-on-the-native-engine.md), whose branch it is built on.
- **This moves eess-ts code on the eess-py branch.** Piece 1 moves eess-ts's door (`disk.rs`) into the
  kernel and puts eess-ts on it. It is code `main` ships, so the merge of `eess-py` into `main`
  carries it. Nothing in eess-ts's behaviour changes: its suite, its recorded cases and its runs on
  ts-morph 27 and 28 are unchanged.

## Problem

One `eess check` of 13 import rules on a uv workspace of twenty members, 21 runs of pytest, opens
the project's 97 Python files 403 times. It lists 1,212 folders 6,130 times, makes 95,882 `stat` calls
and 605,424 `readlink`s ([spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md)).
eess-py reads the disk with no door: `std::fs` in six modules, and a new `Resolver` and `Modules` with
empty caches for each run of each rule. The kernel's marked walk reads round any door too.

`judge::Held` keeps four projects by what they were read with and hands one out with no check that a
file changed ([bug 0796](../../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)).
That repeats [bug 0720](../../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
which eess-ts closed with a recorded read and its fingerprint. The family's mechanism for both is
eess-ts's door, its recorder and fingerprint, the kernel's stamp and its `BoundedMap`.

## Piece 1 — the kernel's door, moved from eess-ts

`eess_kernel::door` takes eess-ts's `How`, `Asked`, `Recorder`, `Fingerprint`, the core of `Reading`
and the door's calls. eess-ts's `disk.rs` keeps its names (`Reading`, `Door`, `plain`, `Fingerprint`,
`Disk`) as thin wrappers over the kernel's, with only what is TypeScript's: oxc's `FileSystem`,
`is_module`, `types_only`, `source_text`. `native/clippy.toml` names `eess_kernel::door::plain` and
`eess_kernel::door::Reading::new`, and its comment says the list is both dialects'.

## Piece 2 — a listing with kinds, and the marked walk through a door

- `Door::list` answers a folder's entries with each entry's own kind (`d_type`), recorded as the
  listing alone. A non-link entry's kind cannot change without the listing changing: it changes only
  by the entry being removed and made again, which moves the folder's times. So a reader may answer
  an entry's kind from its folder's listing and ask the door again only for a link. This is the one
  new piece of the spike, an extension of the door for both dialects.
- `file_walk::walk_marked` takes what it lists through (a `Lister`: the kernel's door, or a dialect's
  read that keeps its listings). Its order, its reports and its error texts are unchanged.

## Piece 3 — eess-py's read through the door, one read per held project

- `eess_py_native::disk::Reading`: the kernel's `Reading` and the answers it keeps, for as long as
  the read is kept:
  - each folder's listing with kinds;
  - each path's kind;
  - each path's real path;
  - each file's bytes;
  - the facts of each source by path and Python version;
  - the resolver's parsed listing of each folder;
  - each `__init__`'s own-path reading.

  The read is passed to what reads (`project::load` and the project's walks, `Resolver`, which every
  `Modules` reaches it through, `bindings::always_binds`, the glob diagnosis), never reached by a
  global. `judge::Held` keeps each project with its read, as it kept the project alone before: one
  read for every rule and run judged on it.

- The crate denies `clippy::disallowed_methods` and `clippy::disallowed_types` outside tests
  (`lib.rs`), so every module of it reaches the disk through the read alone; the read's own module
  says why it makes a kernel read (`#[expect]`). A test keeps the `deny` and the list's entries.
- `Resolver` loses its disk caches to the read and keeps what depends on its roots. It is still made
  per run per rule ([spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md), finding 5).
- `Modules` takes a file's facts from the read, which parses each source once for every run and rule.
  (The project's own files are parsed once more there than in the `Project`: once per read, not per
  rule and run.)
- The read counts what reaches the disk (`Reading::asked`, `Held::asked`). The read-count test
  (`tests/reads_once.rs`) drives a workspace of three members, four runs and three rules through
  `rule_request_held` on one handle and fails when a path is asked of the disk twice. With the read
  keeping nothing, as today's code asked the disk at every call, it is red: 63 paths asked more than
  once, one folder listed 92 times and one path's kind asked 91 times. With the answers kept, each
  once.

## Piece 4 — the held read, checked and bounded

- `judge::Held` is a kernel `BoundedMap` of held reads (a project and its read), keyed by what a
  project is read with, weighted by `Reading::weight` (the bytes it holds, twice over for their facts,
  and the paths it asked), at most `HELD_AT_MOST` (256 MB) between requests. Each rule request asks
  `reading.fingerprint().holds()` once, taken at the check, for the read goes on as rules resolve; a
  read that fails it is replaced by a new read of the project. After each request the map is trimmed:
  over the bound, the earliest reads go, never the one the request read, and one let go is read again
  when asked, never answered stale. `Held::reads` counts the handle's reads of a project.
- `eess-seam`'s `judge` example takes `--kept`: one handle per working directory for the whole
  input. The random comparison asks every request twice more on it and fails where an answer differs
  from the fresh handle's.
- [Bug 0796](../../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md) is
  closed by this piece. Its tests, through `rule.check()` against a fresh `Project`, are red on
  today's engine for the edit, the rename and the edit within two seconds. The three others (a file
  made, removed, a link retargeted) are seen today, because today's resolvers read the disk afresh
  for each rule; with the check skipped in the new code, all six are red.

## Files changed

| piece | files                                                                                                                                                                             |
| ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | `native/crates/eess-kernel-native/src/door.rs` (new), `lib.rs`; `native/crates/eess-ts-native/src/disk.rs`; `native/clippy.toml`; `native/Cargo.toml` (a comment)                 |
| 2     | `native/crates/eess-kernel-native/src/door.rs`, `file_walk.rs`                                                                                                                    |
| 3     | `native/crates/eess-py-native/src/disk.rs` (new), `project.rs`, `resolve.rs`, `resolve/stars.rs`, `modules.rs`, `bindings.rs`, `judge.rs`, `lib.rs`, and the crate's tests        |
| 4     | `native/crates/eess-py-native/src/judge.rs`; `native/crates/eess-seam/examples/judge.rs`; `native/conformance/record/py/random_rules.py`, `wide_resolve.py`; `packages/py/tests/` |

## Test inventory

| piece | test                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1     | the kernel's `door` test; eess-ts's `disk` and `loading` tests and its whole suite, unchanged; the clippy list kept by eess-ts's test                                                                                                                                                                                                                                                                                                                                                                               |
| 2     | a kernel test per change that should alter what a listing says: an entry made, removed, made a folder in place of a file, a link retargeted; the marked walk's tests, unchanged                                                                                                                                                                                                                                                                                                                                     |
| 3     | the read-count test (red, then green); the `deny`-keeping test; the recorded rule, resolve and facts cases and `rule_laws`, unchanged; the random comparison; the trial's findings                                                                                                                                                                                                                                                                                                                                  |
| 4     | through `rule.check()` against a fresh `Project`'s answer (`packages/py/tests/test_held_reads.py`): a file edited, a file made at a probed path, a file removed, a folder renamed, a link in the project's folder retargeted (a test cannot change the interpreter's `site-packages`), an edit within two seconds; in Rust (`tests/reads_once.rs`, `judge.rs`): a bound lowered below two projects, a file edited between two asks of a kept read, a held read that grows; the random comparison with a kept handle |

## Limits

- **A file changed while a rule is judged.** The held read is checked once, before each rule request.
  eess-py's read goes on as the rule asks (resolution is lazy), so a file changed during the rule may
  be answered as it was for paths asked before the change and as it is for paths first asked after. The
  next rule's check sees every such change: each path is stamped before it is read, so its stamp is
  never newer than what was read. A rule reads a snapshot no older than its own start, possibly mixed
  for changes made during it.
- **The host's roots and environment.** The roots and runs eess-py derives in Python, and the
  interpreter's environment, were kept by the `Project` until `clear()` when this plan closed; only the
  engine's read was checked. Since [bug 0797](../../bugs/fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)
  the host names what it derived them from to the engine, which checks it with the rest before each rule.
- **What a listing can say.** An entry's kind is answered from its folder's listing only where the
  folder can be searched and the name matches an entry exactly; a name that only its letter case tells
  from an entry, a name that is not ASCII, and every entry of a folder that can be listed but not
  searched are asked of the door (`stat`), as the file system answers them (the reviews of #396, F4
  and B1).

## Out of scope

- The judging time per run ([spike 0786](../../spikes/0786-how-eess-py-reads-each-file-once-through-the-familys-door.md), finding 4): the four `modules_named` rules of the trial,
  about 5 ms per run each. A spike of its own.
- The host's collection walk, which lists each folder of the project once for each run that collects
  it ([bug 0797](../../bugs/fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)).
- `python_files_in`'s budget ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)), and
  [bug 0739](../../bugs/0739-the-marked-walk-passes-over-an-entry-it-cannot-read.md): the walk through
  the door passes over what it passed over before.

## Progress

- [x] Piece 1 — the kernel's door, moved from eess-ts (a14b5257)
- [x] Piece 2 — a listing with kinds, and the marked walk through a door (9e009954)
- [x] Piece 3 — eess-py's read through the door, one read per held project (eee896d8)
- [x] Piece 4 — the held read, checked and bounded (658cc46c); closes [bug 0796](../../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)
