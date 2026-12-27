# [Spike 0800](./0800-how-eess-py-judges-a-workspaces-runs-without-repeating-work.md): how eess-py judges a workspace's runs without repeating work

Run 2026-12-18, time-boxed to two hours (it used about 40 minutes of wall clock), on `eess-py-runs-spike`, cut from
`eess-py-reads` at fb94bcdb (the pull request of [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md), under review). The question: on a uv workspace of
twenty members, one `eess check` of 13 import rules took about 0.95 s of CPU after that plan (0.72 to 0.82 s
here, on the preview wheel at fb94bcdb), against 0.38 s of wall clock (0.50 s of CPU) for the workspace's own
import check ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s performance row, under task 97, which left it for task 42). What
is left is judging: each rule is judged in each of the workspace's 21 runs of pytest (`runs="members"`), and
each rule request builds every run's resolver and modules anew. What design judges the runs without repeating
work, with the answers unchanged? The owner's instruction bounds the answer: take what the family already does
to share judging work and keep it correct; name anything new and why the family's way could not do it. Nothing
that ships was built. The prototype is a patch outside the repository and is not committed.

**Recommended: keep each run's resolver and modules in the held read, beside the project, keyed by
everything they were built from (the environment, every run with its roots in order, the Python version), and
hand them to every later rule of the handle while the read holds.** On the trial it halves `eess check`: 0.72 to
0.82 s of CPU before, 0.38 to 0.45 s after, the same findings for 13 and for 26 rules. It meets the import
check's 0.50 s of CPU and its 0.38 s of wall clock within the noise of a loaded machine. Sharing a resolver's
answers between runs is not recommended: measured, it could save at most a further 0.07 s, and it is the
class of cache that task 93 removed.

## What the family already does

1. **eess-ts keeps every rule-independent answer with the project read, and every rule reads it.** Each
   file's imports are resolved once, when the project is read, and kept as its edges
   (`native/crates/eess-ts-native/src/project.rs`, `project/cache.rs`). What no rule needs until one asks is
   worked out the first time it is asked and kept in the project (`Project::exports`, a `OnceLock`). The
   read's own answers (`Reading`'s `modules` and its types-only resolver, `disk.rs`) live in the read. Nothing
   a rule could share is rebuilt per rule, and all of it goes when the read goes.
2. **A kept read is handed out only while it holds, checked once per rule**
   ([bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md); for
   eess-py, [bug 0796](../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)), and
   **no answer outlives its read**
   ([bug 0721](../bugs/fixed/0721-eess-tss-judgement-time-resolution-keeps-disk-caches-for-the-process.md)).
3. **Every keep is bounded by weight, in the kernel's `BoundedMap`** (`eess-kernel-native/src/bounded.rs`,
   [bug 0718](../bugs/fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md)). eess-py's
   `judge::Held` already keeps its reads there ([plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)).
4. **The kernel's `held.rs` and `session.rs` hold no judging state.** `held.rs` keeps values a host hands
   over once (a baseline's hashes, a diff's files) for the process; `session.rs` is one run's output. Neither is
   a place for judging answers, and the design uses neither.
5. **eess-py already splits what a rule asks from what it does not.** `names::Kept` is documented as "what is
   kept of a project's names whatever a rule asks for, for every rule that is judged of it"; a rule's own
   answers live in its `Asked` (`Goals`, `said`), dropped with the rule. The resolver keeps each answer with the
   order questions that turned on while it was made (`found`, `path_uses`; [spike 0759](./0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md)), and gives them
   again to whoever is told it again. `Modules::under_orders` empties the turned-on set before it asks.
6. **Task 93's lesson** ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)): an answer kept by less than everything it read turns on what was asked
   first, and is a false green. The `star_said` cache went for it. The law that guards the class: each thing
   asked alone answers as among all. Since [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md), the random comparison also asks its import requests twice
   on a kept handle and compares each answer with a fresh handle's.
7. **The architect's review of task 42** ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), "For task 42") found sharing "not yet a small change":
   the seam sends one rule a request, `named_stdlib_modules` holds what one rule's names need, and an `Asked`
   has meaning only with one `Kept`. [Plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) answered the first: the held read now lives across requests.

## Method

- **The trial.** The workspace of [spike 0786](./0786-how-eess-py-reads-each-file-once-through-the-familys-door.md) (twenty members, 21 runs, 97 project files), installed with preview
  wheels built from fb94bcdb (`wheels.py --preview`, then the README's "taking a newer build"). The 13 rules
  (9 of `files`, 4 of `modules_named`) and the 26 rules (both rule files).
- **Where the time goes.** `perf` is not open to users on this machine (`perf_event_paranoid` 4), so the
  prototype timed named spans by hand. The trial's 13 requests were captured from the Python host, as it sends
  them, and replayed through `eess-seam`'s `judge` example with one kept handle (`--kept`, `--profile quick`).
- **The prototype**, in two steps, each measured:
  - A: the 21 runs' `Judging` (resolvers), `Owners` and `Modules` kept after the first rule, keyed by the held
    project's identity, the environment, the shared roots, the runs and the version, and handed to every later
    rule. It was kept on a thread-local, and the seam's eess-py requests ran on one kept thread instead of a
    new thread each. That shortcut is the prototype's: the design keeps it in `Held` (below).
  - B: which run owns each file and which runs collect it, decided once per kept set (`Owners`), instead of for
    every element in every run of every rule.
- **End to end.** The prototype's library built with `maturin --profile binding` (fat LTO, as the preview
  wheel), put in front of the installed one by `PYTHONPATH`. Five rounds alternating, CPU (user and system) and
  wall clock, with the load average beside each.
- **Answers.** The trial's 13 and 26 rules, the JSON findings and summary compared whole with the preview
  wheel's. `cargo test -p eess-py-native --test rule_cases --test rule_laws`, once. The random comparison
  (`random_rules.py`, seed 777, 20 projects), once as it is and once through a throwaway driver that asks
  every request it makes (names, elements and imports) again, shuffled and twice over, on one kept handle per
  project folder, against the fresh answers.

## Measured

### Where one rule's time goes today (the 13 requests through `judge --kept`, quick profile)

| span, per rule request                                                                                                                 | a `files` rule | a `modules_named` rule | why it repeats                                                             |
| -------------------------------------------------------------------------------------------------------------------------------------- | -------------- | ---------------------- | -------------------------------------------------------------------------- |
| `Modules::new` for the 21 runs                                                                                                         | 11–12 ms       | 11–12 ms               | the real path of every project file and folder, again for each run         |
| the 21 runs' elements, owned or collected (`select`)                                                                                   | 3.0–3.1 ms     | 3.3–4.0 ms             | every element of the project, again for each run                           |
| the read handed out (fingerprint check, [plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)) | 2.2–2.4 ms     | 2.2–2.5 ms             | the price of correctness, once per rule                                    |
| the 21 resolvers built                                                                                                                 | 2.1–2.9 ms     | 1.9–2.1 ms             | each run's entries, their real paths                                       |
| the rule's own targets (`faults`), 21 runs                                                                                             | 0.7–0.8 ms     | 0.1–15 ms              | each name a rule writes found again in each run                            |
| the conditions over the selected modules                                                                                               | 1–12 ms        | 41–54 ms               | the imports read under each order, the installed names found again per run |
| the whole request                                                                                                                      | 24–35 ms       | 68–86 ms               |                                                                            |

The first request also reads and parses the project (51 ms). The whole replay took 0.61 s of CPU. Of it,
`Modules::new`, `select` and the resolvers, none of which depends on the rule, took about 220 ms (13 × 17 ms).
Within `select`, 2.6 to 2.9 ms is deciding which run owns or collects each element; the rule's filters take 0.05 to 0.5 ms.

### The prototype (the same replay)

| step                                      | CPU of the replay | a `files` rule after the first | the `modules_named` rules |
| ----------------------------------------- | ----------------- | ------------------------------ | ------------------------- |
| today                                     | 0.61 s            | 24–35 ms                       | 68–86 ms                  |
| A: runs kept                              | 0.30 s            | 6.6–16 ms                      | 58, 33, 32, 22 ms         |
| B: + each file's runs decided once        | 0.26 s            | 4.5–15 ms                      | 51, 27, 26, 15 ms         |
| the same rules as one run, kept (a bound) | 0.19–0.20 s       | 2.3–13 ms                      | 44, 22, 16, 20 ms         |
| the same rules as one run, today          | 0.25–0.27 s       |                                |                           |

The last two rows send the same requests with every run's roots given as one run's: what sharing answers
between runs could at most bring beyond B. It is 0.06–0.07 s, and most of it is the rule's own targets found
in each run (15 and 9 ms in two of the four `modules_named` rules). Within the first `modules_named` rule,
reading the imports of every selected module takes about 44 ms whether as one run or as 21: it is the
judging itself, not a repetition.

### End to end (the trial, `eess check`, 13 rules)

Five rounds alternating, load average 12.7 to 13.6 on 12 cores:

| round | preview wheel (fb94bcdb) | prototype (A + B)       |
| ----- | ------------------------ | ----------------------- |
| 1     | 0.77 s CPU, 0.80 s wall  | 0.45 s CPU, 0.45 s wall |
| 2     | 0.79 s CPU, 0.79 s wall  | 0.39 s CPU, 0.40 s wall |
| 3     | 0.73 s CPU, 0.73 s wall  | 0.40 s CPU, 0.40 s wall |
| 4     | 0.72 s CPU, 0.72 s wall  | 0.38 s CPU, 0.39 s wall |
| 5     | 0.72 s CPU, 0.73 s wall  | 0.40 s CPU, 0.41 s wall |

Per rule, the engine's time as the Python host waits for it (one round of each, milliseconds, in the rule
file's order): today 85, 25, 24, 35, 24, 26, 27, 27, 25, 77, 84, 77, 73 (609 in all); the prototype 77, 6, 5,
16, 5, 6, 7, 7, 6, 57, 30, 29, 20 (271 in all). The rest of the run, about 0.15 s in both, is the Python host:
starting the interpreter, the roots and the environment, and its own walk of the runs
([bug 0797](../bugs/fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md)).

The 26 rules, three rounds at load 8.2: 1.54–1.57 s of CPU before, 0.81–0.91 s after. The second rule file
keeps a second set of runs, built once. Peak memory of the 13 rules: 59.4–59.8 MB before, 61.3–61.9 MB after.

### The answers

- **The trial:** 13 rules, 3 findings; 26 rules, 46 findings. The prototype's are the preview wheel's, every
  field compared, and so is the summary. The kept set was built once for the 13 rules (once for each rule file
  of the 26), every other rule handed it.
- **The crate's tests** on the prototype: `rule_cases` 5 passed, `rule_laws` 13 passed (7 min with the build,
  beside another build).
- **The random comparison**, seed 777, 20 projects: 0 differ, its own kept law included (2,160 import requests
  asked twice on a kept handle). Through the throwaway driver, every request it makes (names, elements and
  imports) asked again in a shuffled order, twice over, on one kept handle per project folder: 5,568 answers, 0
  differ, with 9,596 requests handed a kept set. That covers rules of different names sharing one `Kept`, which
  the comparison's own kept law, of import requests in their order, does not.

## Findings

1. **Most of the repetition is work that no rule's answer depends on.** `Modules::new`, the resolvers and
   the runs' ownership of each file depend on the project, the read, the environment and the runs alone, and
   were paid by every rule: about 220 ms of the 0.61 s. The rest of the gain comes from the resolver's and the
   modules' own caches (installed names found, places, facts, the names' nodes), which every later rule now
   finds full.
2. **Keeping them is the family's own mechanism, one level down.** eess-ts keeps its resolutions with the
   project read, eagerly, because a TypeScript import has one answer per project. A Python name's answer
   depends on the run's roots and their order, so the answers are kept per set of runs, lazily, as the
   resolver already keeps them within one request, and held with the read exactly as eess-ts holds its own:
   handed out while the read's fingerprint holds, dropped with it, bounded by weight.
3. **The key is the whole set of runs, never one run.** Each run's modules ask the other runs' resolvers
   (`Modules::elsewhere`: a name only another run's folder holds is said to be that run's). A run's state kept
   by its own roots alone would answer for a set of runs it was not made in.
4. **Sharing a resolver's answers between runs is not worth its risk.** Its ceiling is the one-run bound:
   0.06–0.07 s of engine CPU on the trial, mostly the rule's own targets found in each run. Doing it needs an
   answer keyed by what it read (no root of any run holds the name's first part, so only the interpreter's
   path decides), which is exactly task 93's class. Not recommended; left as a record.
5. **What is left** (0.27 s of engine time, 0.15 s of the host's): reading and parsing the project once (51
   ms), the imports of the first rule that reads them all (about 44 ms, the judging itself), each rule's
   targets in each run (about 25 ms in all), the fingerprint check (about 2 ms a rule), and the host's start and
   walk.
6. **The prototype's shortcut points at the build's one real cost.** The seam runs each eess-py request on a
   new thread and keeps `Held` in an `Arc<Mutex<…>>`, so whatever `Held` keeps must be `Send`. The resolver,
   `Modules` and the names' nodes hold `Rc`, and `Modules` and `names::Kept` borrow the project (`'p`). Today
   they live for one request on one thread, so nothing needed more.

## Recommended

### The design

- **`judge::HeldRead` gains the runs judged on it**: a `BoundedMap<KeptRuns>` keyed by the environment, the
  shared roots, every run (its folder, how the request spells it, its roots in order) and the version. The
  project and the read are already the held read's, so they are not in the key: a read that no longer holds
  is replaced whole, and its runs with it.
- **`KeptRuns`** holds what `loaded` and `answered` build today for every rule: each run's `Judging` (its
  resolver), the `Owners` (each file's run and the runs that collect it, by the file's place in the project),
  and each run's modules state. It is built by the first rule that asks for that set of runs, and every later
  rule of the handle is handed it after the read's fingerprint check, which it already passes through.
- **`Modules` splits into what is kept and a view.** The kept part (`RunMemo`, owned): `kept`, `seen`,
  `real_root`, `places`, `read`, `others_read`, `names`, `stems`, `bearers`, `unread`, `called` (as owned
  names), `anchors`, `settled`, `always`, `by_name`, `called_by`, `ours`. The view, made for each request:
  the project, the run's resolver, its memo and the other runs' resolvers (`elsewhere`). Every method reads the
  memo through the view; none changes what it answers.
- **What is kept must be `Send`**: `Rc` becomes `Arc` in the resolver (`Question`), `Modules` (`Place`) and
  the names (`nodes.rs`, `walk.rs`, `sought.rs`, `meant.rs`, `ways.rs`). `RefCell` and `OnceCell` stay: the
  handle's `Mutex` serialises its requests, so nothing needs `Sync`. `names::Kept`'s borrowed facts become
  `Arc<Facts>`: `project::Read::Facts` holds an `Arc` in place of a `Box`, so a project file's facts are
  shared, not borrowed.
- **The weight** of a `KeptRuns` is added to its held read's in `Held`'s `BoundedMap`: an estimate from its
  entries (the resolvers' maps, the memos' places, facts and nodes), measured against the process's memory as
  [spike 0714](./0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md) measured a fingerprint's.
- **`named_stdlib_modules` stays in the key** while it is in the environment. It holds what one rule's names
  need, so two `notCall` rules of different names keep two sets of runs: correct, and only slower. Moving it to
  the rule (the review of task 42) lets them share; it is a piece of its own.

### What it reuses, and from where

| piece                                                 | from                                                                                                                                                                                                                  |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| answers kept with the read, dropped with it           | eess-ts's `Project` (edges, `exports`) and `Reading` (`disk.rs`)                                                                                                                                                      |
| handed out only after the read's check, once per rule | [bug 0720](../bugs/fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md), eess-py's `Held` ([bug 0796](../bugs/fixed/0796-eess-pys-held-project-is-handed-out-after-its-files-changed.md)) |
| bounded by weight                                     | the kernel's `BoundedMap` ([bug 0718](../bugs/fixed/0718-the-kernels-trim-grown-leaves-its-invariant-to-each-caller.md))                                                                                              |
| an answer kept with the questions it turned on        | eess-py's resolver ([spike 0759](./0759-whether-a-name-is-settled-from-the-one-a-rule-asks-for.md))                                                                                                                   |
| what a rule asks kept apart from what it does not     | eess-py's `names::Kept` and `Asked` (task 93)                                                                                                                                                                         |
| the kept-handle law                                   | `random_rules.py` and `judge --kept` ([plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md))                                                                                  |

### What is new, and why the family's way could not do it

1. **A keep per set of runs inside the held read.** eess-ts has no runs: one project, one resolution. In
   eess-py the same file is resolved differently in different runs, and resolution is lazy, so the answers
   cannot be a table filled when the project is read. They are kept, as the resolver keeps them within a
   request, for the life of the read and keyed by what makes one run set differ from another.
2. **`Modules` as a kept memo and a view.** A Rust structure that borrows the project cannot outlive the
   request that borrowed it. The family's kept answers are owned (`OnceLock` in the project, maps in the read);
   the memo makes eess-py's owned the same way. It is a refactor, not a mechanism.
3. **Ownership decided once per set of runs.** Today `Ran::owns` and `Ran::collects` are asked of every
   element in every run of every rule. They depend on the project and the runs alone, so `Owners` answers them
   by the file's place when it is built.

Nothing in the kernel changes, and no second cache is added: everything kept hangs off the held read that
[plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md) already keeps.

### The build, in pieces, each with its proof

1. **What is kept made `Send`.** `Rc` to `Arc`, `Read::Facts` to `Arc<Facts>`, `names::Kept` without `'p`.
   **Proof:** no answer changes: the crate's tests, the recorded rule, resolve and facts cases, and a
   compile-time check that the resolver and the memo are `Send`.
2. **`Modules` as a memo and a view.** **Proof:** no answer changes (the same tests), and the view is made
   per request while the memo is not (a test that a memo answers two views alike).
3. **`Owners` per file, decided once.** **Proof:** the runs' tests (`tests/rule_runs.rs`) and task 97's law
   of runs (each run asked alone answers as the runs together), unchanged.
4. **`KeptRuns` in the held read.** **Proof:**
   - red first, through the seam with one handle: two rules of `runs="members"` over a fixture of three
     members build each run's resolver once, counted as `Held::reads` counts reads (today twice);
   - the kept law widened: every request of the random comparison (names, elements and imports) asked again on
     one kept handle per project folder, in a shuffled order and twice over, each answer the fresh handle's
     (the prototype's driver: 5,568 answers, 0 differ, seed 777); the default 80 projects and a fresh seed;
   - a rule edited between two checks of one handle answers as a fresh handle ([plan 0795](../plans/completed/0795-eess-py-reads-each-file-once-through-the-kernels-door.md)'s tests, with a run
     set kept);
   - a bound lowered to one read lets the runs go with it and answers the same;
   - the trial: the same findings for 13 and 26 rules, and the times, five rounds alternating.
5. **Optional: `named_stdlib_modules` to the rule.** **Proof:** two `notCall` rules of different names on one
   handle build their runs once, and the widened kept law.

Pieces 1 and 2 change no answer and no time. Piece 3 saves about 35 ms on the trial alone. Piece 4 is the
gain.

## Risk

- **Task 93's class, over rules.** A later rule now meets answers an earlier rule's questions made. What is
  kept is what is documented as rule-independent (the resolver's answers with their turned-on questions, the
  names' nodes and grounds, places, facts) and a rule's own answers stay in its `Asked`. The widened kept law
  is the guard: it asks rules of different names, conditions and roots of one project in any order on one
  handle. One seed of 20 projects is little; the build runs the default and a fresh seed.
- **A key short of an input.** Anything a run's state reads that is not in the key would be answered from
  another request's. Keying by the whole environment and the whole set of runs is deliberately wide; narrowing
  it (piece 5) needs the law again.
- **Memory.** A set of runs lives as long as its read: about 2 MB on the trial. The weight is an estimate
  until measured; under the bound a set is read again, never answered stale.
- **The refactor's size.** Pieces 1 and 2 touch most of `modules.rs` and `names/`. They change no behaviour,
  and the recorded cases and laws hold them, but they are not small.

## Not measured

- A quiet machine: every time here was taken at a load average of 8 to 14 on 12 cores, so CPU is the
  measure and wall clock is close to it. The import check's 0.38 s and 0.50 s are [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s measurement on a
  quiet machine; its configuration is not in the copy, so it was not run again.
- The prototype's spans were in both replays and in the prototype's library, not in the preview wheel: they
  cost the prototype, not the baseline.
- `pytest` (`rules_of`), which asks the same rules through the same handle as `eess check`.
- Fat LTO for the replays: the spans were taken on `--profile quick`; the end-to-end times on fat LTO both.
- The weight of a kept set against `Held`'s bound.

## Artefacts (outside the repository)

The prototype as a patch, the captured requests, the replay's spans, the timing and comparison scripts and the
kept-law driver are in the scratchpad's `spike-runs` folder of the session that ran this spike.
