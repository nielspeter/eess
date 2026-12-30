# ADR-025: The engines are native, and the host languages write the rules

- **Status:** Accepted (2026-12-09), by the owner. Drafted outside this repository on the owner's
  decision of 2026-11-29, from the measurements of the speed workspace (the repository the native
  engines are built and proven in), and amended three times before acceptance: on 2026-12-02 how a
  host calls the engines and how they are packaged (clauses 14 to 16, the platforms); on 2026-12-03
  the cutover, on the owner's decisions of 2026-12-02 (one engine, no fallback, one cutover release:
  clauses 5, 6, 10 and 11 rewritten); and on 2026-12-06 the kernel compiling a caller's combinations
  (clause 17, the owner choosing a kernel-compiled list run as JavaScript in Node and run by the
  kernel for Python). The amendments are folded into this text, which is the decision as accepted;
  the clause numbers are the draft's, so a citation of a clause made against the draft still names
  it. The evidence is the speed workspace's; it has not entered this repository as a spike record.
- **Amended:** 2026-12-15, on the owner's decisions of 2026-12-14 and 2026-12-15, built by
  [bug 0725](../work/bugs/fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md) and
  [bug 0732](../work/bugs/fixed/0732-eess-ts-installs-ts-morph-for-its-types.md): ts-morph is a peer
  dependency of eess-ts, not a dependency, for the types eess-ts's public API shares with the
  adopter's own code (the nodes a caller's predicates and conditions receive are typed as
  ts-morph's). eess-ts loads no ts-morph to judge or to check. To number the view's kinds as the
  adopter's ts-morph numbers them (clause 6) it reads that ts-morph's TypeScript where its version
  differs from the project's, and it loads ts-morph itself only for a ts-morph project the caller
  asks for (`_project`) or for a file the engine builds no view of. Clause 10 says so below, and its
  Enforcement rows gate it.
- **Amended:** 2026-12-15 again, on the owner's decision of that day (its architecture and product
  reviews), built by [bug 0734](../work/bugs/fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md): clause 6's numbering promise covers every enum value that
  crosses the view, not only `getKind()`. The project's own TypeScript decides what a type is; the
  adopter's ts-morph decides how every number the view hands out or takes in is written. A value
  that cannot be written in that numbering is refused by name, with a remedy.
- **Amended:** 2026-12-16, built by [bug 0736](../work/bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md):
  the ts-morph whose constants a rule compares with can be another than the one its answers are
  numbered by (clause 6). Where eess-ts sees one that numbers a value that crosses otherwise, the value
  is refused by name; eess-ts does not choose between them.
- **Amended:** 2026-12-17, built by [bug 0748](../work/bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md):
  a view is an instance of ts-morph's own class (clause 6), so `instanceof` and `constructor` in a rule are answered.
  They are refused by name where eess-ts sees two copies of ts-morph and cannot tell whose class the rule holds.
- **Amended:** 2026-12-23, by the owner, with [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 117:
  what eess-py hands a function an adopter wrote is a frozen record of what the file writes (clause 6).
- **Amended:** 2026-12-23, built by [bug 0910](../work/bugs/fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md):
  clause 5's closed list of reasons has one more, a source file of the project that cannot be read
  (`source-file-not-read`). The project is refused, and that refusal leaves out that no other engine answers:
  no engine is at fault.
- **Amended:** 2026-12-30, as [spike 1173](../work/spikes/1173-an-older-dialect-on-a-newer-engine.md)
  recommends, decided under the owner's delegation, with
  [plan 1203](../work/plans/completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md): what an engine sends back
  is versioned as a plan is. Every request says which form of its dialect's answers the host reads, and an engine
  answers in that form or refuses by name (clause 3); clause 5's closed list has that reason. The number is sent.
  No engine reads it yet, for every dialect has one form (Enforcement).
- **Extends:** [ADR-009](./009-agent-first-failure-surfaces.md) · [ADR-010](./010-a-pass-is-constructed-from-evidence.md) · [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) · [ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md) · [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)
- **Extended by:** [ADR-026](./026-eess-py-reads-its-environment-from-the-interpreter.md) (eess-py's
  environment is read from the interpreter by the host; what it cannot show is declined; Accepted
  2026-12-12) · [ADR-027](./027-every-host-language-writes-every-dialect.md) (every host language
  writes every dialect, from builders generated from one description per dialect; it replaces the
  "Host languages" line of "Out of scope"; Accepted 2026-12-12) ·
  [ADR-029](./029-eess-rs-reads-its-crates-from-cargos-own-data.md) (eess-rs's crates are read from
  Cargo's own data, which the host passes on unread; a manifest is read for position and waivers
  only; three reasons would join clause 5's list; Proposed 2026-12-28, not accepted).
- **Supersedes:** [ADR-002](./002-ts-morph-ast-engine.md) and Rule 1 of
  [ADR-007](./007-isolate-ast-engine-boundary.md), each clause at the stage named under "What this
  replaces". Rule 2 of [ADR-007](./007-isolate-ast-engine-boundary.md) is kept, and met. The
  relation is prose, since the corpus gate reads only `**Extends:**`.
- **Amends:** [ADR-001](./001-toolchain-node-vitest-eslint-prettier.md) (the test-runner row and the
  toolchain) and [ADR-011](./011-the-kernels-public-api-is-explicit.md) rule 1 (the builder classes
  stop being an extension contract). Prose relations, as above.
- **Stands:** [ADR-003](./003-fluent-builder-dsl.md), [ADR-006](./006-framework-rules-architecture.md),
  [ADR-008](./008-caller-owns-reporting.md), [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md).
  Clause 13 says what [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md)
  asks of the native kernel.
- **Context:** the speed workspace: its speed report (steps 1 to 14), its findings (cited below by
  number, as "finding 4500"; they are the workspace's records, not this repository's), its
  conformance suites and its non-vacuity runs. None of it is in this repository; the paths below are
  the workspace's. Where it measured an adopter's project, the project is not named.

## The question

eess's gates and its adopters' architecture suites are slow. On this repository most of the time is
spent building a type-checked TypeScript model that most rules never ask about; at the adopters the
measured share is smaller (below). A prototype moved the judging into native code, one engine per
dialect on a shared native kernel, and reached the engines through development hooks and a facade
that each adopter needed its own copy of. It measured the same answers at a fraction of the time.

The question is what eess becomes: which parts stay in the host language, which move, how a rule
written today reaches the native engine with no adopter-side wiring, how a host calls the engine
and how the engine reaches users, and how the build stays as honest as
[ADR-009](./009-agent-first-failure-surfaces.md) and
[ADR-010](./010-a-pass-is-constructed-from-evidence.md) require.

## What was measured

All of it in the speed workspace on one Linux machine with 12 cores and Node 24.22.0. Timings are
one or two runs each, many of them on a machine shared with other jobs. Where a range is given, it
is the runs' range, not a median.

### eess's own gates

From the speed report, step 12, whole process, eess's gate against the native binary on the same
tree:

| gate             | eess   | native      |
| ---------------- | ------ | ----------- |
| `check:arch`     | 8.1 s  | 0.12–0.16 s |
| `check:corpus`   | 9.3 s  | 0.65–0.69 s |
| `check:ledger`   | 6.2 s  | 0.35–0.37 s |
| `check:diagram`  | 0.17 s | 0.003 s     |
| `check:crossval` | 3.06 s | 0.21 s      |

Each gate was first compared with eess's own output on this repository, crate by crate (step 5:
`check:ledger` and `check:corpus` output identical, rerun by the supervising session; step 4:
findings of `check:arch` identical in all fourteen fields of `--format json`, 134 of 134 planted and
8,925 of 8,927 on a wide set). The merged workspace binaries then gave the same result lines as
those crates (28 outputs, timings blanked, step 12). The three mutation suites, eess against native
on planted changes, agreed on 208 of 208, 106 of 106 and 57 of 57 (step 14; step 12 records that
these were the porting agent's runs, not the supervising session's).

### The fixture proofs (`check:nonvacuity`)

From the workspace's non-vacuity run outputs, taken at the clone's commit 55daabc:

| run                              | rows | OK  | wall      |
| -------------------------------- | ---- | --- | --------- |
| the real gates                   | 277  | 277 | 2,138.8 s |
| strict native stand-ins, 5 gates | 277  | 271 | 453.3 s   |

The six rows that fail on the stand-ins: two cross-validation rows that the native gate answered
wrongly from under a dot directory (workspace finding 0109, since fixed; the 57 cross-validation
mutations agree again, but the two rows were not re-run in a full pass), and four rows that sabotage
the text of `scripts/check-corpus.mjs` or `scripts/check-ledger.mjs`, which a binary does not have
(workspace finding 0102).

### Adopters

Two adopters, unnamed here; the numbers are theirs and were taken without changing their code.

| what                                                                   | as it is           | native path            | answers                                    |
| ---------------------------------------------------------------------- | ------------------ | ---------------------- | ------------------------------------------ |
| an adopter's corpus test suite (speed report, step 13)                 | 355 s, 391 s       | 12.2 s (20.8 s busier) | 248 of 248 tests pass                      |
| the same adopter's architecture suite, all cores (finding 0207's runs) | 361.47 s, 425.09 s | 204.08 s, 268.50 s     | 950 of 950 tests pass                      |
| the same suite, two cores                                              | 403.88 s           | 306.95 s               | 950 of 950 tests pass                      |
| a second adopter's combined check command                              | 28.47 s, 31.32 s   | 16.12 s, 21.21 s       | 33 planted-violation runs identical (0306) |
| the second adopter's architecture gate                                 | 3.92 s, 3.73 s     | 3.73 s, 3.84 s         | same output; no gain (finding 0304)        |

### The conformance suites and the test inventory

The workspace holds the cases (schemas `eess-conformance/1`, `eess-kernel-cases/1`,
`eess-function-cases/1` and `eess-property-pool/1`), recorded from eess's own suites while they ran.
Each native crate replays them under `cargo test`. The inventory classifies every one of eess's
6,108 tests:

| class               | tests | what it becomes                                                         |
| ------------------- | ----- | ----------------------------------------------------------------------- |
| data case           | 5,734 | a recorded input and output, replayed against the native engines        |
| retire              | 188   | nothing: a probe of ts-morph, a model or cache of the TypeScript engine |
| rule                | 159   | an eess rule over this repository                                       |
| gate                | 10    | a repository gate (declaration emit, docs fences, JSDoc blocks)         |
| required TypeScript | 7     | a TypeScript test: type-level tests of the rule-authoring API           |
| none fits           | 10    | the extension-surface tests (clause 9)                                  |

31 of the data-case tests also carry a type-level line beside their runtime assertion.

### The facade copies

Reaching the engines took a facade in front of eess-ts's API and two adopter-specific copies of it
(292 lines; the copies 342 and 310). Each copy exists because the stock one broke on an adopter's
use: lazy project stand-ins (finding 0203: 142 of 167 tests failed on the stock facade), and the
eess-ts CLI loading a rules file (finding 0305). The Markdown hook recognised eess-md by source
fragments of two versions and stepped aside for any other without a word (finding 0013).

### How a host calls the engine

From the workspace's binding measurements (finding 4150), on linux-x64, with medians of fresh
processes:

|                                                                         | in-process       | `serve` link               | the facade (synchronous) | spawn per run |
| ----------------------------------------------------------------------- | ---------------- | -------------------------- | ------------------------ | ------------- |
| a request answered at once, from Node                                   | 0.78 µs          | 9.2 µs                     | 359 µs                   | 1.0-2.3 ms    |
| the same, from Python                                                   | 0.52 µs          | 4.2 µs                     | (none)                   | 0.6-1.6 ms    |
| one eess-ts rule over 338 files, cold / warm (Node)                     | 35 / 3.9 ms      | 27 / 5.1 ms                | 54 / 5.1 ms              | 33 ms         |
| eess's two arch rule files, 41 rules over 596 files, cold / warm (Node) | 145 / 59 ms      | 207 / 108 ms, rule by rule | 232 / 111 ms             | 174 ms        |
| eess's `check:ledger` corpus link, 11 requests (Node / Python)          | 1,193 / 1,157 ms | 1,197 / 1,155 ms           | (none)                   | (none)        |

- **The call.** `.check()` is synchronous. Over a child process, eess needs a worker thread and
  `Atomics.wait` for every request, which costs 359 µs per call and 54 ms before the first answer.
  In-process, a call costs under a microsecond.
- **Failure.** A panic in a child process kills the link and every answer after it. In-process it
  is one fault answer, and the next handle judges. This was shown with a real panic: a rule
  argument with an empty chain.
- **Identity.** The in-process answers were byte-identical to the command line's and `serve`'s:
  1,328 recorded eess-ts cases (4,345 findings), eess's own rule files cold and warm, and eess-md
  corpus links. They were also identical between Node and Python.
- **All dialects in one library.** eess-ts alone is 7.7 MB and eess-md alone 6.4 MB, while all five
  together are 12.8 MB.
- **Two files, not one.** Python loads extensions with `RTLD_NOW`, and an N-API library leaves the
  N-API symbols for Node to supply. One file cannot be both.

### The cutover, measured on the first adopter

From finding 4500 unless named. eess was a prototype copy of eess main 8595143 with every host
change of the cutover work, and a 13.9 MB library built from the workspace at 319b2b9. The first
adopter was unchanged, at its HEAD, with nothing selecting the native path. Each check was run as a
stock and native pair, one pass each. The 1-minute load was 0.6 to 6.0 locally and 1.4 to 4.4 for
the CI steps.

- **Every check judged natively, identical.** All eleven local eess-backed checks, and all eleven
  CI steps that run eess, gave stdout, stderr and exit codes equal to stock eess's after normalising
  (timings, the copy's folder and random temporary names blanked, and line order allowed where two
  stock runs differ the same way). 0 refusals and no work by eess's JavaScript engine in the CI
  chain: 800 eess-ts rule runs, 4,853 eess-md rule runs and 901 `select()` calls were judged
  natively. At step 6, with no callback and no view, the engine judged 97.6% of eess-md and 84% of
  eess-ts rule runs, and four of eleven checks differed natively (finding 4275).
- **Planted violations.** With a violation planted for every rule kind the suites assert, 53 rules
  tripped, giving 90 new report blocks. The 124 violation reports, 69 failed-test heads and 15
  assertion messages were identical, with 0 differing.
- **What still differed** was three kinds of printed line, none of them a verdict or a report: 27
  lines of vitest's `Serialized Error` with the keys in another order (finding 4496); 1 such line
  with four `undefined` keys (finding 4501); 1 stack frame, printed twice (finding 4502).

|                                                                | stock           | native          |
| -------------------------------------------------------------- | --------------- | --------------- |
| the adopter's CI steps per pull request, wall                  | 18.5 min        | 10.2 min        |
| the same, CPU                                                  | 28.2 min        | 18.1 min        |
| the eleven local checks, wall / CPU                            | 8.0 / 14.8 min  | 4.2 / 7.2 min   |
| its corpus link check, wall                                    | 29.0 s          | 4.3 s           |
| its root architecture suite, wall / CPU                        | 341.8 / 439.9 s | 184.2 / 260.9 s |
| a package's architecture suite (11 worker threads), wall / CPU | 20.3 / 201.7 s  | 11.4 / 74.5 s   |
| its rules-fire probe step in CI, wall                          | 564.5 s         | 261.1 s         |

- **Memory.** The largest process of any check was 8,405 MB on stock and 4,597 MB natively; of it,
  eess's share above a no-op engine floor 5,385 MB and 1,577 MB. The largest process in CI was
  4,135 MB and 3,515 MB. Every check peaked lower natively except two CI steps: one package's unit
  tests under the two-worker cap (1,961 MB on stock, 2,711 MB natively) and the rules-fire probe
  step (1,514 MB and 2,207 MB), open in finding 4503.
- **The view and the checker** (findings 4340 and 4483). Over 718 files (1,193,975 nodes) of the
  first adopter, the view's walk agreed with ts-morph on kind, full start, start and end for every
  node of 717 files; 6,622,466 method answers and 4,342,666 `getDescendantsOfKind` answers were
  identical; type reads through the host's checker were 735,593 of 735,600 identical, the other 7
  differing only by a unique symbol's counter (finding 4482).
- **The thread pool and the allocator.** The two-thread default costs a run alone on the machine 40
  to 50% more wall time for 13 to 41% less CPU (finding 4300); on a shared CI runner, step 6 measured
  no wall-time cost from it (finding 4286). With mimalloc, the Node library crashed Node under
  vitest's worker threads in 5 of 9 runs; on the system allocator it ended normally in 6 of 6
  (finding 4276).

### A caller's combined predicates

From the time-boxed workspace investigation of finding 5660. A caller's function may count, log or
throw, so every call is observable in its order, number and element, and so is which throw ends the
call (finding 5586). Under that contract no batching across elements is exact: either each call
crosses from Rust to the host, or the host runs a program that decides it. CPU per call, release
builds, two runs each alternately, at load 16.3 to 16.6, in ms:

| row (Node)                                  |     n |          stock | A (a crossing per call) | C (interpreter) | T (JavaScript from the list) |
| ------------------------------------------- | ----: | -------------: | ----------------------: | --------------: | ---------------------------: |
| `partition`, two-valued `and(a, b)`         | 1,000 | 0.068 to 0.139 |          0.694 to 0.707 |  0.202 to 0.203 |               0.221 to 0.317 |
| `partition`, three-valued tree              | 1,000 | 0.459 to 0.473 |          2.222 to 2.258 |  0.865 to 0.901 |               0.347 to 0.361 |
| `undecided(e)` then `test(e)`, each element | 1,000 | 0.263 to 0.268 |        11.245 to 11.262 |  1.258 to 1.293 |               0.494 to 0.591 |
| `and(a, b).test(e)`, each element           | 1,000 | 0.073 to 0.194 |          3.164 to 3.452 |  0.191 to 0.349 |               0.081 to 0.085 |

- **A crossing per call cannot reach stock**: a call into the library that does nothing costs
  0.12 µs and a call back into JavaScript 0.19 µs, so stock's own call sequence alone costs 2.4 to 9
  times stock.
- **T runs near stock's cost** (0.4 to 4.7 times at 1,000 elements, untuned). In Python the crossing
  is not the cost (a call back costs about 0.09 µs, less than a Python-to-Python call), and the
  kernel calling the caller's functions from Rust (E) is faster than a hand-written evaluator on
  selections.
- **Exactness.** On finding 5586's differential (20,000 random trees, 167,586 logged calls), every
  option was 20,000 of 20,000 identical to stock; the probe is not vacuous (an interpreter with its
  memo switched off differs on 4,654). In Python, every back end was 20,000 of 20,000 identical to
  the kernel's run.
- **Batching leaf by leaf** (option R, finding 5667) changes no value a pure caller sees, but changes
  call order across elements, which throw wins and array identity, and cannot batch a door asked of
  one element. It is not taken.

### Where the evidence is weaker than this decision

- **The gate baselines are not this repository's `main`.** The gate timings and the fixture proofs
  were taken on a local branch of the clone, and the `check:arch` baseline may include an
  uncommitted change to the unused-exports rule (step 1: 17.3 s to 7.8 s). `main` has since run the
  corpus rows in one process
  ([plan 0662](../work/plans/completed/0662-the-corpus-rows-run-in-one-process.md)), which lowers
  the 2,138.8 s baseline.
- **"Data case" is a classification, not a replay.** Of the 5,734, what replayed when it was
  counted was smaller: eess-ts 2,444 recorded cases, 2,101 judged, 2,089 identical in all fields
  (step 14); dialect functions 2,475 recorded, 225 judged, all identical (finding 0406); eess-md
  1,281 cases with no native builder layer yet (finding 0500); the kernel 4,555 cases with 7 known
  differences.
- **One stand-in row passed vacuously.** On the native stand-ins, the rule-id coverage audit read
  zero ids and printed OK (finding 0008). It is counted among the 271.
- **The adopter corpus result of step 13 is a parser swap**: the native parser behind eess-md's
  unchanged rules. The cutover measurement (above) judged every rule natively.
- **Load.** The 950-test runs had 1-minute load means of 3.16 to 7.35 (finding 0207), and the two
  configurations did not run under equal load.
- **No adopter subclasses an eess builder,** checked in two adopters by a search of their own code
  for a class extending `TerminalBuilder` or `RuleBuilder` (the only match is a comment). One
  adopter's rules file reads builders' protected fields (`_requirements`, `_folders`, `_minLines`)
  to fingerprint its rules: not a subclass, but a dependency on builder internals (Consequences).
  The same search for `@nielspeter/eess/internal` found `applyFixes` and `clearRegisteredCaches` in
  one adopter and nothing in the other; that is the whole basis of clause 12.
- **macOS.** Nothing had been built for macOS with Apple's toolchain when this was accepted; the
  workspace compiles for both macOS targets, and the libraries link with zig.

## Decision

**eess judges natively: one engine per dialect, on one native kernel. The host languages write the
rules and hand them over as a versioned plan. The unchanged API is answered by the native engine
alone: a rule it cannot judge is refused by a named reason, never answered by another engine. The
TypeScript engines stay frozen until one major release deletes them.**

1. **One native engine per dialect, on one native kernel.** Judging, reading, parsing and reporting
   are native: the kernel holds the violation model, the report formats, code frames, waivers,
   exclusions, severity, receipts, baselines, regex and glob; each dialect's engine holds its
   loader, its model and its rule kinds. A dialect's crate depends on the kernel crate; only a crate
   whose package binds dialects (eess-crossvalidate's) also depends on dialect crates. A dialect's
   crate is named after the package it serves (`eess-ts-native` for `eess-ts`). A dialect's suffix
   names the language it checks, never the language it is written in: a dialect for Python code is
   `eess-py`, for Go code `eess-go`.
2. **The host languages write the rules.** The JavaScript packages keep the fluent builders
   ([ADR-003](./003-fluent-builder-dsl.md)), their types, presets as functions
   ([ADR-006](./006-framework-rules-architecture.md)), and the calls to an adopter's own functions
   (clause 6). A builder emits a plan. Nobody writes a plan by hand: it is the compiled form of a
   rule written as code, not a configuration layer
   ([ADR-006](./006-framework-rules-architecture.md) stands). A new dialect is a Rust crate on the
   native kernel, with a thin builder in each host language that emits the same plan format.
3. **The plan format is a versioned public interface.** Every plan names its format version. An
   engine refuses a version it does not know, with a finding that names the version it read and the
   versions it reads ([ADR-009](./009-agent-first-failure-surfaces.md) rule 2); it never guesses.
   One schema defines the format; every host's builders and every engine are tested against it. A
   change that alters what a plan means is a break, released with a changeset that names its
   dependents, as [ADR-011](./011-the-kernels-public-api-is-explicit.md) rule 4 requires of
   `/internal`.

   **What an engine sends back is versioned too** (amended 2026-12-30, [spike 1173](../work/spikes/1173-an-older-dialect-on-a-newer-engine.md)).
   A package takes a range of the kernel, so a host runs on engines newer than the one it was tested with, and an
   answer it misreads can pass a rule falsely ([bug 1170](../work/bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md)).
   So every request says which form of its dialect's answers the host reads: one number for each dialect, said by
   the package that reads the answers and by no one for it. It speaks for everything between the engine and the
   rule's author, what the kernel's code reads of that answer included, so a kernel reads every form that a
   dialect on it may name. An engine answers in the form the host reads, or
   refuses by name what that form cannot say (clause 5); it does not hand over what the host would misread
   ([ADR-010](./010-a-pass-is-constructed-from-evidence.md)). A difference that is chosen all the same is written
   down with its record, as a decided answer is. The number is raised by the change that makes an
   engine send such a thing. A request that says none is of a host released before the number: its form is the
   first, and what such a host misreads of that one stays its limit.

4. **One seam, inside eess.** `.check()`, `.warn()`, `.violations()`, `corpus()` and the command
   lines keep their signatures. Behind them, the native engine answers; there is no other engine to
   ask. No adopter installs a hook, a facade or an environment variable to get the native path. The
   native answer carries the receipt the engine produced: `examined`, `sourceEmpty`,
   `declaredEmpty` and any undecided causes ([ADR-010](./010-a-pass-is-constructed-from-evidence.md),
   [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md),
   [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)). The JavaScript side turns
   that answer into a receipt only through the kernel's one constructor
   ([ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md)), so an answer with no
   evidence is a configuration finding there as everywhere. A binding never mints a receipt from
   anything else (the prototype's facade put the file count in place of `examined`, finding 0301).
5. **A rule is judged natively or refused, by name. A refusal fails the run.**
   - The native engine judges a whole rule or refuses it whole. No rule is judged in part.
   - A refusal names its reason from a closed list, one enumerated type in the kernel crate: a rule
     kind or option the engine does not judge; a value in the plan that is not data; a plan version
     the engine does not read; no library for this platform (clause 11); a source-text registry the
     engine cannot read (clause 13); a method a hand-written function called that the view does not
     answer (clause 6); a process that forbids code generation (clause 17); a source file of the
     project that cannot be read (amended 2026-12-23, [bug 0910](../work/bugs/fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md)); a form of an
     answer that the host does not read (clause 3; amended 2026-12-30). Each refusal also says
     what to do instead ([ADR-009](./009-agent-first-failure-surfaces.md) rule 3).
   - A refusal is a finding. It is printed in the run's report as any finding is, and the run exits
     non-zero. This holds in eess's own CI and in every adopter's run, in every host. No option,
     mode or environment variable turns a refusal into a warning or a pass. A warning would not be
     read ([ADR-009](./009-agent-first-failure-surfaces.md) rule 1), and with no second engine a
     refused rule has no verdict at all.
   - A run with no refusal prints what eess prints today, and nothing more. No summary line counts
     judged rules. A run that asks for the counts gets them; the default output does not change.
   - A native engine that fails while judging answers a fault (clause 15): a finding against the
     engine, never a refusal. A refusal is not a way to stand aside from a defect.
   - The safety a fallback would have given moves to release time (clause 10). An adopter who meets
     a refusal can pin the last release before the cutover in their own lockfile. That is their
     choice, made in the open. It is not a path inside eess.
6. **Hand-written functions stay in the host language and are called back across the seam.**
   - **Called back, never translated.** The engine runs no host code and translates none. When a
     rule holds a predicate, condition, matcher, key function or callback an adopter wrote, the
     engine asks the host to run it for each element, through the seam (clause 14). The host's
     answers stand where that function stands among the rule's conditions. The selection,
     `examined`, the empty-selection and vacuity answers and the report remain the engine's. In a
     Rust host a function is a plain closure. In Node and Python it is called through the binding.
   - **The view.** A function receives its elements in the shape its host's adopters already use.
     For eess-ts that is a ts-morph-shaped view, built by the host from the engine's walk of the
     file: each file is sent once per handle, and each node answers ts-morph's walk and accessor
     methods. `getKind()` returns the `SyntaxKind` number the adopter imports, so ts-morph's own
     guards work unchanged. So does every other enum value that crosses the view (amended
     2026-12-15, [bug 0734](../work/bugs/fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)): a type's flags and object flags, a symbol's flags, a comment's
     kind and the program's numbered compiler options it hands out, and the flags and kinds it takes
     in, are written in the numbering of the TypeScript the adopter's ts-morph carries, matched by
     member name; that ts-morph is the one the rule's project resolves, the working directory's where
     the project resolves none, and where neither does, the project's `typescript`'s own numbering
     stands. The project's own TypeScript decides what a type
     is; the adopter's ts-morph decides how it is written. A value with no counterpart in that
     numbering, a bit with no name, or names that alias in one TypeScript and not the other is
     refused by name, never dropped or guessed, and the refusal names the remedy (a named check such
     as `type.isUnion()`, or a ts-morph of the project's TypeScript). Another ts-morph than the project's
     can be the one whose constants the rule compares with (amended 2026-12-16,
     [bug 0736](../work/bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)).
     A value it numbers otherwise is refused the same way, and one it numbers alike crosses: the
     numberings are compared, not the versions. That ts-morph is the one the rule file resolves, and each
     loaded one that no rule file of the run resolves, for a rule file eess-ts's command line runs; and
     each the module cache shows loaded, for a rule run any other way. What neither shows is not
     refused: the Enforcement table names it. A project the caller
     built by hand is read with the ts-morph that made it. A method the view does not answer throws a named error, and the engine
     refuses the rule with that text (clause 5). The view never returns `undefined` for a missing
     method.
   - **The view's class** (amended 2026-12-17,
     [bug 0748](../work/bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md)). A view is an
     instance of the class ts-morph makes such an object of, and `constructor` is that class: the one exported by
     the ts-morph the rule holds, found as the numbers' ts-morph is. Two copies of ts-morph are two here, also
     when both are one version, since their classes are two objects. Where eess-ts cannot tell which copy the rule
     holds, the question is refused by name. eess-ts loads no ts-morph to answer it; with none loaded no rule
     holds a class, and `constructor` is the view's own, by ts-morph's name. The view's members stay its own: no
     method of ts-morph's answers in their place.
   - **The view of eess-py** (amended 2026-12-23,
     [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 117). It is a frozen record of what the
     file says of the element, as written, the same in every host. Neither the record nor anything else a
     function is handed says what a name means; a filter of the engine does.
   - **Type reads go to the language's own checker, built lazily.** A function's type read
     (`getType()`, `getSymbol()`, `getBaseClass()`, `getReturnType()` and the rest that ts-morph
     answers from the checker), and `haveReturnTypeMatching`, are answered by TypeScript's own
     checker: a `Program` built from the rule's tsconfig, with the `typescript` package that project
     resolves, on the handle's first type read, and dropped with the handle. A rule whose functions
     read no type builds no program. No type model is built in Rust.
   - **Python.** Python type reads (tier 2, resolved types) go to ty, not pyright, so a Python
     project needs no Node. Until ty is stable such reads are refused by name. Tier 1, annotations
     as written, needs no checker.
   - **The raw TypeScript API is confined.** In eess's TypeScript, only the host's checker module
     imports `typescript`. This replaces [ADR-002](./002-ts-morph-ast-engine.md)'s ban on the raw API.
   - **A third-party package a dialect asks is the host's, as the checker is.** eess-mermaid's
     `mermaidParser()` asks whether the `mermaid` package GitHub renders with parses a block; the
     answer can only be that package's. The host runs it, as it runs TypeScript's checker for type
     reads; it is no engine of eess's, so it is not a fallback (owner's decision of 2026-12-03,
     finding 4592).
   - **Exact-text stand-ins stay.** A native engine may still stand in for a function whose exact
     text it knows, as `eess-conformance/1` allows. Every other function is called back. A
     function's text is never guessed from a near match.
   - **`project()` and `workspace()` keep answering outside rules.** An adopter's own test that
     calls `getSourceFiles()` on what `project()` returns receives the same views, with type reads
     through the same checker. A method the views do not answer throws by name.
7. **Behaviour is pinned as language-neutral data.**
   - The cases are recorded from the reference engine and replayed against every native engine in
     CI. A judged case that differs fails the run.
   - A recorded answer is never rewritten by a runner, and there is no flag that re-records the
     whole suite in place ([ADR-009](./009-agent-first-failure-surfaces.md) rule 4's reason, a pin a
     flag can erase is not a pin, taken to recorded cases). Until the cutover release (clause 10),
     the frozen JavaScript engines are the reference. A case is re-recorded from one only for a bug
     fix that changed its reference behaviour in the same change, and the case diff is reviewed as
     the test diff is. Behaviour that is new under the freeze has no reference to record: its case
     is written by a reviewed edit, with the planted violation the last bullet requires. After the
     cutover release, every case changes only by a reviewed edit that says why.
   - Known differences are a ratchet: a listed case that starts to agree fails the runner until it
     is removed from the list (finding 0014).
   - A refused case is counted by reason, and the counts are pinned, so a case cannot drift from
     judged to refused unseen.
   - A new behaviour enters as a new case together with a planted violation that shows the case can
     fail ([ADR-009](./009-agent-first-failure-surfaces.md) rule 5).
8. **A test is written in TypeScript only where TypeScript is under test.** That is the type-level
   tests of the rule-authoring API (7 when counted), the type-level line beside 31 runtime
   assertions, the repository gates that run the TypeScript compiler, and the JavaScript glue
   itself: the builders' plan emission, the seam, the bindings. Every other test becomes a data case
   as its cases replay identically, and its TypeScript form is then removed.
9. **No JavaScript kernel is published for other dialects to build on.** `TerminalBuilder` and
   `RuleBuilder` stop being an extension contract. The ten tests of
   `packages/core/tests/contract/extension-surface.test.ts`, which play a stranger dialect
   subclassing them, retire.
10. **One cutover release, after a freeze. No dialect retires alone.**
    - **The freeze.** From acceptance, eess's TypeScript engines take bug fixes only. A bug fix lands
      in the native engine too, with its case re-recorded from the fixed JavaScript engine (clause
      7). New behaviour (a rule kind, an option, a dialect) is built native first and ships in the
      cutover release or after it, never on the frozen line.
    - **The cutover release** is one major version of every eess package, released together. In
      it, every package judges natively, and the TypeScript engines are deleted: eess-ts's ts-morph
      engine, eess-md's JavaScript judging, the JavaScript kernel's filtering and reporting copies,
      and the seam's path to any of them.
    - **The target** (agreed with the owner on 2026-12-05): Rust is the engine; TypeScript and
      Python are languages for writing rules, each with just enough runtime to run the user's own
      functions, to run the outside tools whose exact answers eess promises (TypeScript's checker
      for type questions, the real `mermaid` package for "does Mermaid parse this"), and to fit the
      host's test tooling. After the cutover eess's TypeScript is the DSL (the builders, their
      types and plan emission), the binding loader, and that runtime: the callbacks and views of
      clause 6, handing a caller its own ts-morph nodes, the checker, and the test-runner fit.
      ts-morph is a peer dependency of eess-ts (amended 2026-12-15; before, "ts-morph stays a
      dependency of eess-ts for that runtime only"), for the types its public API shares with the
      adopter's own code. eess-ts loads no ts-morph to judge or to check; it reads the TypeScript of
      the adopter's ts-morph only to number the view's kinds as that ts-morph does, and loads
      ts-morph itself only for a ts-morph project the caller asks for or a file the engine builds no
      view of. Anything else
      left in TypeScript is a defect. A caller's predicates that eess combines (`and()`, `or()`,
      `not()`, a selection, a matcher combination) are evaluated by a program the kernel compiles
      (clause 17). A host may hold the DSL that builds the tree and names its leaves; the caller's
      functions and its memo slots, as storage the program reads and writes; the throw of a refusal
      whose text the kernel wrote; and a loader that turns the kernel's output into something the
      host runs. A host holds no evaluation of its own: no `every`, `some`, `!`, short-circuit, memo
      test or truth table over a caller's predicate outside the text the kernel emitted.
    - **It ships only when all of these hold:** every conformance runner replays with no
      difference, except listed limits of the replay; every known difference of behaviour is fixed,
      or is named in the release notes as a change, with the owner's acceptance; every non-vacuity
      row passes on the native gates; eess's own gates and suites pass with zero refusals; each
      measured adopter's suites pass with zero refusals, and their output equals their output on
      the last frozen release after normalising timings, folders and line order; the refusal list is
      published.
    - **The refusal list** names, per dialect, every rule kind, option and view method the engines
      refuse, each with the reason from clause 5 and what to do instead. It is generated from the
      engines' own tables, not written by hand, so it cannot drift from what they refuse. Each entry
      on it is a refusal the owner accepted for the release.
    - **The breaks** the release names beside the refusal list, each decided under the owner's
      delegation of technical choices and accepted with this decision:
      - **eess-mermaid's parser API hands back data** (finding 4591). `parseClassDiagram`,
        `parseErDiagram`, `collectClasses`, `collectRelationships`, `collectEntities`,
        `collectErRelationships`, `parseDirectives`, `validateReferences` and a diagram's `ast` hand
        back plain objects: every member a user reads of langium's nodes (`$type`, names, members,
        relationships, a reference's `$refText`), in langium's order. Langium's own members are
        gone: `$container`, `$containerProperty`, `$containerIndex`, `$cstNode` (and so a node's
        position), `$document`, and a reference's resolver (`ref`, which stock eess never resolved).
      - **How often a hand-written function is called is not promised** (finding 4762). A caller's
        function is handed the same values stock hands it, but the engine may call it fewer times
        than stock's engine did. A function that logs or counts its calls sees the difference; a
        pure function does not.
      - **In what order a hand-written function is called, and which error is reported when several
        throw, are not promised either** (the owner, 2026-12-06; findings 5662, 5663 and 5664).
        Outside the combinations of a caller's predicates, which are exact (clause 17), the engine
        may ask one function over every element before the next, call a function once per distinct
        value, or not at all where its answer is read from a known exact text; when several of the
        caller's functions would throw, the one whose error is reported may differ from stock's.
        Verdicts are identical for pure functions.
    - **A gate to review at the cutover (finding 5161):** `check:bun-load` loads every entry under
      Bun, a runtime no package claims ([ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)
      rule 2). Since the native library loads on its first request, the gate no longer loads it
      under Bun, so it proves only the JavaScript entries. Keep it, extend it to load the library,
      or retire it.
11. **A package claims a platform only where CI checks its library there. Elsewhere, eess does not
    run.**
    - The library is built on the platform it claims, and the conformance runners and a
      load-and-judge check run there, as
      [ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md) requires of a
      runtime.
    - On a platform the package does not claim, the loader refuses every request by "no library for
      this platform". The refusal names the platform it found and the platforms the release claims,
      and the run fails (clause 5). Installing still succeeds, so a project whose CI runs on a
      claimed platform can be installed on another; eess just does not judge there.
    - This is [ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)'s own
      rule, that an excluded feature refuses at once.
    - Every platform is claimed or refused by name before the cutover release (Platforms, below).
12. **What adopters import from `@nielspeter/eess/internal` stays callable.** `applyFixes` and
    `clearRegisteredCaches` keep their names and contracts through the bindings, and
    `clearRegisteredCaches` also clears what the binding holds on the native side.
13. **The native kernel reads a claimed file's waivers from its registered text,** as
    [ADR-024](./024-a-claimed-files-waivers-are-read-from-its-registered-text.md) requires of the
    kernel, or refuses by that reason (clause 5). It never reads the disk for a claimed path.
14. **A host calls the engines in-process, through one seam of strings.** Each host language loads
    one native library: N-API (napi-rs) for Node, a CPython extension (PyO3, `abi3`) for Python. The
    library's whole surface is:
    - `judge(request) -> answer`, both JSON text, and `judge` with a host argument, which the engine
      calls while it judges (the callback of clause 6);
    - `judgeTexts(request, texts) -> answer` (Node), the same request with file texts handed beside
      it as strings and named in the JSON as `{"$text": i}`. The engine puts each text back where it
      is named before reading the request, so every engine reads exactly what `judge` would;
    - `version()`, which names the plan formats the library reads;
    - an opaque handle that keeps loaded projects and corpora between requests, and drops them on
      `clear()` (clause 12).

    A request names its plan format, dialect and operation, and the form of the answers its host reads
    (clause 3), and carries the request that dialect's engine reads. A judged answer is the same bytes the dialect's command line writes. Any
    other answer is a refusal by a reason from clause 5's list, or a fault. The binding code of each
    host forwards strings and reads none. Every dialect's request handling is one library function,
    which the command line, the `serve` link and the bindings all call, so hosts cannot drift from
    each other, and bindings cannot drift from the command line.

15. **A panic never crosses into the host.** The libraries unwind on a panic. The seam catches it and
    answers it as a fault: a finding against the engine, not a refusal (clause 5). A handle that
    faulted refuses every later request until it is dropped. A library never changes its host's
    process state: not the working directory, not a global thread pool's size, and no panic hook
    beyond its own call. A library brings no allocator of its own into its host's process: the
    libraries use the system allocator; only eess's command lines may set one. A library judges on a
    pool of its own, of two threads by default, shared by every handle. A host that knows it runs
    alone passes `threads` when it makes a handle (eess's command lines pass the machine's cores);
    the library reads no environment variable for it.
16. **One library per platform per host, carrying every dialect, published only as checked.**
    - **Node.** One npm package per platform, named in the binding package's `optionalDependencies`
      (napi-rs's convention). Every eess package that judges natively depends on that one binding
      package.
    - **Python.** One `abi3` wheel per platform and no source distribution: a source distribution
      would build on platforms CI never checked (clause 11).
    - **Both.** A loader that finds no library for its platform, or one that does not read its plan
      format, refuses every request by "no library for this platform" (clause 11).
    - **Release.** A tag publishes only artifacts that passed their platform's checks (clause 11),
      from the same workflow run that built them. npm packages are published with provenance and
      wheels by trusted publishing with attestations. Every library file gets a build-provenance
      attestation.
17. **The kernel compiles a caller's combinations; each host only runs the result.**
    - **One definition.** The rules of combining a caller's predicates (call order, short-circuits,
      Kleene's table, `not()`'s refusal, the `kleene` memo, which throw ends the call, and how a
      value that is not a boolean is read) are defined once, in the kernel, as a compiler from the
      predicate tree, for one door (`partition`, `membership` all or any, a root's `test`, its
      `undecided`), to an instruction list of 21 instructions: two calls of a caller's function
      (`U` `undecided`, `T` `test`); six on values (`NEW`, `BOOL`, `NOT`, `MOV`, `SPREAD`, `UNDEC`);
      five jumps (on truthy, on falsy, on being the boolean itself, on a length above 0, always);
      two on the memo (`MGET`, `MSET`); six that end, call or record (`REFUSE`, `RET`, `ADMIT`,
      `END`, `CALL`, `BACK`). Every rule is in which instructions the compiler emits; the list is
      the only thing a back end reads, and the kernel's own evaluation is the compiler plus its own
      run of the list.
    - **The back ends are mechanical.** Each instruction has one meaning in each host's own
      operators, and a back end may hold nothing else: in JavaScript truthiness, `.length > 0`,
      `push(...v)`, `===`; in Python `bool()`, `len() > 0`, `list.extend`, `is`. The memo compares
      elements by identity, never by `==`, which would call the caller's code.
    - **Node runs the list as JavaScript.** The kernel translates it into the source of one function
      per program and door (each instruction one statement, every jump forward to the end of a
      labelled block). A partition's per-element routine is a function of its own, and the list
      names how its elements are walked, as stock walks them (`filter` for a two-valued selection,
      `for…of` for a three-valued one): the host holds one loop per walk, shared by every selection.
      Core loads the source once per program and door with `new Function`, and holds the run on the
      combinator. The text is built from numbers only and carries none of the caller's text, so a
      caller cannot inject code. A process that forbids code generation
      (`--disallow-code-generation-from-strings`) is refused by a named reason (clause 5).
    - **Python runs nothing.** The kernel runs the list itself and calls the caller's functions
      through PyO3, reading each value with Python's operators from Rust. eess-py has no stock to
      match, so the kernel's semantics are eess-py's.
    - **Proof.** The recorded kernel cases from stock (`membership` 210, `partition` 42) replayed
      through the kernel's run of the list; the same cases replayed in Node through the translated
      JavaScript; an instruction-level conformance set (a program, scripted answers, then the
      expected log and answer) replayed by every back end; the stock differential (20,000 random
      trees of impure predicates) run on every change of the compiler or a back end; in Python, the
      kernel cases through the binding and a differential of the binding against the kernel's run.
      Each must agree, and a mutation run of the compiler shows the agreement is not vacuous.

## Platforms

Decided by the owner on 2026-12-02 and 2026-12-03:

- **Claimed:** linux-x64-gnu, linux-arm64-gnu (both at the glibc 2.28 floor, `manylinux_2_28`, the
  floor of Node 20 and later) and darwin-arm64, each built on a native runner.
- **Not claimed:** Windows (dropped: eess does not run on native Windows from the cutover on; eess
  already leaves Windows out ([ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)),
  and a Windows developer using WSL runs the Linux x86-64 library unchanged), macOS on Intel, Linux
  on musl and free-threaded Python. On each, eess refuses by name from the cutover on; musl is the
  first to revisit if an adopter runs eess in an Alpine image.

## What this replaces

| ADR, clause                                                                                                                | Relation                                                                                                                                                                                                                                                                                            | When                                                                                         |
| -------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| [ADR-002](./002-ts-morph-ast-engine.md): ts-morph is the sole AST and type engine                                          | Superseded. Syntax is read by the native engine's own parser. A type read goes to the language's own checker: for TypeScript, a `Program` of the rule's tsconfig, built by the host on the first type read, with the `typescript` package the project resolves (clause 6)                           | At the cutover release. Until then ts-morph remains the frozen engine's                      |
| [ADR-002](./002-ts-morph-ast-engine.md): never the raw `typescript` compiler API (rule `eess/adr002-no-raw-typescript`)    | Superseded by clause 6's confinement: only the host's checker module imports `typescript`. Until the cutover, that module is the rule's one named exception                                                                                                                                         | The rule's row becomes `deprecated` at the cutover release, when clause 6's rule replaces it |
| [ADR-002](./002-ts-morph-ast-engine.md): TypeScript pinned to ts-morph's range                                             | Superseded: the checker uses the project's own `typescript`                                                                                                                                                                                                                                         | `deprecated` at the cutover release                                                          |
| [ADR-002](./002-ts-morph-ast-engine.md), Alternative 3: "Speed is not the bottleneck; type resolution is the hard problem" | Its premise is measured otherwise: in one profiled `check:arch`, 75% of the time was inside the TypeScript compiler, 13% in ts-morph and under 2% in eess-ts, and no dogfood rule uses a type                                                                                                       | Now                                                                                          |
| [ADR-007](./007-isolate-ast-engine-boundary.md) Rule 1: confine ts-morph behind one engine module                          | Superseded: ts-morph leaves the judging path rather than being confined in it. The `pending` row `adr007/ts-morph-confined-to-engine` becomes `deprecated`, not `gated`                                                                                                                             | On acceptance                                                                                |
| [ADR-007](./007-isolate-ast-engine-boundary.md) Rule 2: a batch-first boundary                                             | Kept, and met: a plan crosses to the engine once per rule                                                                                                                                                                                                                                           | Now                                                                                          |
| [ADR-007](./007-isolate-ast-engine-boundary.md), Alternative 2: a native rewrite is rejected                               | Reversed. Its reasons were a Go rewrite with no public checker to link, and the loss of rules as TypeScript tests. A Rust engine needs no compiler internals for syntax; types go to TypeScript's own checker; rules are still written and run as TypeScript tests through the unchanged `.check()` | On acceptance                                                                                |
| [ADR-001](./001-toolchain-node-vitest-eslint-prettier.md): Vitest is the only test runner                                  | Amended: Vitest is the only runner of TypeScript tests; data cases replay under `cargo test`; both run in CI. The toolchain gains a pinned Rust toolchain                                                                                                                                           | On acceptance                                                                                |
| [ADR-011](./011-the-kernels-public-api-is-explicit.md) rule 1, for `TerminalBuilder` and `RuleBuilder`                     | Amended: exported while the frozen engines need them, documented as no extension contract; removing them is a break under rule 4                                                                                                                                                                    | On acceptance; removal at the cutover release                                                |

[ADR-002](./002-ts-morph-ast-engine.md) and [ADR-007](./007-isolate-ast-engine-boundary.md) each
carry a status line pointing here; [ADR-001](./001-toolchain-node-vitest-eslint-prettier.md) and
[ADR-011](./011-the-kernels-public-api-is-explicit.md) an "Amended by" line.

## Why this, and not the alternatives

- **Keep the JavaScript engine and tune it.** The unused-exports change halved `check:arch`
  (17.3 s to 7.8 s, step 1), and a parse cache would help the corpus gates. Neither reaches the
  order of magnitude the native gates measured on this repository, where the cost is the
  type-checked model, not the rules.
- **A facts engine inside eess-ts, with ts-morph behind it.** Built and measured (step 2c): eleven
  import-graph rules went from 1.73 s to 0.58 s, but `arch.rules.ts` only from 3.27 s to 2.75 s,
  because one tree matcher loads the whole project for every rule beside it.
- **Leave the native path to adopter-side hooks.** That is the prototype's arrangement. It needed a
  copy per adopter, three so far, which drift (finding 0305); it broke on a lazy project stand-in
  (0203); it stepped aside silently for an unknown version (0013); and it minted a receipt (0301).
  A seam eess owns is one copy, tested here.
- **A fallback engine, or a native answer with a JavaScript second opinion.** The owner rejected a
  fallback on 2026-12-02. A fallback is a hidden path: an engine behind the engine answers what the
  first one cannot, and nothing in the build shows it; eess exists to give hard feedback to agents,
  who do not read warnings. Two engines are two products: kept side by side, every behaviour change
  lands twice and every difference between them is a bug of one of them; the freeze plus one
  release bounds that cost. A second opinion at run time doubles the cost the decision exists to
  remove, and hides which engine is wrong. The safety is proven once, before release (clause 10).
- **A child process, a `serve` link or a spawn per run in place of an in-process library.** Each
  costs a crossing per synchronous call that `.check()` cannot hide, and a panic there ends every
  later answer (above).
- **A typed surface per host.** The surface stays one function of strings: a second host language
  costs about 50 lines and cannot disagree with the first.
- **Combining a caller's predicates in each host, or asking each call across the seam.** Rules
  written in a host are written again for every host; a crossing per call cannot reach stock's cost
  (above). The kernel's compiled list keeps one definition and runs near stock's cost. An
  interpreter of the list written in TypeScript costs 1 to 5 times stock; with `new Function`
  accepted in core it is not needed.
- **Keep a JavaScript kernel for third-party dialects.** No known adopter subclasses a builder, and
  keeping one means two kernels held identical by hand: the drift the conformance suites exist to
  end.

## Consequences

- **Two languages in the repository.** The prototype's workspace is 34,390 lines of Rust in six
  crates as counted at step 12 (it grew after), and it vendors two patched crates (`regress`, for
  JavaScript's case folding; `markdown`, six parser defects), which eess then owns. Contributors to
  an engine need Rust; contributors to the builders, the binding loader and the views stay in
  TypeScript. [ADR-005](./005-no-any-no-type-assertions.md) binds TypeScript only; the Rust code's
  equivalent rules are the implementing plan's.
- **A Rust toolchain in CI and in development**, the binding matrix per claimed platform, and the
  conformance runners. The conformance job's seven commands took 5 min 48 s on linux-x64, including
  the build, at load 7 to 20 (finding 4251).
- **Prebuilt libraries per platform.** One CI matrix builds, per claimed platform, a Node library and
  a Python wheel from one seam crate, on a runner of that platform. It checks them on a clean runner
  of the same platform and publishes them on a tag. Each library is about 13 MB, about 5 MB
  compressed; it replaces five command lines of 26 MB together.
- **The plan format is a public interface.** It is versioned, and every change to its meaning is a
  release with named dependents (clause 3). It is also what a new host language must emit, so it is
  designed once, for more than JavaScript.
- **One engine.** Until the cutover release the TypeScript engines are frozen to bug fixes, which
  land in both; after it there is one implementation, and the recorded cases are the reference.
  Until the cutover, eess's published packages gain no features, and native-first work waits for
  the release: a long gap to the cutover makes the freeze costly, so the checklist below is the
  schedule, not a wish list.
- **What adopters may feel.** The API does not change, and neither does what a clean run prints.
  Three things do: a rule the engines refuse fails the run, by a reason the published list names in
  advance; a hand-written function that calls a method the view does not answer is refused by that
  method's name; and eess does not run on a platform the release does not claim. The builder
  internals one adopter reads (`_requirements`, `_folders`, `_minLines`) are kept by a
  plan-emitting builder or broken with a changeset.
- **Platforms without a library get no eess.** Every adopter upgrades across a major version;
  whatever the release refuses is named in advance; an adopter whose rule is refused either rewrites
  it or stays on the last frozen release.
- **Memory** is lower natively on every check measured but two CI steps, which the checklist closes
  or the owner accepts (finding 4503). The largest process of any check fell from 8,405 to 4,597 MB.
- **The TypeScript suite shrinks.** Of 6,108 tests, 5,734 are classified as data, 188 retire and 10
  retire with clause 9; 159 become rules over this repository and 10 stay repository gates.
- **Clause 17 in core.** The compiler (about 300 lines) and the JavaScript translator (about 120
  lines) are the kernel's; core's loader is about 30 lines, and the per-call protocol it replaces is
  deleted. With the program in the host, a leaf's `undecided` can be read at each call, as stock
  reads it, and a re-entrant change to the caller's memo is seen as stock sees it (finding 5622).

## The cutover checklist

What must be true before the cutover release is tagged.

1. **The three printed differences are fixed and pinned**: violations written in eess-ts's
   producers' key order, for findings the engine makes and for those the kernel adds (findings 4496
   and 4357); a key a hand-written condition's finding did not have stays absent, not `undefined`
   (finding 4501); a failing `adrEnforcement()` names `adrEnforcement` in its stack, as stock does
   (finding 4502).
2. **Memory.** Both CI steps' peaks are at or below stock's, or the owner has accepted the
   difference by name (finding 4503).
3. **The host side has landed in eess**, through eess's own review: the kernel seam; eess-ts's plan
   hand-over, view, checker and `subjects()`; eess-md's hand-over, callback and documents; builders
   that record their own steps (finding 4281); check options passed as data (finding 4358); the three
   public formatters kept, answered by the native kernel (finding 4360). The JavaScript copies of
   filtering and reporting are deleted. [ADR-005](./005-no-any-no-type-assertions.md)'s cast rule is
   met in the view and the checker. The first adopter's comparison is run again on what landed.
4. **`project()` outside rules** answers `getSourceFiles()` with the views (clause 6).
5. **The binding matrix has run on GitHub and is green**: linux-arm64 and darwin-arm64 built
   natively and run; Node 20 tried; the conformance job run on every claimed platform; the macOS lint
   gate passing; publishing set up (npm trusted publishers, PyPI and a `release` environment).
6. **Every platform claimed or refused by name** (Platforms, above), named in the release notes with
   the last frozen release an adopter on an unclaimed one can pin.
7. **The second adopter's suites** pass on the release candidate with zero refusals, and their
   output equals their output on the last frozen release, including the paths its earlier
   comparison left unproven (finding 0306) and its one hand-written function.
8. **eess's own repository** runs on the release candidate with zero refusals and identical output:
   every gate, the architecture suite with its own matchers, and `check:nonvacuity` with no
   JavaScript answering (the two cross-validation rows re-run, and the four rows that sabotage a gate
   script's text rewritten for a native gate). The gate baselines are re-measured on `main`.
9. **Conformance.** Every runner replays with no unexplained difference; each remaining known
   difference is fixed or named as a change in the release notes; known refusals the release's
   gates reach are ported or are on the refusal list.
10. **Threads.** eess's command lines pass the machine's cores to the library (finding 4300).
11. **The refusal list** is generated, reviewed by the owner and published with the release.
12. **The freeze is in force**, and the last frozen release is named in the release notes as the
    version an adopter pins to stay on the TypeScript engines.

## Open, for the owner

- **Memory, if the investigation cannot close it.** Accept the two CI steps' higher peaks by name,
  or hold the release (checklist item 2).
- **Publishing.** The npm and PyPI accounts, trusted publishers and the `release` environment
  (finding 4251).
- **The refusal list, and any behaviour change, accepted** for the release (clause 10).

## Out of scope

- **Hand-written functions are never translated.** No adopter function is translated into Rust, and
  the engine does not run JavaScript.
- **Host languages.** Each project needs only its own host language. Node, Python and Rust are
  hosts; Python follows clause 14; Rust comes after it, on crates.io, with hand-written functions as
  closures; a Python builder for each dialect is added as Python users need it. None of this is part
  of the cutover, which is about eess's npm packages. (The clause on Python builders is replaced by
  [ADR-027](./027-every-host-language-writes-every-dialect.md), accepted 2026-12-12: every host
  writes every dialect.)
- **A Bun claim** for a package that carries a library:
  [ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md) applies as written.
- **A WebAssembly build, a kept-alive mode, and a facts or parse cache.**

## Enforcement

Checked against the tree of the cutover release, with the TypeScript engines deleted and the
engines' crates, their runners and recorded cases in this repository's `native/` (the owner's
decision of 2026-12-09). A row is `gated` only where this repository's CI runs the mechanism and a
failure blocks: the native jobs of `.github/workflows/ci.yml` (`native-lint`, `native-test`,
`gate-mutations`, `host-replays`, `coverage`) run on every pull request that changes `native/` or
the binding, and block the merge through `native`, which the ruleset requires. What runs only on GitHub's other
runners (the library built and checked on linux-arm64 and macOS, `.github/workflows/native-platforms.yml`)
or only at a tag (`.github/workflows/publish.yml`) has not run yet, so its rows stay `pending` until
its first run. The mutation runs stay a tool run before a release, not a CI job. Core and
other non-`packages/ts` test titles are not resolved by `check:crossval`
([bug 0262](../work/bugs/0262-an-adr-cannot-cite-a-kernel-test.md)), so tests are cited by file.

| Clause                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | Status  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| **1** — one native engine per dialect, on one native kernel; only the cross-validation crate depends on dialect crates                                                                                                                                                                                                                                                                                                                                                   | 1    | a workspace check over the engines' crates (`native/Cargo.toml`); not written                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | pending |
| **1** — judging, reading, parsing and reporting are native                                                                                                                                                                                                                                                                                                                                                                                                               | 2    | met by the cutover release (clause 10); in this tree the TypeScript engines are deleted, which no check here pins apart from the import rules of clause 4                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | pending |
| **1** — a dialect's suffix names the language it checks                                                                                                                                                                                                                                                                                                                                                                                                                  | 5    | governance: this ADR, at review of a new package name                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | manual  |
| **2** — a builder emits a plan; no public export takes a hand-written plan                                                                                                                                                                                                                                                                                                                                                                                               | 2    | a test per builder entry point that its plan validates against the schema, and a surface check that no export takes a plan; neither is built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | pending |
| **3** — one versioned schema; an engine refuses a version it does not read, naming both                                                                                                                                                                                                                                                                                                                                                                                  | 2    | the seam's tests against the schema (`native/crates/eess-seam/tests/seam/plan_schema.rs`, the schema `native/conformance/eess-plan-1.schema.json`), run by `native-test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | gated   |
| **3** — a change to a plan's meaning is released with named dependents                                                                                                                                                                                                                                                                                                                                                                                                   | 3    | `check:release` (`scripts/check-release.mjs`) reads changesets for `packages/<name>/`, and a change to the engine's sources under `native/` as a change to `@nielspeter/eess-binding`, which the kernel pins (`scripts/nonvacuity/bad-release-e2e.mjs` fails it on an engine change with no changeset); the break marker is the author's to write                                                                                                                                                                                                                                                                                                                                                                                                                                                               | gated   |
| **3** — every request of every host says which form of its dialect's answers it reads, and the kernel says none for a dialect that says none (amended 2026-12-30)                                                                                                                                                                                                                                                                                                        | 2    | every request a package's own suite sends from the process its tests run in is watched (what a process they start sends is not, and goes by the same one writer): in Node by `packages/core/tests/support/every-request.setup.ts`, which each package's vitest configuration names, held to see one that says none, and to be named by every suite, by `packages/core/tests/a-request-says-the-form-its-host-reads.test.ts`, run by `npm run test` in CI; in Python by `packages/core/python/tests/support/every_request.py`, which each package's pytest configuration names, held the same way by `packages/core/python/tests/test_requests.py`, run by `py-tests` in CI                                                                                                                                      | gated   |
| **3** — over written forms, an answer that a published host still in range reads neither as on its own engine nor as the new host does fails the build, or is written down with its record (amended 2026-12-30)                                                                                                                                                                                                                                                          | 2    | published releases of each dialect, one for each way of reading its range still admits, answering on the tree's engine as on their own; not built: [plan 1204](../work/plans/1204-published-releases-of-each-dialect-run-on-the-trees-engine.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | pending |
| **3, 5** — an engine answers in the form the host reads, the first where a request says none, and the kernel's code reads it in that form, or the engine refuses by name what that form cannot say (amended 2026-12-30)                                                                                                                                                                                                                                                  | 2    | not built: no engine reads the number, for every dialect has one form; the reason and its test come with the first change that raises a number                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | pending |
| **4** — the seam's package imports no `ts-morph` and no dialect                                                                                                                                                                                                                                                                                                                                                                                                          | 1    | the rule `eess/kernel-no-engine-deps` in `arch.rules.ts` (`@nielspeter/eess` imports no `ts-morph` or `picomatch`), run by `check:arch` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | gated   |
| **4** — no published package contains a JavaScript engine; the command lines and `.check()` keep their signatures                                                                                                                                                                                                                                                                                                                                                        | 3    | a pack check and a comparison of the declaration files with the base ref; neither is built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | pending |
| **4** — the receipt is the engine's, read through the kernel's one constructor                                                                                                                                                                                                                                                                                                                                                                                           | 2    | `scripts/lib/receipt-constructors.test.mjs`, run by `check:family` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | gated   |
| **5** — a refusal names its reason and what to do instead; no refusal names a record a user cannot read                                                                                                                                                                                                                                                                                                                                                                  | 2    | `packages/core/tests/native-seam-no-library.test.ts` (the no-library refusal, its platforms and remedy, and no `ADR-` or "prototype" in a refusal), `packages/core/tests/native-seam-dialect-guard.test.ts`, run by `npm run test` in CI; the closed list as one type in the kernel crate is the engines'                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | gated   |
| **5** — a project that holds a source file that cannot be read is refused by a reason of its own, `source-file-not-read`, and that refusal speaks of no other engine (amended 2026-12-23)                                                                                                                                                                                                                                                                                | 2    | `packages/ts/tests/cli/a-source-file-that-cannot-be-read.test.ts` · `it('fails the check and names the file, the reason and what to do')`, `packages/crossvalidate/tests/a-ts-project-that-cannot-be-read.test.ts`, `packages/core/tests/native-seam-no-library.test.ts`, run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **5** — a refusal fails every run, in every host; on a command line it is a named failure with exit 1 and no stack                                                                                                                                                                                                                                                                                                                                                       | 2    | `packages/ts/tests/cli/cli-refusal.test.ts` (`eess-ts` `check`, `check --watch`, `doctor`, `explain` and `baseline` with no library) and `packages/mermaid/tests/cli/cli-refusal.test.ts` (`eess-mermaid check` and `check --watch`), run by `npm run test` in CI; a Python host test is the engines'                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **5** — nothing downgrades a refusal; a clean run prints what it printed before                                                                                                                                                                                                                                                                                                                                                                                          | 2    | a surface check that no option or environment variable names a refusal mode, and the adopters' comparisons at release (clause 10); not built here                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | pending |
| **5, 15** — a native failure while judging is a fault, never a refusal; a handle that faulted is dropped                                                                                                                                                                                                                                                                                                                                                                 | 2    | `packages/core/tests/native-seam-faulted-handle.test.ts`, run by `npm run test` in CI; the engines' injected-fault tests are the speed workspace's                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| **6** — a hand-written function is called back, handed each element as eess-ts hands it                                                                                                                                                                                                                                                                                                                                                                                  | 2    | `packages/ts/tests/native-unbuilt-callback.test.ts`, `packages/ts/tests/native-unbuilt-matcher.test.ts`, `packages/ts/tests/native-unbuilt-view.test.ts`, run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **6** — the view answers as ts-morph does, or throws by name                                                                                                                                                                                                                                                                                                                                                                                                             | 2    | the recorded view cases replayed against the host's view; not in this repository                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | pending |
| **6** — eess-py hands a function a frozen record of what the file writes of the element (amended 2026-12-23)                                                                                                                                                                                                                                                                                                                                                             | 2    | `packages/py/tests/test_by_hand.py`, `test_a_record_holds_what_the_file_writes`: the record of the functions a file writes, through `check()`, run by `py-tests` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | gated   |
| **6** — in Python, a function of the author's that raises, or answers what its place does not take, refuses the rule or the call by name (clause 5), however it was to end: no element, document or line is passed over for it                                                                                                                                                                                                                                           | 2    | `packages/crossvalidate/python/tests/test_correspondence.py`, over every place a function stands in a `correspondence()` (`test_what_a_function_raises_refuses_the_rule_by_name_at_every_terminal`, `test_cannot_judge_is_no_answer_of_a_correspondence`, `test_an_answer_of_another_kind_refuses_the_rule_and_passes_no_element_over`), and `packages/crossvalidate/python/tests/test_crossvalidate_functions.py` for `entity=` and `extract=`; run by `py-tests` in CI                                                                                                                                                                                                                                                                                                                                        | gated   |
| **6** — type reads go to the checker of the `typescript` the rule's project resolves (eess-ts's own where it resolves none), built only when read                                                                                                                                                                                                                                                                                                                        | 2    | `packages/ts/tests/cli/checker-typescript.test.ts` · `it('a type read is answered by the typescript package the project of the rule resolves')`, and in the same file eess-ts's own `typescript` answering where the project has none, run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| **6** — every enum value that crosses the view is written in the numbering of the adopter's ts-morph, or refused by name (amended 2026-12-15)                                                                                                                                                                                                                                                                                                                            | 2    | `packages/ts/tests/cli/type-flags-numbering.test.ts` · `it('a union is a union by the TypeFlags of a ts-morph whose TypeScript numbers them otherwise')`, and in the same file each enum in and out, the options, each refusal and both anchors; `packages/ts/tests/cli/checker-typescript.test.ts` for the kinds; run by `npm run test` in CI, translating TypeScript 6.0's real numbering in the `ts-morph-28` job                                                                                                                                                                                                                                                                                                                                                                                            | gated   |
| **6** — a value the view answers or takes in is refused by name where eess-ts's command line runs the rule, and the rule file's ts-morph, or a loaded one that no rule file of the run resolves, numbers it otherwise than the project's; one they number alike is not (amended 2026-12-16)                                                                                                                                                                              | 2    | `packages/ts/tests/cli/ts-morph-numberings.test.ts` · `it('a type flag read by a rule file at the root is refused by name')`, and in the same file kinds, options, matchers, an imported condition, preset and tool, a project built by hand and what is not refused, over real ts-morphs 24, 27 and 28; run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | gated   |
| **6** — for a rule run any other way, the same, by every ts-morph the module cache shows loaded (amended 2026-12-16)                                                                                                                                                                                                                                                                                                                                                     | 2    | `packages/ts/tests/cli/ts-morph-loaded.test.ts` · `it('where two ts-morphs that differ are loaded, whichever the rule imports')`, and in the same file each way a rule is commonly run (Node, jiti, a worker, Vitest's pools), which pins that Node keeps an imported CommonJS module in `require.cache`, as Node does not document; run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                | gated   |
| **6** — the same where nothing shows whose constants the rule compares with: an import whose ts-morph another rule file of the run resolves, or the config file or eess-ts itself loaded first; a deferred `.check()`; constants written into the rule's file; a mask whose bits are alike; a ts-morph taken out of the cache, or loaded after a number was read; `NODE_PATH` for a project with no ts-morph; and constants taken from `typescript` (amended 2026-12-16) | 2    | not built: [bug 0742](../work/bugs/0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | pending |
| **6** — the same for ts-morph's own nodes, which eess-ts hands out and does not number (amended 2026-12-16)                                                                                                                                                                                                                                                                                                                                                              | 2    | not built: [bug 0740](../work/bugs/0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | pending |
| **6** — the same-version path's premise: no renumbering in a patch release, and the manifest names the TypeScript carried (amended 2026-12-15)                                                                                                                                                                                                                                                                                                                           | 5    | review at each ts-morph or TypeScript upgrade: the premise is read from the manifest, not checked against the TypeScript the ts-morph loads                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | manual  |
| **6** — a public member ts-morph declares and the view lacks is refused by name, a method when it is called and a property when it is read                                                                                                                                                                                                                                                                                                                               | 2    | `packages/ts/tests/core/view-members.test.ts` · `it('every property ts-morph declares is listed, and answered or refused by name when read')`, over the declarations of ts-morph 27 and 28, and in the same file every method, `in`, and each kind of object the view hands out; `packages/ts/tests/cli/compiler-objects.test.ts` through the command line; run by `npm run test` in CI. A member a ts-morph newer than the tested ones adds is `undefined` until a pull request's CI sees that ts-morph                                                                                                                                                                                                                                                                                                        | gated   |
| **6** — a view is an instance of the class ts-morph makes its node, type, symbol, comment range or project of, in the ts-morph the rule holds, and `constructor` is that class; where eess-ts sees more than one copy a rule may hold, also two of one version, the question is refused by name (amended 2026-12-17)                                                                                                                                                     | 2    | `packages/ts/tests/cli/class-of-a-view.test.ts` · `it('is the class the rule imports, for a node, a type, a symbol, a comment range and a project')`, and in the same file the view beside ts-morph's own object over every class that ts-morph 27, 28 and the installed one export, and each layout that is refused; run by `npm run test` in CI. Not held: a ts-morph eess-ts does not see ([bug 0742](../work/bugs/0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md)); ts-morph's own nodes, which eess-ts hands out ([bug 0740](../work/bugs/0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md)); and a ts-morph newer than the tested ones that gives a kind another class, answered with the old one until a pull request's CI sees that ts-morph | gated   |
| **6** — no member ts-morph types with an enum by name is answered unrouted (amended 2026-12-15)                                                                                                                                                                                                                                                                                                                                                                          | 2    | `packages/ts/tests/core/numbered-members.test.ts` · `it('the view answers exactly the routed enum-typed members of ts-morph')`, which reads ts-morph's declarations one level deep (its reach is noted in the file); run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | gated   |
| **6** — only the checker module imports `typescript`                                                                                                                                                                                                                                                                                                                                                                                                                     | 1    | the rule `eess/adr002-no-raw-typescript` in `arch.rules.ts` reads import edges only, and cannot see `typescript` loaded by `require` (`packages/ts/src/native-typescript.ts`); the rule naming the checker module as its one loader, string forms included, is [bug 0731](../work/bugs/0731-the-raw-typescript-rule-cannot-see-a-typescript-loaded-by-require.md)                                                                                                                                                                                                                                                                                                                                                                                                                                               | pending |
| **7** — every judged case replays in CI; a difference fails; known differences are a ratchet                                                                                                                                                                                                                                                                                                                                                                             | 2    | the conformance runners under `cargo test` (`native-test`, `gate-mutations`) and the host replays through this tree's packages (`host-replays`) in CI, each failing on a difference no decided answer or known entry holds, and on a known entry or a decided answer no comparison uses (`native/conformance/replay/known.rs`, `native/conformance/replay/decided.rs`); the cases of `ts-projects`, whose answers name the lab's machine, stay in the lab (`native/conformance/cases/left-in-lab.json`), and the arm64 and macOS replays run only on GitHub (`native-platforms`)                                                                                                                                                                                                                                | gated   |
| **7** — refused counts are pinned                                                                                                                                                                                                                                                                                                                                                                                                                                        | 2    | each runner prints its cases not judged, by reason; no runner holds the counts to a pinned number                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | pending |
| **7** — a re-recorded or edited case is reviewed and says why                                                                                                                                                                                                                                                                                                                                                                                                            | 5    | review of the case diff                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | manual  |
| **8** — a TypeScript test exists only where TypeScript is under test                                                                                                                                                                                                                                                                                                                                                                                                     | 1    | the test inventory regenerated in CI, failing on a TypeScript test whose class is not in clause 8's list; not built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | pending |
| **8** — a test's class is judged correctly                                                                                                                                                                                                                                                                                                                                                                                                                               | 4    | review of the inventory's diff                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | manual  |
| **9** — the builder classes are no extension contract; the stranger-dialect tests retire                                                                                                                                                                                                                                                                                                                                                                                 | 5    | the stranger-dialect tests are removed from `packages/core/tests` with the release's kernel changeset, and the documentation of `TerminalBuilder` (`packages/core/src/terminal-builder.ts`) and `RuleBuilder` (`packages/core/src/rule-builder.ts`) says they are no extension contract; review of a change that would make them one again                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | manual  |
| **10** — the freeze: the frozen line takes bug fixes only, landing in both engines                                                                                                                                                                                                                                                                                                                                                                                       | 3    | `check:release` refusing a `minor` or `major` changeset for an engine package on the frozen line is not built; review of each fix                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | manual  |
| **10** — one release switches every package and deletes the TypeScript engines; its conditions hold                                                                                                                                                                                                                                                                                                                                                                      | 3    | a release job and a pack check; not built. The release's comparisons with stock are recorded outside this repository                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | pending |
| **10** — a host holds no evaluation of a caller's predicate outside the kernel's text                                                                                                                                                                                                                                                                                                                                                                                    | 1    | an eess-ts rule in this repository's architecture suite, with its non-vacuity fixture; not written                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | pending |
| **10** — the refusal list matches what the engines refuse; the owner accepted it and each behaviour change                                                                                                                                                                                                                                                                                                                                                               | 5    | the list generated from the engines' tables is not built; governance                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | manual  |
| **10** — ts-morph is a peer dependency of eess-ts, no dependency (amended 2026-12-15)                                                                                                                                                                                                                                                                                                                                                                                    | 2    | `packages/ts/tests/cli/ts-morph-unresolvable.test.ts` · `it('the eess-ts manifest declares ts-morph as a peer and no dependency')`, and in the same file every entry of the package and a rule reading nodes and types run with ts-morph unresolvable, run by `npm run test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| **10** — with the adopter's ts-morph installed where npm puts it, a run that reads nodes loads no ts-morph to judge, to view or to check (amended 2026-12-15)                                                                                                                                                                                                                                                                                                            | 2    | `packages/ts/tests/cli/ts-morph-unloaded.test.ts` · `it('with ts-morph hoisted beside it, as npm installs it, a run that reads nodes loads no ts-morph')`, run by `npm run test` in CI on ts-morph 27 (`test`) and 28 (`ts-morph-28`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **11** — a platform is claimed only where CI builds and checks the library there                                                                                                                                                                                                                                                                                                                                                                                         | 2    | `.github/workflows/native-platforms.yml` builds the library on each platform of `packages/binding`'s `napi.targets`, then loads and judges it at the lowest and highest Node and replays the cases there; it needs GitHub's arm64 and macOS runners and has not run yet                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | pending |
| **11** — where no library loads, the refusal names the platforms the release claims, and its list is the binding package's                                                                                                                                                                                                                                                                                                                                               | 2    | `packages/core/tests/native-seam-no-library.test.ts` and `packages/core/tests/native-seam-platforms.test.ts` (the seam's copy of the platforms equals `@nielspeter/eess-binding`'s `napi.targets`, from which the publish job writes its `optionalDependencies`), run by `npm run test` in CI; naming the platform found is the binding loader's (`packages/binding/src/load.cjs`)                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| **11** — every platform is claimed or refused by name before the cutover                                                                                                                                                                                                                                                                                                                                                                                                 | 5    | governance: the release notes list both                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | manual  |
| **12** — `applyFixes` and `clearRegisteredCaches` stay callable on `/internal`, with their contracts                                                                                                                                                                                                                                                                                                                                                                     | 2    | `packages/core/tests/apply-fixes.test.ts`, run by `npm run test` in CI, for `applyFixes`; that `clearRegisteredCaches` empties the native caches is not tested                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | pending |
| **13** — a claimed file's waivers come from its registered text, or the rule is refused by that reason                                                                                                                                                                                                                                                                                                                                                                   | 2    | the kernel cases recorded after a `registerSourceText` call (`native/conformance/cases/kernel`), replayed by the kernel's runner (`native/crates/eess-kernel-native/tests/kernel_cases.rs`) in `native-test` in CI                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | gated   |
| **14** — one seam of strings; a judged answer is the command line's bytes; an answer's keys are written as the engine names them                                                                                                                                                                                                                                                                                                                                         | 2    | `packages/core/tests/native-seam-violation.test.ts` (keys in the answer's order, an absent key absent), run by `npm run test` in CI; the identity with the command line is the engines'                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | gated   |
| **15** — a library brings no allocator into its host; the pool defaults to two threads; the command lines pass the cores                                                                                                                                                                                                                                                                                                                                                 | 2    | a workspace check over the engines' crates (`native/`) and a seam test; neither is written                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | pending |
| **16** — one library per platform, published only as checked, with provenance                                                                                                                                                                                                                                                                                                                                                                                            | 3    | `.github/workflows/publish.yml`: its `publish` job waits on `native-platforms` and publishes the libraries it built and checked, with a build-provenance attestation each, in the environment `release`; it runs only at a tag and has not run yet                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | pending |
| **17** — one definition, compiled by the kernel; each back end only runs it                                                                                                                                                                                                                                                                                                                                                                                              | 2    | `packages/core/tests/undecided.test.ts` runs the combinators through the kernel's compiled JavaScript, run by `npm run test` in CI; the instruction-level set, the Node runner over the recorded cases and the stock differential are not built in this repository                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | pending |
| **17** — a process that forbids code generation is refused by name                                                                                                                                                                                                                                                                                                                                                                                                       | 2    | a test under `--disallow-code-generation-from-strings`; not written                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | pending |
| Rationale: why not tuning, a facts engine, adopter hooks, a fallback, a child process, a typed surface, per-host combinators or a JavaScript kernel                                                                                                                                                                                                                                                                                                                      | 5    | Context; the measurements are in the speed workspace                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | n/a     |
