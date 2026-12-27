# [Spike 0786](./0786-how-eess-py-reads-each-file-once-through-the-familys-door.md): how eess-py reads each file once, through the family's door

Run 2026-12-18, time-boxed to two hours (it used about 40 minutes of wall clock), on `eess-py` at ab9407d1. The question: what design makes one
`eess check` (one engine handle) read each project file once, list each folder once and stat each path a
bounded number of times, shared by every rule and every run of pytest, and still right when files change
between two checks of a held handle (pytest's `.check()` in one process, `--watch` later)? The owner's
instruction bounds the answer: no new, parallel cache. eess-py takes the mechanism the family already has
for this (the kernel's stamp, eess-ts's door and kept read, the kernel's bounded map), and any piece that is
not taken from it is named with the reason. Nothing that ships was built. The prototype lived in this
spike's own worktree and is not committed.

## What the family already paid for

The records that closed a read reused after a change, or read too often. Each is a rule eess-py's read
must keep:

1. **One door to the disk, kept by the lint.** Every listing, `stat`, probe and open of a read goes
   through one recording door. The read's modules deny `std::fs` and `Path`'s disk calls by clippy's
   `disallowed-methods` (`native/clippy.toml`). A test keeps each module's `deny` and each entry of the
   list. A deliberate way round the door says why in an `#[expect]`.
   ([bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md),
   [spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md))
2. **Record absences as well as hits.** A file created at a probed path changes the answer, so each miss
   is part of the fingerprint. A folder asked only what it is gets its kind, inode and device. A listed
   folder is stamped whole.
   ([bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md))
3. **One stamp, the kernel's.** `eess_kernel::stamp::Stamp`: kind, length, both times, inode, device.
   Length and time alone miss an edit of the same length with its time put back.
   ([bug 0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md),
   [bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md))
4. **The racily-clean rule.** A path changed less than two seconds before the read began is not trusted,
   and the read is not kept. Two parts of one read that stamped one path differently leave the read
   unkept.
   ([bug 0712](../bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md),
   [bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md))
5. **A kept read is handed out only while it holds, checked once per rule.** That covers every read
   kept across requests (per link, preset, check run or handle), not only the shared registry. A check
   per element was measured too dear; a check per rule is the price.
   ([bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
   [bug 0705](../bugs/fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md))
6. **No disk cache outlives its read.** A resolver's caches and "is this a module" answers live in the
   read, or outside any read they are kept by the file's stamp. A process-wide cache keyed by path alone
   is a stale read.
   ([bug 0721](../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md))
7. **An answer about a held file comes from the read, never from the disk at call time.** A host view
   is tied to the read it came from, named by content.
   ([bug 0722](../bugs/fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md),
   [bug 0727](../bugs/fixed/0727-getexporteddeclarations-maps-the-disks-exports-onto-an-old-view.md),
   [spike 0726](./0726-how-a-host-view-is-tied-to-the-read-it-came-from.md))
8. **Every keep is bounded by weight, through the kernel's `BoundedMap`.** No hand-rolled map with
   `Arrivals`. ([bug 0718](../bugs/fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md))
9. **A call repeated outside a rule must not pay a judgement each time.** Keep answers by every input
   the engine reads.
   ([bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md))
10. **Measure the read before designing its fingerprint, and keep a fresh process as the oracle.** A
    fingerprint of the listed files alone went stale after a build: cheaper is not complete.
    ([spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md))
11. **An answer kept before it settled is a false green, and turns on which read was asked first.**
    The law: each thing asked alone answers as among all.
    ([spike 0759](./0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md), [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 93)

## Method

- **Paths.** At ab9407d1:
  - the kernel's `stamp.rs`, `held.rs`, `bounded.rs`, `file_walk.rs`, `session.rs`;
  - eess-ts's `disk.rs`, `loading.rs` (`Holding`, the shared registry), `elements_only.rs` (`ViewedRead`, the reads a handle keeps for views), and how `project.rs` and `judging.rs` take the door;
  - eess-md's `cmd/loaded.rs` (parses kept by text hash in a `BoundedMap`) and `resolve.rs` (a file outside the corpus kept by its stamp);
  - eess-py's `project.rs`, `resolve.rs`, `modules.rs`, `judge.rs` (`Held`, `loaded`), `bindings.rs`;
  - `eess-seam`'s `py.rs`, and `packages/py/src/eess_py/_runtime.py`.
- **The trial.** A uv workspace of twenty members with the preview wheels, its 13 import rules
  (`eess check tools/eess/arch_rules.py`) and its 26 (both rule files), 21 runs of pytest
  (`runs="members"`). Traced with `strace -f`; a Python file's opens, a folder's opens as a directory,
  the `stat` family (`statx`, `stat`, `lstat`, `newfstatat`) and `readlink` counted per path.
- **Builds.** The extension built from ab9407d1 (`baseline`) and with the prototype (`prototype`), both
  `--profile binding` with thin LTO (the preview wheel is fat LTO). Loaded in front of the trial's own
  by `PYTHONPATH`, with the worktree's `eess_py`. The baseline build gives the preview wheel's findings
  exactly.
- **Timing.** Five rounds, alternating: preview wheel, baseline, prototype, prototype with the check
  off. Wall clock of the whole command. The import-linter reference, 0.38 s, is the trial's own
  measurement: the workspace runs import-linter from a generated configuration this spike did not
  rebuild.
- **The prototype**, in steps, each measured:
  1. eess-ts's `Recorder`, `Asked`, `How` and the door, copied into the kernel as `door.rs` with nothing
     of TypeScript's in it.
  2. eess-py's disk calls (`canonicalize`, `read_dir`, `metadata`, `is_file`, `is_dir`, `read`) and the
     kernel's marked walk routed through one read per held project. Its answers are kept in the read,
     as eess-ts's `Reading` keeps its resolver and its `is_module` answers.
  3. `judge::Held` keeps that read beside the project and hands both out only while
     `Recorder::holds()`, once per rule request.
  4. A file's facts kept in the read, by path and Python version.
  5. The resolver's parsed listing kept in the read.
  6. An entry's kind answered from its folder's listing (`d_type`), a link alone asked again.

  The read reached the code through a thread-local set for the request: a shortcut of the prototype's.

- **Answers.** The trial's 13 and 26 rules (JSON findings and summary, compared whole). `cargo test -p
eess-py-native`: the recorded rule, resolve, parse and facts cases, `rule_laws`, `chains`. The random
  comparison (`conformance/record/py/random_rules.py`, seed 777, 20 projects).
- **The red test.** A fixture workspace of three members, `runs="members"`, three rules, driven by
  `rule.violations()` from Python. Every folder is watched with inotify for `IN_OPEN`, so the test counts
  today's engine, which has no door to count through. It then edits one file, waits 2.2 s, and judges
  again on the same handle.

## Measured

### Today (the trial, 13 rules, one `eess check`)

| what                                  | count                                                                     |
| ------------------------------------- | ------------------------------------------------------------------------- |
| Python files opened                   | 769 opens of 134 files; 403 of the project's 97                           |
| the most-read file                    | one package's `__init__.py`, 105 times                                    |
| folders listed                        | 6,130 listings of 1,212 folders; one installed package's folder 201 times |
| `stat` family                         | 95,882 on 3,637 paths; the relative `__init__.py` 3,496                   |
| `readlink` (by `realpath`)            | **605,424** on 1,289 paths: `/var` alone 75,941                           |
| wall clock (preview wheel / baseline) | 1.15–1.27 s / 1.19–1.28 s                                                 |

Before this spike, nobody had counted the `readlink`s. Each `std::fs::canonicalize` is a `realpath`, which
reads every part of the path. eess-py calls it for every file and folder of the project in each of the 21
runs' `Modules::new`, for each rule (`modules.rs`), and for every path entry in each of the 21 resolvers.

### Where the reads come from (the code)

- **A resolver per run per rule.** `judge::loaded` makes a new `Resolver` for each run, for each rule
  request. Its caches (`listings`, `files`, `own_paths`, `owners`, `found`) start empty: 21 × 13 = 273
  resolvers, each listing what the last listed.
- **`Modules` per run per rule** re-reads and re-parses each module whose names a rule asks of
  (`facts_at`, `any_facts_at`). It does this for the project's own files too, which the held `Project`
  already parsed. These, with each resolver's own reading of a package's `__init__` (`path_use_of`,
  per resolver), are what read that `__init__.py` 105 times, by the code. Both are read once when
  they ask the read (below).
- **The three walks** of the audit's item 16 list the same folders, each on its own: the resolver's
  `read_listing`, `holds_python` (a folder's Python, through links) and `python_files_in` (a left-out
  folder's count). So do the kernel's `walk_marked` for `python_files_not_kept` and `importable_stems`,
  which `Modules` runs once per run per rule. Only the project's own walk runs once per handle (`Held`).
- **No door.** eess-py calls `std::fs` directly in `project.rs`, `resolve.rs`, `resolve/stars.rs`,
  `modules.rs`, `bindings.rs` and `judge.rs`. The kernel's `walk_marked` does too.
- **`Held` keeps four projects by what they were read with, and checks nothing** (its comment: "a handle
  is a run's, over files that do not change meanwhile"). `Project.clear()` is the only way to see a change.

### The prototype, step by step (the trial, 13 rules)

| step                                    | `.py` opens (project's) | listings (folders) | `stat` family (paths) | `readlink` | wall clock  |
| --------------------------------------- | ----------------------- | ------------------ | --------------------- | ---------- | ----------- |
| baseline                                | 769 (403 of 97)         | 6,130 (1,212)      | 95,882 (3,637)        | 605,424    | 1.19–1.28 s |
| 1–3: one read, held and checked         | 136 (97 of 97)          | 2,916 (1,164)      | 153,125 (10,478)      | 8,722      | 1.11–1.17 s |
| + the walk through the read             | 136 (97 of 97)          | 1,333 (1,164)      | 149,477 (10,478)      | 8,722      | —           |
| + facts and parsed listings in the read | 136 (97 of 97)          | 1,346 (1,177)      | 151,336 (10,608)      | 8,722      | 1.06–1.14 s |
| the same, the check off                 | 136 (97 of 97)          | 1,346 (1,177)      | 19,640 (10,608)       | 8,722      | 0.95–1.03 s |
| + kinds from the listing                | 136 (97 of 97)          | 1,346 (1,177)      | 40,599 (3,548)        | 8,722      | 0.96–0.99 s |

The last row's times were taken by CPU (user and system) as well as wall clock, because other work
loaded the machine (load average 8 to 10 on 12 cores) while it was measured. In the three quiet rounds,
the baseline used 1.14–1.17 s of CPU, the prototype 0.95–0.98 s, and the prototype with the check off
0.93–0.98 s. Wall clock was the same within 0.02 s. Two later rounds under load (1.5 to 4.3 s for every
build) are not used.

The opens and listings above count the interpreter's own too: its imports, and its importer's listings
of the venv. The engine's door, counted by the prototype, read 99 files and listed 952 folders in the
first request, and none in the twelve after. The rest is the interpreter's.

### Where the time goes after the reads

The engine's own timing of each rule request, prototype, 13 rules, 21 runs:

| part of a request                                         | each rule                                                | all 13           |
| --------------------------------------------------------- | -------------------------------------------------------- | ---------------- |
| the held project handed out, the check, 21 resolvers made | 11–13 ms (60 ms first); 5 ms with kinds from the listing | ~0.20 s; ~0.12 s |
| 21 `Modules` made                                         | 10–12 ms                                                 | ~0.14 s          |
| judged: nine rules of files                               | 7–20 ms                                                  | ~0.09 s          |
| judged: the four rules of `modules_named`                 | 83–145 ms                                                | ~0.47 s          |

Within those four, `evaluate` is 98 to 140 ms, about 5 ms per run. Resolver searches are 292 to 814 per
rule, and the read is not touched after the first request (0 reads, 0 listings). So the remaining time
is judging, which grows with the number of runs: the same names asked in each of 21 runs. The trial
measured 0.44 s for the same rules as one run. No design of the reads closes that gap.

### The answers

- The trial: 13 rules, 3 findings; 26 rules, 46 findings. The same findings and the same summary, the
  baseline build, the preview wheel and the prototype at every step.
- `cargo test -p eess-py-native` on the prototype: every target green (52, 13, 7, 7, 6, 6, 5, 3, 2, 2,
  1 tests), 2 min 27 s with the build.
- The random comparison, seed 777, 20 projects, on the prototype with kinds from the listing: 0 differ.
  That covers 100 rules of calls and reads, 140 of handlers, variables and comments, and 120 import
  rules, 66 of them asked of their runs of pytest in one request, in 106 s. It noted that 20 projects
  say too little of the imports Python ran; its default of 80 is the build's. The crate's tests above
  ran on the same code.

### The red test

`test_reads_once.py`: three members, `runs="members"` (four runs), three rules, one handle.

| build     | `.py` files opened                                | folders listed (inotify, the host's included)                       | a file edited between two checks                      | a file made in a listed folder |
| --------- | ------------------------------------------------- | ------------------------------------------------------------------- | ----------------------------------------------------- | ------------------------------ |
| today     | 15 opens of 12: each member's `__init__.py` twice | 56 listings of 14 folders, up to 6 of one (`alpha/src`)             | **not seen**: the edit made a finding, none was given | **not seen**                   |
| prototype | 12 of 12                                          | 41 of 14: the host's 2 of each, the engine's 1 (`strace` by thread) | seen: read again, the finding given                   | seen                           |

The file made in a listed folder (`gamma/extra.py` importing `alpha`) is told only by the listing's
stamp, since kinds are answered from listings.

The inotify count of folders stays red on the prototype, for a reason outside the engine. The Python
host's emulation of pytest's collection (`_roots.py`, `_collected`) lists every folder once for the
project's run and once for the member's, once per handle. `strace` by thread shows the engine's thread
listing each of the fixture's 14 folders once per read.

## Findings

1. **Reading once is reached with the family's mechanism, unchanged in substance.** eess-ts's
   recorder, its door and its kept read, with eess-py's existing caches moved from the resolver into the
   read, take the trial from 769 opens to 136 (each project file once) and from 605,424 `readlink`s to
   8,722. Listings go from 6,130 to about one per folder.
2. **The held read is stale today** (the audit's item 1, reproduced). A file edited between two checks
   of one handle is not read again, and its finding is not given: red through `rule.violations()`. The
   fingerprint check makes it green.
3. **The check is the cost of correctness, and it is mostly kinds.** Once per rule, it re-stats every
   path the read touched: about 11,000 on the trial ((151,336 − 19,640) / 12), about 0.1 s of the
   run. Most are the kinds of every entry of every listed folder (all of `site-packages`). A non-link
   entry's kind cannot change without its folder's listing changing. A kind changes only by the entry
   being removed and made again, which moves the folder's times. So the listing's stamp covers it. This
   is eess-ts's own reasoning in `Asked::seen` (a folder asked only what it is is stamped without its
   times), carried one step further. With it, the check is about 2,500 `stat`s per rule
   ((40,599 − 10,819) / 12). Handing out the held project falls from 11–13 ms to 5 ms per rule. The
   run's CPU with and without the check is within noise (0.95–0.98 s against 0.93–0.98 s).
4. **The time is not in the reads.** Reading once saves about 15% of the run (1.14–1.17 s of CPU to
   0.95–0.98 s, the check included). The rest is judging the four `modules_named` rules in each of 21
   runs. The target of 0.38 s is not reachable by the reads; that is a separate question.
5. **Keeping resolvers across rules is not needed for reading once.** The audit's item 1 proposes "one
   resolver per project rather than per rule" and says it is "likely most of the 105 opens". The
   measurement disagrees on the cause. The 105 opens come from `Modules` re-reading facts and from each
   resolver's own `__init__` reads. Both go once they come from the read, with resolvers still made per
   rule. Resolver searches are a few hundred per rule. Whether keeping resolvers (or `Modules`) saves
   judging time is part of finding 4's question.
6. **What can be shared between runs, and what cannot.** Everything the disk alone decides is the
   same whatever the roots, so it is shared by every run and rule of a read: a folder's entries and
   their kinds, a path's real path, a file's text, a file's facts (text and Python version), an
   `__init__`'s own-path reading (text and version), the walk. A resolver's answers depend on its
   entries (the roots in order, then `sys.path`): `found` and `path_uses` by name and `Order`, `owners`
   by the longest entry holding a path, `questions` by which roots hold a name. They may be shared only
   by requests with the same entries in the same order, never across runs. A kept answer carries the
   order questions that turned on while it was made (`turning_on`), which [spike 0759](./0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md)'s law asks of it.
   The prototype's findings were the same with the read shared by all 21 runs.
7. **The audit's other claims hold.** Checked against the code: `Held` bounds by count (four), not by
   weight. `judge.rs` makes the resolver per rule. `python_files_in` counts a left-out folder with no
   budget, once per project read. The three walks and the kernel's walk read the same folders. The
   audit cites eess-ts's `Recorder` and `Fingerprint` at the lines they are on. One addition the audit
   does not make: the kernel's `walk_marked` reads round any door too, so it must take one.

## Recommended

**Put eess-py's reads on eess-ts's door, moved into the kernel, and keep each held project with its
read as eess-ts keeps a read: handed out only while it holds, checked once per rule, bounded by
weight.**

### What moves into the kernel (one owner for both dialects)

- **`eess_kernel::door`**, from eess-ts's `disk.rs`: `How`, `Asked` (with `seen` and `timed`),
  `Recorder`, the recorded and the plain way to the disk (`Through`), `Fingerprint` (`holds`, `len`,
  `bytes`) and the core of `Reading` (`new`, `door`, `fingerprint`). Moved, not copied. eess-ts's
  `disk.rs` keeps only what is TypeScript's: `Disk` (oxc's `FileSystem`), `is_module` with its
  plain-door map, `types_only`, `source_text`. Its `Reading` becomes the kernel's core plus those two
  maps.
- **The lint, once.** `native/clippy.toml`'s entries for the door's own escapes
  (`eess_ts_native::disk::plain`, `Reading::new`) name the kernel's paths. eess-ts's TypeScript-only
  entries stay; they cannot touch eess-py. The test that keeps each module's `deny` reads eess-py's read
  modules too.
- **The marked walk takes a door** (`file_walk::walk_marked`, with the plain door for a caller that
  keeps nothing, eess-crossvalidate's). Today it calls `std::fs::read_dir` and `metadata` directly.
- **One extension, for both:** the door's listing answers each entry's own kind (`d_type`), recorded as
  the listing alone, and an entry's kind asked of a folder the read listed is answered from it, a link
  asked again (finding 3). eess-ts lists through oxc, which stats each entry; it can take this
  unchanged, or leave it.

### What it replaces in eess-py

- **`eess_py_native::disk`**: eess-py's read, the kernel's `Reading` plus the answers it keeps:
  - listings with kinds;
  - real paths;
  - texts;
  - the facts of an installed file, by path and version;
  - the resolver's parsed `Listing`;
  - an `__init__`'s own-path reading.

  This is the shape of eess-ts's `Reading` with its `modules` and `types_only`. The door is passed as a
  parameter, as eess-ts passes `door: Door`, not through the prototype's thread-local. eess-py's read
  modules (`project.rs`, `resolve.rs` and its parts, `modules.rs`, `bindings.rs`, and `judge.rs`'s
  `loaded`) carry the `deny` line eess-ts's read modules carry.

- **`Resolver`** loses `listings`, `files` and `own_paths` (now the read's) and keeps what depends on
  its entries (`found`, `questions`, `owners`, `path_uses`). It is made per run per rule, as today,
  over the shared read (finding 5).
- **`Modules`**: `facts_at` takes a project file's facts from the held `Project` and an installed
  file's from the read. `Modules::new`'s real paths, `holds_python`, `python_files_in`,
  `importable_stems` and `python_files_not_kept` all ask the read, so each folder is listed once
  whichever of them asks first.
- **`judge::Held`** becomes a kernel `BoundedMap<HeldRead>`, keyed by `HeldKey`'s text, weighted by
  the facts' and texts' bytes plus the fingerprint's `bytes()`, and trimmed after each request. A
  `HeldRead` is the `Project` and its read. Each rule request asks `read.fingerprint().holds()` once,
  and a read that fails it is replaced by a new read of the project. The fingerprint is taken at each
  check, not once at the end of the load as eess-ts's `Holding` takes it. eess-py's read goes on after
  its first request, because resolution is lazy. Every path recorded since must be checked too.
- **`Project.clear()`** stays, as eess-ts's `clearRegisteredCaches` does, and is no longer needed to
  see a change.

### How each lesson is met

| lesson                                      | how                                                                                                                                                                                                                                                        |
| ------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. one door, kept by the lint               | the kernel's door; eess-py's read modules deny `std::fs`; the keeping test reads them                                                                                                                                                                      |
| 2. absences recorded                        | the door records each probe's absence; a listing's stamp covers the names it does not hold                                                                                                                                                                 |
| 3. one stamp                                | the kernel's `Stamp`, through the door; eess-py makes none                                                                                                                                                                                                 |
| 4. racily clean                             | the moved `Fingerprint` (a read begun within 2 s of a change is not kept; a torn read is not kept)                                                                                                                                                         |
| 5. checked once per rule                    | `read.fingerprint().holds()` at each rule request                                                                                                                                                                                                          |
| 6. no cache outlives its read               | every kept answer lives in the read; none is the process's                                                                                                                                                                                                 |
| 7. a held file's answers from the read      | `Modules` takes facts from the `Project` or the read, never from the disk at judging time. eess-py hands no views to a host yet; when callbacks come (task 58), [spike 0726](./0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)'s read id applies |
| 8. bounded by weight                        | the kernel's `BoundedMap`, weighted                                                                                                                                                                                                                        |
| 9. no judgement paid per call               | not met here: finding 4's question                                                                                                                                                                                                                         |
| 10. measure, a fresh process the oracle     | the build's tests compare a held handle's answer after each change with a fresh handle's                                                                                                                                                                   |
| 11. no answer turns on what was asked first | resolver answers kept only per exact entries, each with its turned-on questions; the random comparison's laws                                                                                                                                              |

### New pieces, not taken from the family

1. **An entry's kind answered from its folder's listing.** eess-ts has no need of it, because oxc stats
   each entry it resolves. For eess-py, whose resolver reads whole folders as importlib's `FileFinder`
   does, it is what makes the once-per-rule check affordable (finding 3). It is an extension of the
   kernel's door, for both dialects. It uses the reasoning eess-ts's `Asked::seen` already holds.

Nothing else is new. The kept answers live in the read, as eess-ts's do. The live record is checked
through `Reading::fingerprint()`, which already exists: eess-py's read goes on after its first request,
because resolution is lazy, so its fingerprint is taken at each check rather than once at the end of
the load.

### The build, in pieces, each with its proof

1. **The kernel's door, moved from eess-ts.** `door.rs` into the kernel; eess-ts on it;
   `clippy.toml` renamed. **Proof:** nothing changes in eess-ts. Its disk and loading tests
   ([bug 0716](../bugs/fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md),
   [bug 0717](../bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md),
   [bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md),
   [bug 0721](../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)) and its recorded cases pass as they are, and the deny-keeping test passes.
2. **The listing with kinds, and the marked walk through a door.** **Proof:** a kernel test per kind
   (file, folder, link followed, absence covered by the listing's stamp). Each answer changes after the
   change that should change it: an entry removed and made a folder, a link retargeted, a file made in
   a listed folder. The kernel's walk tests and eess-crossvalidate's cases unchanged.
3. **eess-py's read through the door, per request.** `eess_py_native::disk`, the `deny`s, the caches
   moved out of the resolver, `Modules` on the read. **Proof:**
   - the read-count test through the door's own counter, red on today's code: each file read once and
     each folder listed once in one request of several members, runs and rules;
   - the recorded rule, resolve and facts cases and `rule_laws`, unchanged;
   - the random comparison on a fixed seed and a fresh one;
   - the trial's 13 and 26 rules, the same findings;
   - the trial traced: opens, listings, `stat`s and `readlink`s.
4. **The held read, checked and bounded.** `Held` as a `BoundedMap` of held reads. **Proof:** red first
   through `rule.check()` from Python, each answer compared with a fresh handle's:
   - a file edited between two checks (today's red, above);
   - a file made at a probed path (an `__init__.py` that makes a namespace package regular);
   - a file removed;
   - a folder renamed;
   - a link retargeted inside `site-packages`;
   - an edit within two seconds of the read (read again, never kept);
   - a bound lowered to one project, which reads again and answers the same.

   The random comparison asks every project's rules twice on one handle, through a mode of
   `eess-seam`'s `judge` example that keeps a handle per project, and compares with the fresh handle's
   answers. The trial is traced and timed again.

Pieces 1 and 2 change no behaviour. Piece 3 is reading once. Piece 4 is the correctness that today
lacks (finding 2), and could be built first, alone, if a stale held read is judged urgent.

### Kept apart, for other records

- **The judging time per run** (finding 4): a spike of its own. It would ask whether answers that do not
  depend on the run (a name's places, whether a name is the standard library's) can be kept by what they
  depend on, and what the 21 runs of `modules_named` repeat. It would also say whether keeping
  resolvers or `Modules` across rules is part of the answer. That needs `Resolver` to be `Send` (it
  holds `Rc` and `RefCell` today).
- **The host's collection walk** (`_roots.py`), which lists each folder of the project once per run
  that collects it, once per handle: outside the engine's door. It is the host's half of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) and
  is not in this design.
- **`python_files_in`'s budget** (the audit's item 8, [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)): through the read it lists each folder
  once, but nothing bounds how many.
- **[Bug 0739](../bugs/0739-the-marked-walk-passes-over-an-entry-it-cannot-read.md)**: an entry whose
  kind cannot be read is passed over. Moving the walk onto the door keeps that as it is; the door's
  listing with kinds is where it would be fixed.

## Not measured

- The trial's 26 rules under `pytest` (one process, `rules_of`) on the prototype's held read: they were
  compared through `eess check`, which keeps one handle for both rule files.
- A larger environment. The check's cost grows with the paths a read touched; with kinds answered from
  listings, it grows with the folders and files read, not with what `site-packages` holds.
- The fingerprint's weight against the bound (a `BoundedMap` weight). [Spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md) measured 0.51 MB per
  774 files for eess-ts.
- Fat LTO. The preview wheel's times and the baseline build's are within each other's spread.
- Off Linux. The stamp off Unix is kind, length and time alone (lesson 3's limit).
