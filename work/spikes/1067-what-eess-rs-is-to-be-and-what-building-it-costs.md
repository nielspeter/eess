# [Spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md): what eess-rs is to be, and what building it costs

Run 2026-12-28, time-boxed to four hours (it used under one), on `spike-eess-rs`, cut from `main` at 0a22d6525. No
product code. The question has two halves, and the records decide only the first: **Rust as a host** (a Rust project
writes its rules in Rust, for the dialects there are) and **Rust as a subject** (a dialect that judges Rust source). For
each: what it would be, what it costs in tasks of an hour or two, what it needs first, and what is not known; then which
comes first.

**This spike stands on this repository alone.** [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) and [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md) cite an earlier eess-rs spike as lab finding 6216. The
lab it was run in no longer exists, and the finding cannot be read. Nothing here says what it found.

**Answer: build the subject first, and the host after it, as two plans.** A dialect that judges Rust serves a project
today, written in the hosts there are, and this repository's own `native/` is its first case: its crate layering is held
by nothing but review. A Rust host on its own gives a Rust project rules about its Markdown and its diagrams, which the
Python host already gives without Node, and nothing about its Rust. The host is the smaller and the better known: a
builder of 67 lines judged an eess-md rule in process, with a closure called back, in under an hour. It is about 44
tasks as this spike sizes it (no plan has sized it), and about 59 at the rate eess-py's plan grew by, 1.35. The subject
is about 82 tasks as sized here, and about 111 at that rate, and it starts with two spikes, for what an import is in Rust and what plays the oracle are both open. One name
is taken twice: by the family's naming "eess-rs" is the dialect that judges Rust, and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) calls the plan of the Rust
host "the eess-rs plan".

## What the records decide, and what they do not

Decided, for the host:

1. **Rust is a host, and writes every dialect** ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1: "Rust when the eess-rs plan builds it"), from builders
   generated from `native/api/*.json` on one runtime written by hand (clause 2), with "a `Default` options struct in
   Rust" and element views as "`serde` structs".
2. **The builders write the plan and judge it through the seam of strings**, not through the engines' types ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md),
   "Why this, and not the alternatives": a typed API "makes each such host a second contract beside the plan"; "Rust's
   builders write the plan and judge it in process through `judge_with`, with closures as the host"). So a Rust builder
   crate depends on the crate `eess-seam` and speaks `eess-plan/1` to it. It names no engine crate.
3. **A caller's function is a plain closure** ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6: "In a Rust host a function is a plain closure").
4. **Each host's plans are replayed from the recorded cases** ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4), and **what only Node answers is
   refused by name** (clause 5).

**What must be amended before a Rust host is planned.** Three things the design below rests on are not what the records
say, and each is an ADR's to settle:

1. **[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 14** says "Each host language loads one native library", and names N-API for Node and a CPython
   extension for Python. It says nothing of Rust. That a Rust host links the seam as a crate and loads nothing is this
   spike's inference, from [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)'s "in process through `judge_with`".
2. **[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 16** has "one library per platform per host", published "only as checked", and gives that as the
   reason Python has no source distribution. A crate is built from source wherever Cargo builds it, so the inference
   above meets this clause.
3. **[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s "Out of scope" line** says "Rust comes after it, on crates.io, with hand-written functions as
   closures": one clause of a line that says what that decision leaves out. `native/Cargo.toml` and `native/deny.toml`
   say "Shipped through npm and PyPI, never crates.io", and every member has `publish = false`. The records disagree,
   and this spike does not settle it.
4. **[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 6** gives a host "one command for every dialect, `eess check <rule files…>`: it loads rule files".
   The sketch below has no command: it has a function that the adopter's own program calls.

Not decided, for the host: how a Rust project runs a rule file ([proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md), a Draft that was never reviewed); which crates
go to crates.io and under which names; where a crate that is built from source may build ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 16 publishes a
library "only as checked", and gives that as the reason Python has no source distribution); what eess-py's rules are
given of the interpreter when the host is not Python ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)).

Not decided at all: Rust as a subject. No ADR, proposal, plan or spike of this repository speaks of it.

**The name.** `native/README.md` says of the engine crates that "the suffix names the language checked, never the
implementation's": `eess-py` judges Python. The Python host has no name of its own: it is `eess` on PyPI, with `eess-md`
and the others beside it. By that naming `eess-rs` is the dialect that judges Rust, and the Rust host is `eess` on
crates.io. [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) and [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md) use "eess-rs" for the host. Which the name means is the owner's to say.

## Method

- **The generator**: the files of `scripts/api/` counted by what they read, and the Python packages by which files are
  generated. The rows of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) read and sorted into the dialect, the Python host, and the generator.
- **A prototype, thrown away**: a crate outside the workspace that depends on `eess-seam` by its path, with eess-md's
  feature alone. 67 lines of builder: `docs(corpus).that().satisfy(closure).should().have_section("Status")`, the plan
  written as JSON, judged by `Engine::judge_with` with the closure answering the engine's `test` call. One test, over the
  955 Markdown documents of this repository's `work/`. A second test whose closure panics.
- **Builds**, each once, with four jobs on six cores of twelve, at a load of about 7, Rust 1.100.0: the prototype cold
  with an adopter's default `dev` profile; the same with every dialect's feature; the same with the dependencies
  optimised.
- **A rule file as a script**: rust-script 0.36.0, installed into the spike's cache folder, for the open questions of
  [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md); and Cargo's own single-file form asked of Cargo 1.100.0.
- **Publishing**: each crate's sources packed and weighed; the vendored crates' manifests and licence files read; the
  names looked up with `cargo search` on 2026-12-28, reading only.
- **The subject**: a second throwaway program that parses every `.rs` file under `native/crates` that is not vendored
  (497 files, 11.5 MB, tests among them) with two parsers, `syn` 3.0.12 and rust-analyzer's `ra_ap_syntax` 0.0.374, and
  counts what a dialect would read. `cargo metadata` asked of the workspace. rustdoc's JSON and rustc's tree asked of
  the pinned compiler. A standalone rust-analyzer (0.3.3170) asked for its index of one small crate, eess-gherkin's
  engine.
- Nothing of the prototypes is committed, and nothing was wired into the workspace.

## Measured: the host

**What of the Python host is the generator's, and what is Python's.**

| part                                                                                                 | lines | whose                  |
| ---------------------------------------------------------------------------------------------------- | ----- | ---------------------- |
| the extractor, the vocabulary, the recorders, the plan's values (`scripts/api/`)                     | 2,333 | every host's, built    |
| the replay and its law, the recorded rules (`replay.mjs`, `replay-law.mjs`, `recorded-rules.mjs`)    | 773   | every host's, built    |
| the TypeScript replay (`replay-typescript.mjs`)                                                      | 270   | TypeScript's           |
| the Python emitter, its layout, its words, its elements (five files)                                 | 2,463 | Python's: Rust's again |
| the Python replay (`replay-python.mjs`, `replay_python.py`)                                          | 295   | Python's: Rust's again |
| the runtime by hand, one for every dialect (`packages/core/python`, less its two generated files)    | 2,475 | Python's: Rust's again |
| the dialects' hooks by hand: eess-md 344, eess-gherkin 107, eess-mermaid 132, eess-crossvalidate 148 | 731   | Python's: Rust's again |
| eess-py's hook, its roots and its environment                                                        | 1,384 | eess-py's, in Python   |

The descriptions hold, for the dialects a first Rust host would write: the kernel 3 classes, 24 methods, 33 functions
and 25 option shapes; eess-md 10, 45, 54 and 45, with 21 elements; eess-gherkin 1, 3, 2 and 1; eess-mermaid 1, 17, 2
and none; eess-crossvalidate 17 functions and 16 option shapes. Items with overloads, which Rust has none of: 3 in the kernel and
19 in eess-ts. Names that are Rust's keywords once respelt: `type` (eess-crossvalidate), `type` and `fn` (eess-ts).

**The rows of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), sorted** (a reading, not a measurement: a row often holds both a host's work and the
dialect's, and a row is not an hour). Its tables have 120 rows:

| bucket                             | rows | their numbers                                                                                                                                                     | not built                                                                                                                                                 |
| ---------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| the dialect                        | 82   | sections A to D (1 to 45, 92 to 96, 107, 121); of E: 48 to 52, 58, 60 to 62, 97, 104 to 106, 108 to 110; of F: 63, 65, 70 to 74; of G: 112; section I (98 to 103) | deferred to [plan 1062](../plans/1062-eess-py-after-its-first-release.md): 45, 74, 99, 102, 104, 106, 109, 110, 121, and part of 100 and 107; dropped: 96 |
| the Python host                    | 27   | section H (81 to 91); of G: 114, 115, 116, 118; of E: 46, 47, 56, 57, 59, 117, 120; of F: 64, 66 to 69                                                            | deferred to [plan 1062](../plans/1062-eess-py-after-its-first-release.md): 59, and part of 120                                                            |
| the generator, once for every host | 6    | 75 to 80: the six that section G's heading counts                                                                                                                 | none                                                                                                                                                      |
| the engine's, for every host       | 2    | of G: 111, 119                                                                                                                                                    | none                                                                                                                                                      |
| replaced by tasks 81 and 82        | 3    | 53, 54, 55                                                                                                                                                        | never built                                                                                                                                               |

So 27 rows are the Python host's by this sorting, 26 of them built in whole or in part. [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) says, under
"Consequences", "A new host language costs about 10 to 14 tasks". As far as these numbers carry it, Python's took
about twice the higher figure in rows; what they took in hours no record says. If the owner takes this sorting, that
line of [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) wants a dated correction, which is the owner's to make and is not made here.

**The seam is already called from Rust.** `eess_seam::Engine` has `judge`, `judge_texts`, `judge_with` and
`judge_texts_with`; the host is `dyn FnMut(String) -> Result<String, String>`, called on the calling thread. Two of the
seam's own tests drive it with a closure (`native/crates/eess-seam/tests/seam/host_callback.rs`, and `outside.rs` for a
builder class written outside eess-ts). No `unsafe`, no foreign boundary.

**The prototype.**

| what                                                               | measured                                                                                      |
| ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| the plan the Rust builder wrote                                    | the steps eess-md's recorded host-callback case has, its names aside                          |
| the corpus loaded (955 documents), `dev` profile as Cargo gives it | 4.47 s                                                                                        |
| the same, the dependencies at `opt-level = 3`                      | 0.67 s                                                                                        |
| the rule judged, one call back, the closure asked 955 times        | 20 ms unoptimised, 3.6 ms optimised                                                           |
| a closure that borrows and changes a local of the test             | compiles and runs: the host's lifetime is the call's                                          |
| a closure that panics                                              | answered as the engine's fault `panic`; the handle then answers every request `earlier-panic` |

The rule examined 52 documents and found 52: a spike of this repository writes where it stands in its first lines and
not under a heading, so the rule was red, which is what a prototype is asked to show.

**What a first build costs an adopter.**

| build, cold, four jobs                                     | time | the test program | the build folder |
| ---------------------------------------------------------- | ---- | ---------------- | ---------------- |
| eess-md's feature alone, `dev` as Cargo gives it           | 26 s | 182 MB           | 1.4 GB           |
| every dialect's feature, on top of that build              | 42 s | 474 MB           | 4.8 GB in all    |
| eess-md's alone again, the dependencies at `opt-level = 3` | 83 s | 224 MB           | 6.6 GB in all    |

A crate cannot set the profile of the project that depends on it. The workspace's own `dev` profile optimises every
dependency, for the reason its comment gives (9.5 s against 1.4 s for one corpus gate); an adopter gets the engine
unoptimised until the adopter's own manifest says otherwise.

**A dependent does not get the workspace's patch.** `native/Cargo.toml` replaces `regress` with the vendored, patched
copy under `[patch.crates-io]`, and Cargo reads that table from the root of the build only. The prototype without the
table resolved `regress v0.12.0` from the registry; with it, the vendored one. So a crate that depends on the kernel
from outside the workspace is built with the stock regex engine, without the four patches, and says nothing. Nothing
depends on it from outside today.

**eess-seam with one feature** compiles, with three dead-code warnings of its own: only the default set of features is
built by CI.

**A rule file run** ([proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md)).

| way                                                        | measured                                                          |
| ---------------------------------------------------------- | ----------------------------------------------------------------- |
| a test of the adopter's crate (`cargo test`)               | the builds above; then 0.5 s to build an edit, and the run        |
| rust-script, cold (it builds optimised)                    | 77 s                                                              |
| rust-script, the same file again                           | 1.07 s, the run among it                                          |
| rust-script, a second rule file with the same dependencies | 2.0 s: the engine is not built again                              |
| rust-script, an edit to the first                          | 1.7 s                                                             |
| where it keeps the build                                   | `~/.cache/rust-script`, one build folder for every script, 211 MB |
| arguments after the file's name                            | reach the program (`--format json` did)                           |
| the program's exit code                                    | is rust-script's (1 for a red rule)                               |
| Cargo's own single-file form (`cargo rules.rs`)            | refused on 1.100.0: "requires `-Zscript`", a nightly flag         |

**Publishing.**

| crate                                                                     | sources packed, tests left out | licence                                                                               | on crates.io                |
| ------------------------------------------------------------------------- | ------------------------------ | ------------------------------------------------------------------------------------- | --------------------------- |
| `eess-kernel-native`                                                      | 342 KiB                        | MIT (the workspace's)                                                                 | no                          |
| `eess-ts-native`                                                          | 849 KiB                        | MIT                                                                                   | no                          |
| `eess-md-native`                                                          | 542 KiB                        | MIT                                                                                   | no                          |
| `eess-py-native`                                                          | 334 KiB                        | MIT                                                                                   | no                          |
| `eess-seam`                                                               | 101 KiB                        | MIT                                                                                   | no                          |
| `eess-crossvalidate-native`, `eess-mermaid-native`, `eess-gherkin-native` | 55, 51 and 17 KiB              | MIT                                                                                   | no                          |
| `regress`, vendored, 4 patches                                            | 390 KiB whole                  | MIT OR Apache-2.0, both files there                                                   | 0.12.0, without the patches |
| `markdown`, vendored, 10 patches                                          | 215 KiB whole                  | MIT, its file there                                                                   | 1.0.0, without the patches  |
| Ruff's seven crates, vendored at 0.0.23, 11 patches                       | 704 KiB whole                  | MIT; `ruff_unicode_names2` (MIT OR Apache-2.0) AND Unicode-3.0, its three files there | 0.0.25, without the patches |

Each licence is on `native/deny.toml`'s list, and each lets a changed copy be given on with its notice. A crate on
crates.io may depend only on crates that are there, by version: a path into `vendor/` is not taken. So each patched copy
goes there under a name of eess's own, or its patches go upstream first. `cargo search` found no crate named `eess`,
`eess-rs`, `eess-md`, `eess-kernel` or `eess-seam`. The crates' tests read `native/conformance` (143 MB) by a relative
path and cannot run from a packed crate.

## The host: a design

A sketch, against the four amendments listed above: it stands only as far as they are made.

**A crate `eess`, with a feature for each dialect, on `eess-seam`.** `eess = { version = "…", features = ["md"] }` in
`[dev-dependencies]`, and rules in `tests/architecture.rs` (a sketch: no name in it is decided):

```rust
#[test]
fn every_adr_has_an_enforcement_section() {
    let adrs = eess::md::corpus("adr/*.md");
    eess::md::docs(&adrs)
        .should()
        .have_section("Enforcement")
        .rule("adr/enforced")
        .because("a decision says what holds it")
        .check();
}
```

- **Generated**, by a Rust emitter beside Python's: each step class a struct, so that a wrong chain does not compile;
  options as `Default` structs; the docs as rustdoc; the element views as `serde` structs. The generated files are
  checked in and held by `check:api`, as Python's are.
- **By hand, once**: the runtime (the chain, the plan's values, asking the engine, the terminals, the dispatcher of the
  engine's calls) and a hook for each dialect. Python's are 2,475 and 731 lines.
- **A caller's function** is `impl FnMut(&MdDocument) -> bool`, kept boxed by the rule and named in the plan by its
  number; the dispatcher answers the engine's call on the calling thread. A panic of the author's is caught at the
  dispatcher and answered as what the function threw, so that the handle is not taken for a faulted engine.
- **`.check()` panics with the kernel's report**, which fails the test ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 6).
- **A rule file is a program of the adopter's**: `fn main() { eess::main(rules()) }` in a test target without the
  harness or in a `[[bin]]`, printing the kernel's report and exiting with its code. It is not [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 6's one command: a
  compiled host has nothing that loads a rule file, and whether a function may stand for the command is that clause's to
  say. rust-script runs the same file
  (measured above) and is documented, not depended on.
- **Refused by name**: `mermaid_parser()` and a type read, as in Python ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 5).
- **First set**: the kernel, eess-md, eess-gherkin, eess-mermaid and eess-crossvalidate, which is Python's first set
  less eess-py. eess-ts's builders wait for what Python's wait for ([plan 1062](../plans/1062-eess-py-after-its-first-release.md), "Out of scope": its syntax-only views and
  its argument checks in the engine). eess-py's wait for a decision on who reads the interpreter. Both are named in
  `check:api`'s `NOT_YET` with their home, as the gate requires.

### Its size

44 tasks, as this spike sizes them: no plan has. The phases are as [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) has them, and a cell says what a phase
holds, not each of its tasks:

| phase                                | tasks | what                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------ | ----- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A. What a dependent of the seam gets | 5     | the patched `regress` reaches every dependent, with a test built from outside the workspace; each feature of `eess-seam` alone built and tested; a spike on panics (the author's, and a host built to abort); a spike on where the crates may build; the build of the first                                                                          |
| B. The emitter                       | 8     | Rust's spelling and layout; the kernel's chain and eess-md's classes as types; option shapes; values (patterns, numbers, a corpus); exported functions, presets and the kernel's overloads; rustdoc in Rust's words; the three small dialects; `check:api` with Rust among its hosts                                                                 |
| C. The runtime                       | 9     | the chain and the plan; asking the engine, a handle for each depth; the terminals; the dispatcher in two parts; the views; eess-md's hook; the other three hooks; the engine's words in Rust's spelling                                                                                                                                              |
| D. Running                           | 5     | the one command as a function; rule-file findings, filters and baseline; [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md)'s two entries held equal; many test threads on one reporting handle; a notice when the engine is unoptimised                                                                                        |
| E. Proof                             | 7     | the replay of eess-md's recorded rules as one compiled program; the replay of the others; the recorded host calls through the builders; wrong chains as `compile_fail` doc tests; every field a view is sent; this repository's corpus rules in Rust with a planted violation of each dialect; the fixtures of the new gates                         |
| F. CI, publishing, documents         | 10    | a job on an image with Rust alone; the targets and compiler versions claimed; the manifests; the vendored copies under eess's names; `cargo package` of each crate; versions and `check:release`; the publishing workflow; the notices; `docs/rust.md`; [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)'s rows and the done run |

**The rate.** [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) was accepted with 74 tasks and closed with 117 by its own count ("The total"; its tables
have 120 rows, the three replaced ones among them). 17 of the 117 are sections G and H, which the amendment that came
with [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) added: a decision about scope, not growth. What its reviews, its audit and its trials added is the rest:
(117 − 17) / 74 = 1.35. At that rate 44 become about 59. A decision about scope such as that amendment would add to it,
and no rate foresees one.

### What it needs first

1. [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md) reviewed and ruled, by the proposals' own lane: it holds the one question of the host no record answers.
2. The four amendments listed under "What must be amended before a Rust host is planned": [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clauses 14 and 16
   and its "Out of scope" line, and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 6, which was amended once before, for task 82.
3. The owner's account on crates.io and the names.
4. Nothing of [plan 1062](../plans/1062-eess-py-after-its-first-release.md): the generator's six tasks are built.

### What is not known

- How long the replay takes as a compiled program, and how many of the recorded rules Rust's types can write.
- What a host built with `panic = "abort"` gets: [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 15 has the library unwind, and a loader refuses one that
  does not. Here the adopter's profile decides.
- Whether a crate built from source may build where CI checked nothing ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 16, [ADR-020](../../adr/020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)), or refuses to compile
  there.
- How the crates' versions move with changesets, which today move npm's and PyPI's.
- eess-py's rules from Rust: [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) has the Python builder read the interpreter. A Rust host would start one, or refuse.

## Measured: the subject

**The parsers.** Both read all 497 files with no error.

| parser                                     | licence           | what it gives                                                                                                                                        | here                              |
| ------------------------------------------ | ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| `syn` 3.0.12                               | MIT OR Apache-2.0 | a tree of one file; no comments; a file with an error is no tree; no names resolved                                                                  | 0.95 s on one thread              |
| `ra_ap_syntax` 0.0.374                     | MIT OR Apache-2.0 | a lossless tree with comments; recovers from errors; reads an edition; no names resolved; a release a week, no promise of stability; wants Rust 1.98 | 1.07 to 1.21 s, the walk among it |
| `ra_ap_hir`, `ra_ap_ide` and their loaders | MIT OR Apache-2.0 | rust-analyzer as a library: names, macros, `cfg`, types. It runs Cargo and the project's build scripts and procedural macros                         | not built here                    |
| `tree-sitter-rust` 0.24.2                  | MIT               | a tree; a grammar in C, which needs a C compiler to build; no names resolved                                                                         | not built here                    |
| rustc's own crates                         |                   | everything, on a nightly compiler only                                                                                                               | the workspace pins a stable one   |

The two that were run agree on every count taken: 2,962 `use` items, 638 modules (456 in files of their own, 182
inline), one `unsafe` block, 17,631 macro calls and 7 `macro_rules!` definitions.

**What a dialect would read in `native/crates`.**

| what                                          | count                          |
| --------------------------------------------- | ------------------------------ |
| `use` items                                   | 2,962, of them 179 with a glob |
| paths in expressions and types                | 241,877                        |
| method calls                                  | 80,216                         |
| attributes that name `cfg`                    | 364                            |
| macro calls, and of them in an item's place   | 17,631, and 23                 |
| source inside a macro call's brackets         | 1.37 MB of 11.48 MB (12%)      |
| `.unwrap()` and `.expect()`, tests among them | 3,417                          |

**What Cargo says.** `cargo metadata --offline` answered in 0.19 s, 970 KB: 220 packages, the 10 members, each member's
targets with their kind and file (a library, a program, a test, an example), the edition, the features, and the
dependencies resolved, with renames and kinds. It runs no build script. The members' graph it gives is the layering
this repository means: the kernel depends on no member; eess-ts, eess-md, eess-mermaid, eess-gherkin and eess-py on the
kernel alone; eess-crossvalidate on four dialects; the seam on all; the two host libraries on the seam alone.

**What the compiler says, on the pinned stable toolchain.** rustdoc's JSON is refused ("the -Z unstable-options flag
must be passed"), and so is rustc's tree (`-Zunpretty`: "only accepted on the nightly compiler"). What a stable rustc
says of a name is whether the crate compiles.

**rust-analyzer's index.** `rust-analyzer scip` over eess-gherkin's engine (1,687 lines, 14 files with its tests) took
113 s of wall time and 5.5 minutes of CPU, the kernel and the standard library analysed with it, and wrote 675 KB. Each
occurrence names what it resolves to by crate and path: `std … path/impl#[Path]new().`, a method by its type
(`core … f64/impl#[f64]abs().`), a field (`std … process/Output#status.`). It needs no nightly compiler. It logged
"Encountered enclosing definition with no name" for some modules.

## The subject: a design

**A dialect, `eess-rs` by the family's naming: an engine crate on the kernel, rules written in every host from one
description, as eess-py is.**

- **The parser: `ra_ap_syntax`, from crates.io as eess-ts takes oxc.** It keeps comments, which waivers and a
  `// SAFETY:` rule need; it gives a tree for a file with an error, which is then a finding and not a crash; and it is
  the grammar the oracle below reads with. `syn` loses comments and gives nothing for a broken file. Its weekly
  releases with no promise of stability are the cost: a pin, raised on purpose.
- **What an import is.** Not a `use` alone: a path anywhere names code (241,877 against 2,962 above), so an edge is a
  path that resolves to an item of another module or crate, wherever it stands: a `use` tree with its groups, globs and
  renames; a path in an expression, a type, a pattern or an attribute; a macro's own name; `extern crate`. A `mod`
  declaration is the tree, not an edge. A `pub use` gives two answers, where the name was written and where the item
  is defined, and a rule matches either, as [ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)
  has a heritage clause match "as written or resolved".
- **Between crates the answer is Cargo's, and exact.** A crate uses only what its manifest names. The host asks
  `cargo metadata` and sends it as data, as [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) has the Python builder send what the interpreter knows: the engine
  runs no Cargo and reads no configuration. A host on a machine without Cargo refuses by name.
- **Inside a crate the engine resolves as rustc's name resolution does, over data**: the module tree, `use` to a fixed
  point, globs, re-exports, the preludes, `self`, `super` and `crate`, and for a glob or a re-export of another crate,
  that crate's sources where Cargo says they lie.
- **Source as written** ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7's rule for Python): every `cfg` branch is read, and an edge carries the `cfg`
  it stands under as a fact, so that a rule may leave test code out. `#[cfg(test)]`, `#[test]` and Cargo's test,
  bench and example targets are what "outside tests" means.
- **Declined by name, never a pass** ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s way, and
  [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)'s "cannot judge"), where only the compiler
  knows:
  - an item a macro makes: a `macro_rules!` that expands to items, a derive, an attribute macro, `include!`;
  - a method call's target and a trait's implementation, which need the types: a third as many as the paths above;
  - a `cfg` a build script sets, and code a build script writes;
  - a path into a macro call's brackets, read as tokens: 12% of the source here. What is read of them is the second
    spike's question.
- **The oracle.** eess-py's is CPython's `ast` and an evaluator in Python. For Rust, three, each for what it can say:
  for the tree, a second parser (`syn` against `ra_ap_syntax`: they agreed on every count here); for the crates' graph,
  `cargo metadata`, and rustc's own lint of a dependency no code uses; for a path's meaning, rust-analyzer's index,
  which is not rustc but is the only independent resolver a stable toolchain has. At 113 s for the smallest crate it
  is a recorder's tool, run to record cases, not a step of every pull request.
- **The first rule set**: `crates()` that do not depend on a crate, in layers; `modules()` that do not import a module,
  in layers, free of cycles; `calls()` that do not call a path (`std::fs::read`) or a method by its name (`unwrap`,
  `expect`), outside tests; `unsafe` blocks, functions and implementations, with or without a `// SAFETY:` comment;
  macros by name (`panic!`, `todo!`, `dbg!`); attributes (`#[allow]` never, `#[expect]` with a reason); what a module
  makes public.

### The dogfood case: `native/`

| rule held today                                                                              | by                              | eess-rs could hold it                                                                |
| -------------------------------------------------------------------------------------------- | ------------------------------- | ------------------------------------------------------------------------------------ |
| the kernel names no dialect; a dialect names the kernel alone; the seam alone names them all | review of the manifests         | yes, exactly, from Cargo's graph: the rule no gate holds today                       |
| no `unsafe` (`unsafe_code = "deny"`)                                                         | rustc                           | yes, by syntax; rustc is exact already                                               |
| an `unsafe` block carries a `// SAFETY:` comment                                             | review (`CLAUDE.md`)            | yes: the parser keeps comments                                                       |
| no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!` outside tests             | clippy                          | by name, not by type: any method named `unwrap` counts                               |
| never `#[allow]`; an `#[expect]` says why (76 in the crates' `src`)                          | clippy (`allow_attributes`)     | yes, exactly                                                                         |
| the disk is read only through the read's door (48 denied methods, in 6 modules)              | clippy (`disallowed_methods`)   | a call written as a path, yes; `path.exists()` needs the type: no. It stays clippy's |
| two denied types                                                                             | clippy (`disallowed_types`)     | yes, by the path's resolution                                                        |
| a rule id is spelt in one module only (`tests/rule_ids.rs` of eess-md's engine)              | a test that reads the sources   | yes: a literal by its pattern, outside a module                                      |
| every read of the environment names a listed variable (`env_read.rs` of the seam)            | a test that reads the sources   | yes: a call by name with its literal argument                                        |
| a function's length, its complexity                                                          | the ratchet's curated lints     | length yes; complexity and the casts need clippy                                     |
| duplication, licences, coverage, mutants                                                     | jscpd, cargo-deny, the ratchets | no: not a dialect's                                                                  |
| no cycle between a crate's modules                                                           | nothing                         | yes; new                                                                             |

It would not replace clippy: where a rule needs a type, clippy has it and eess-rs declines. What it adds is the layering
and the module rules that nothing holds, in the family's one report with the family's evidence.

### Its size

82 tasks, as this spike sizes them, a cell again saying what a phase holds and not each task:

| phase                              | tasks | what                                                                                                                                                                                                                                                                                                                                        |
| ---------------------------------- | ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A. The engine crate and its parser | 8     | the crate; the parser pinned; a file read through the kernel's door; a broken file as a finding; depth and size bounded ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)); editions; the lexer of a waiver's comment ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md))             |
| B. The facts                       | 12    | the module tree; `use` trees; paths; items and what is public; functions; calls of both forms; `unsafe`; attributes and `cfg`; macro calls and their tokens; comments; what is test code; literals                                                                                                                                          |
| C. Resolution                      | 16    | Cargo's data and its schema; the crates' graph, renames and the extern prelude; names inside a crate in four parts (the tree, `use` to a fixed point, globs and re-exports, the preludes); other crates' sources; `cfg` as a fact; each thing declined, by name; the oracle's recorder; the comparison over real crates, its causes counted |
| D. Rules on the facts              | 20    | seven subjects; the filters; the conditions of the first rule set; layers; cycles with their identity; exclusions; the empty selection; "cannot judge"; the receipt and what was examined; the sentence of a rule                                                                                                                           |
| E. The builders, in every host     | 12    | the description as the source; Python's builder from the emitter there is; what a host asks of Cargo, and its refusal without one; a hand-written predicate's records; the type tests; the fail-closed criteria as tests; the command line                                                                                                  |
| F. CI, publishing, documents       | 10    | the jobs; the wide comparison; the ratchets; `native/`'s own rules in CI; the documents; the done run                                                                                                                                                                                                                                       |
| G. Aligned with the family         | 4     | the kernel's terminal, its rule-file findings, its dead-glob diagnosis, a cycle's identity: eess-py's audit found these late, so they are counted from the start                                                                                                                                                                            |

At the rate derived above, (117 − 17) / 74 = 1.35, 82 become about 111. Resolution is the least known
part, as the builder was for eess-py.

### What it needs first

1. **A proposal**, by the proposals' own lane, as eess-py had
   [proposal 016](../proposals/promoted/016-eess-py-a-python-dialect.md): it adds public API to every host.
2. **Two spikes, two hours each**, before a plan is sized for good:
   - the facts and the names of `native/crates` against rust-analyzer's index: of the paths, how many resolve alike,
     and each cause of a difference counted;
   - `cfg` and macros over a set of real crates: what share of the edges stands under a `cfg` or inside a macro call,
     and what reading the tokens of a macro call gives.
3. **An ADR**, the one [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) is for Python: what the host reads from Cargo, and what is declined by name.

### What is not known

- Whether the engine's own resolver can agree with rust-analyzer's on real crates, and at what size of code.
- What rust-analyzer's index costs on a large workspace: 113 s for the smallest crate here, its dependencies with it.
- How often a rule would be "cannot judge" on real code for a method call or a macro.
- What a pin of `ra_ap_syntax` costs to raise: it has a release a week and promises nothing between them.
- What a TypeScript or Python host does for a Rust project on a machine without Cargo. A refusal is assumed.

## The order

**The subject first; the host after it; each a plan of its own.**

- **The host alone serves little that is new.** What it judges, the Python host judges today from PyPI with no Node. A Rust
  project would install it for its documents and still have nothing to say about its Rust.
- **The subject alone serves at once**: rules about Rust written in Python or TypeScript, and this repository is such a
  project. [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 then asks for the dialect in every host there is, which are the two that exist.
- **Together they are what a Rust project wants**: rules about its Rust, in Rust, with Cargo alone. The host is the
  shorter and the surer, so it is the one to do second: when it comes, the dialect is one more description for its
  emitter.
- **The other order** has one thing for it: the host is decided, small and proven by a prototype, and would be done in
  a few weeks. If the owner wants a release soon over a use soon, it is the host first.
- **Not both at once**: the subject's first weeks are spikes and a proposal, and the host's publishing touches every
  engine crate's manifest.

## The decisions

**The records make these** (each can be overruled, as any ADR can):

- Rust's builders are generated, write the plan, and judge through the seam of strings ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clauses 2 and 4).
- A closure is the caller's function ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6).
- The replay holds Rust's plans to the recorded ones; type reads and `mermaidParser()` are refused ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clauses 4
  and 5).
- A combination of a host and a dialect that is not built is named with its home ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1, `check:api`).
- Whatever a dialect cannot judge is a cause and never a pass ([ADR-009](../../adr/009-agent-first-failure-surfaces.md),
  [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)).

**Not the records', and listed above as what must be amended first:** that a Rust host loads no library, that it is
published on crates.io, and that a function stands for the one command.

**The owner's:**

1. **Which half, and when**: the order above is a recommendation, and both wait behind [plan 1062](../plans/1062-eess-py-after-its-first-release.md) or not.
2. **What "eess-rs" names**: the dialect, by the family's naming, or the host, as [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) wrote it.
3. **Whether Rust as a subject is wanted at all.** No record asks for it.
4. **A new registry**: an account on crates.io, its publishers, and the names (`eess` and the engine crates).
5. **Which crates are published**: about 18 if each is one (the host's, eight of the engine's, nine vendored); fewer
   if the patches go upstream. Each is a name to keep and a version to move.
6. **The vendored copies under eess's names** on a public registry: the licences allow it; whether eess wants its
   name on a copy of `regress`, `markdown` and Ruff's parser is taste.
7. **New crates** in the lock for the subject: `ra_ap_syntax` and what it brings.
8. **Where a crate built from source may build**: only where CI checked it, by a refusal to compile elsewhere, or
   anywhere Cargo builds it. [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 16 was written for libraries that are built before they are published.
9. **The compiler version the crates claim**: the workspace pins 1.100, and an adopter's may be older.
10. **[proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md)'s ruling**, and with it whether `cargo test` alone is the entry or a program beside it.

## Risk

- Every time is one run, at a load of about 7, with four jobs: a build on an adopter's machine differs.
- The sizes are counts of rows not yet written. The rate they are multiplied by is one plan's.
- The sorting of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s rows into dialect, host and generator is this spike's reading: a row often holds both.
- The prototype wrote seven steps by hand. It shows that the seam, the closure and the plan work from Rust, and nothing
  about the emitter, which is where Python's host took its time.
- The parsers were run over this repository's own Rust, written under its own lints: no procedural macros of its own,
  one `unsafe` block, 23 macro calls that make items. Other crates lean on macros far more.
- rust-analyzer's index was read as text, not decoded: what it resolves was seen, how completely was not counted.

## Not measured

- The replay as a Rust program, and Rust's type-level tests.
- macOS, Windows and arm64; a compiler older than 1.100.
- `cargo package` and `cargo publish --dry-run` of any crate: each manifest has `publish = false` and paths without
  versions.
- A resolver of the engine's own: no name was resolved by this spike's code.
- `tree-sitter-rust` and rust-analyzer as a library: neither was built.
- A Rust project other than this repository.

## Artefacts (outside the repository)

The prototype host, the two rule scripts, the parser probe, Cargo's metadata, the standalone rust-analyzer and its
index, rust-script and their build folders were kept in a cache folder outside the tree while the spike ran, and were
deleted at its end. None is committed.
