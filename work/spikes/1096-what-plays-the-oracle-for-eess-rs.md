# [Spike 1096](./1096-what-plays-the-oracle-for-eess-rs.md): what plays the oracle for eess-rs

Run 2026-12-28, time-boxed to two hours, together with
[spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md) (the two share one probe and
used about forty minutes between them), on `proposal-eess-rs`, cut from `spike-eess-rs` at a384a3016. No product
code. It is the second of the two spikes [spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) asked
for, and evidence for [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md). eess-py's answers exist
twice: the engine's, and an evaluator's in Python over CPython's own `ast`, compared by recorded sets
([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), "The proof"). The question: what
is the second answer for Rust? For each candidate: what can it state about the forms of
[spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md), on which toolchain, how
long does it take, and is its output stable enough to record cases from?

**Answer: two oracles, each for what it knows exactly, and a recorder in Python.** `cargo metadata` is the oracle of
crates, targets, features and renames: Cargo's own answer, in a versioned format, in 0.13 s. rust-analyzer's index (its
`scip` command, a standalone binary on the stable toolchain) is the oracle of what a path names: it states the crate, the
module and the item for every name it resolves, macro expansion included, and two runs over one tree gave the same 84,840
occurrences. It indexed this repository's whole workspace in 106 s, not the 113 s for each crate that
[spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) feared: the cost is the standard library and the
dependencies, once. It has three limits a recorder must know: it answers for one configuration (it has 67 of rustix's 461
files), it runs the project's build scripts and procedural macros, and its command promises no stability. The compiler's
own outputs need a nightly flag on every toolchain, and only one of them (MIR) states what the index does not: the target
of a method call, as unstable text. rustdoc's JSON states items and public re-exports and nothing of a function's body.

## Method

- On this repository's `native/` (10 crates, 220 packages) and on the three projects of
  [spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md) (ripgrep, tokio, rustix),
  Rust 1.100.0, four jobs, at a load of 5 to 8.
- **`cargo metadata`** asked plainly, with `--all-features`, with `--no-deps`, with `--offline`.
- **rust-analyzer** 0.3.3170, the standalone binary of its latest release, `rust-analyzer scip <workspace>` with four
  threads, each with a build folder of its own outside the tree. The index was read by 84 lines of Python (the wire
  format of its five fields that matter), and compared occurrence by occurrence with the throwaway resolver of
  [spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md). ripgrep was indexed twice.
- **The compiler**: `-Zunpretty=expanded`, `hir`, `hir-tree`, `thir-tree` and `mir`, and rustdoc's
  `--output-format json`, for eess-gherkin's engine (the smallest crate) and rustdoc's for the kernel. **No nightly
  toolchain was installed.** The pinned 1.100.0 was run with `RUSTC_BOOTSTRAP=1`, which makes a stable compiler accept
  the nightly-only flags: what was measured is what those outputs hold and cost, on this compiler's version of their
  formats, not a nightly's.
- Not run: rust-analyzer as a library (`ra_ap_hir`), rustc's own crates, `tree-sitter-rust`.

## Measured

**What each candidate states.** "Yes" is read from its output; a number is a count from it.

| form ([spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)) | `cargo metadata`                           | rust-analyzer's index                                                                 | rustdoc's JSON                                            | `-Zunpretty=mir`                 | `-Zunpretty=expanded`   |
| ---------------------------------------------------------------------------------------------------- | ------------------------------------------ | ------------------------------------------------------------------------------------- | --------------------------------------------------------- | -------------------------------- | ----------------------- |
| an edge between crates, its kind, rename, target                                                     | yes, exact                                 | by what code names                                                                    | the crates a crate links                                  | no                               | no                      |
| a feature and what it turns on                                                                       | yes                                        | no                                                                                    | no                                                        | no                               | no                      |
| a `use` leaf, a path in code: crate, module and item                                                 | no                                         | yes, each segment at its place                                                        | no                                                        | callees only                     | as text, unresolved     |
| a re-export, as written and as defined                                                               | no                                         | as defined; the written crate is the segment before it                                | public ones: its source text and target (9 in the kernel) | no                               | as text                 |
| a private `use`                                                                                      | no                                         | yes                                                                                   | no                                                        | no                               | as text                 |
| a glob import's names                                                                                | no                                         | each use of a name it brought                                                         | public ones                                               | no                               | no                      |
| `#[path]`, the module tree                                                                           | each target's root file                    | yes (a symbol holds its module path)                                                  | yes, by spans                                             | no                               | flattened into one text |
| what a macro makes                                                                                   | no                                         | yes                                                                                   | items, yes                                                | yes                              | yes                     |
| a path in a macro call's tokens                                                                      | no                                         | yes, where the expansion keeps it                                                     | no                                                        | after expansion                  | after expansion         |
| a method call's target                                                                               | no                                         | yes (141,549 occurrences of methods and associated functions in `native`'s own files) | no                                                        | yes, with the type and the trait | no                      |
| both sides of a `cfg`                                                                                | every declared dependency, with its target | no: one configuration                                                                 | no: one                                                   | no: one                          | no: one                 |
| a primitive type's name (`u32::MAX`)                                                                 | not its matter                             | no occurrence                                                                         | yes                                                       | yes                              | as text                 |

**What each costs and needs.**

| candidate                          | toolchain                                     | time, `native`                                                      | memory | output                                                       | runs the project's code             |
| ---------------------------------- | --------------------------------------------- | ------------------------------------------------------------------- | ------ | ------------------------------------------------------------ | ----------------------------------- |
| `cargo metadata`                   | stable; `--format-version 1`                  | 0.13 s; 0.03 s with `--no-deps`                                     | small  | JSON, 971 KB                                                 | no                                  |
| rust-analyzer's index              | stable; a binary of its own, a release a week | 106 s wall, 337 s of CPU                                            | 4.1 GB | SCIP (a protobuf), 77.6 MB                                   | build scripts and procedural macros |
| rustdoc's JSON                     | a nightly flag (`-Zunstable-options`)         | 0.24 s for the smallest crate, after 26 s to check its dependencies | 184 MB | JSON, `format_version` 61; 312 KB, the kernel 5.6 MB         | to compile                          |
| `-Zunpretty=mir`                   | a nightly flag                                | 0.29 s, after the same 26 s                                         | 145 MB | text, 436 KB, 14,421 lines                                   | to compile                          |
| `-Zunpretty=expanded`, `hir`       | a nightly flag                                | 0.13 s and 0.15 s                                                   | 86 MB  | Rust source as text, 53 KB and 86 KB                         | to compile                          |
| `-Zunpretty=hir-tree`, `thir-tree` | a nightly flag                                | not timed                                                           |        | a debug print, 11.6 MB and 24.0 MB for 1,687 lines of source | to compile                          |

rust-analyzer over the other three: ripgrep 13.9 s and 1.1 GB (9.3 s the second time), an index of 8.8 MB; rustix 6.1 s
and 0.85 GB, 0.8 MB; tokio 30.5 s and 2.3 GB, 23.0 MB.

**`cargo metadata`.**

- It lists a package's **declared** dependencies (`packages[].dependencies`: name, rename, kind, `optional`, `target`)
  and, apart from them, the graph it **resolved** for the features asked (`resolve.nodes[].deps`). An optional
  dependency that no asked feature turns on is in the first and not in the second: 3 in ripgrep, 6 in tokio, 2 in
  rustix, none in `native`. A rule about what a crate may depend on means the first.
- It gives each target's kind and root file, the edition, the features and what each turns on, and for a dependency
  the path of its manifest, which is where its source lies.
- **It may want the network.** Asked of tokio and of rustix it downloaded 32 and 38 packages that their locks name
  and the machine did not hold; with `--offline` it refused ripgrep's `--all-features` by name ("failed to download `arbitrary v1.5.0`"),
  and the probe's own until `--filter-platform` left Windows out. It runs no build script
  ([spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md)).

**rust-analyzer's index.**

- **Each occurrence names what it resolves to**: the package, its version, the kind of target, the modules and the
  item, as `rust-analyzer cargo eess-kernel-native 0.1.0 lib/door/plain().`, and a name of the standard library by the
  crate that defines it (`alloc … lib/collections/btree/map/BTreeMap#` for `std::collections::BTreeMap`).
- **It agreed with the reader.** Where the throwaway resolver was exact and the index answered, in `native`: the same
  module and item 48,921 times, the same exported macro 741 times, another module or item never
  ([spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md), "Against rust-analyzer's index").
  It answered 330 segments the reader declined there, and 10,702 in tokio: it expands macros.
- **Two runs agree as sets, not as bytes.** ripgrep twice: two files with different hashes holding the same 84,840
  occurrences, the 27,223 local ones too.
- **One configuration.** It has 677 documents for `native` (the vendored crates among them), 103 of ripgrep's 105
  files, 710 of tokio's 824 and 67 of rustix's 461. A name under a `cfg` that is off on the recording machine has no
  occurrence. Its `--config-path` takes Cargo settings (features, a target); indexing once for each configuration was
  not tried.
- **It runs code.** Its log for `native` names 32 build scripts run and 16 procedural macros built (`serde_derive`,
  `pyo3-macros`, `oxc_ast_macros` and the rest): a recorder runs them on the recording machine. eess never does.
- **It promises nothing.** Its own help says: "Subcommands and their flags do not provide any stability guarantees
  and may be removed or changed without notice." The index's format is SCIP's, which is another project's; the binary
  has a release a week.
- **It is silent on a primitive type's name**, and it logged "Duplicate symbol" for an example of rustix's.

**rustdoc's JSON.** For each item its kind, its span, its visibility and its links by id, and for the crate a table from
id to crate and path (1,203 paths for eess-gherkin's engine, 46 crates). With `--document-private-items` the kernel's
JSON has 61 modules, 1,479 functions, 4,654 implementations and 9 `use` items: the public re-exports, each with the text
it was written with and the id it resolves to. A private `use` and anything in a function's body are not in it.

**MIR.** Each call with its target written out in full, a method's through its trait and type
(`<std::string::String as Clone>::clone`), and with `-Zmir-include-spans=yes` the file, line and column it came from. It
is the one output here that states a method call's target as the compiler decided it. It is a text for people, and it
changes between compilers.

## What plays the oracle

1. **Crates, targets, features, renames: `cargo metadata`.** It is not a second opinion, it is the source: the host
   reads it and sends it ([proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md)), as eess-py's builder
   reads the interpreter ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1). The
   second answer for a rule over crates is an evaluator over the same JSON, written apart from the engine.
2. **What a path names: rust-analyzer's index**, pinned to one release of the binary, run by a recorder, never in a
   pull request's own checks. A recorded case holds the fixture, Cargo's metadata for it, and for each place the
   index's answer. The engine is then held to three laws, which are what
   [spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md) measured by hand:
   - where the engine is exact and the index answers, they name the same crate, module and item (or the same macro,
     written at the root it is exported to);
   - where the engine gives a set and the index answers, the index's answer is in the set;
   - where the engine declines, nothing is asserted but the name of the cause, which a fixture pins.

   Where the index is silent (another configuration, a primitive type's name) a case says so and asserts nothing: it
   is not evidence for the engine.

3. **The tree itself: a second parser in the crate's tests.** `syn` against `ra_ap_syntax`, as
   [spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) found them agreeing on every count. `syn`
   2.0.119 is in `native/Cargo.lock` already, as a dependency of the derive macros.
4. **Not the compiler's outputs**, for a first release: each needs a nightly flag, which the workspace's pinned
   stable toolchain refuses without `RUSTC_BOOTSTRAP`, and the two that are data (rustdoc's JSON, the debug trees) say
   nothing of a path in a function's body that the index does not say better. MIR is kept in mind for the day a rule
   about a method call's target is wanted: it is the only second answer there is for that.

**The recorder is written in Python**, with the standard library alone, beside eess-py's recorders
(`native/conformance/record/py`): it runs `cargo metadata` and the pinned rust-analyzer over each fixture, reads the
index, and writes the recorded sets as JSON; and the reference evaluator that turns those facts into each rule's expected
answer is Python too, so that a rule's answer exists twice in two languages, as eess-py's does. The reasons: it adds no
crate to the workspace (a Rust recorder would bring a protobuf reader for one tool), the 84 lines that read the index
were enough here, and CI already has Python where eess-py's cases are recorded. What it costs: the reader of the index
is the recorder's own, and wants a test against a fixture's index that is checked in.

## What it would cost to keep

- **A pin and its raising.** The binary's version is recorded with every case set, as eess-py's sets record their
  CPython. Raising it re-records the sets, by the oracle, in a pull request of its own.
- **A machine with the network once**, to fetch a fixture's dependencies before the index is made; fixtures with no
  dependency outside the standard library need none.
- **About two minutes and 4 GB** for a recording of something the size of `native/`; seconds for a fixture.
- **Trust in what the recorder runs**: a fixture's build script and procedural macros run on the recording machine.
  Fixtures are ours; a wide comparison over public crates runs theirs, in a place meant for it.

## Risk

- Every time is one run on one machine at a load of 5 to 8, and the first index waited on Cargo's lock for a while.
- The index was read for five fields; what else it holds (relations between symbols, documentation) was not looked at.
- Agreement was measured against a throwaway resolver corrected against the same index: the 48,921 are not an
  independent proof of either, only that two readings of Rust's rules meet where both speak.
- The nightly flags were reached by `RUSTC_BOOTSTRAP=1` on a stable compiler. A real nightly's formats are newer.
- Whether rust-analyzer's answers equal rustc's was not measured: it is a second implementation of name resolution,
  which is what makes it an oracle and also what makes it fallible.

## Not measured

- rust-analyzer indexing one workspace under several configurations, and whether the union is what "every `cfg` branch"
  means.
- How the index's time grows past 220 packages.
- MIR, rustdoc's JSON or the trees for more than one small crate; a nightly toolchain itself.
- rustc's `unused_crate_dependencies` lint as a check of the crates' graph.
- The recorder: none was written. The reader of the index was written for the comparison and thrown away.

## Artefacts (outside the repository)

The standalone rust-analyzer, the four indexes, the compiler's outputs, rustdoc's JSON and the scripts were kept in a
cache folder outside the tree while the spike ran, and were deleted at its end. None is committed.
