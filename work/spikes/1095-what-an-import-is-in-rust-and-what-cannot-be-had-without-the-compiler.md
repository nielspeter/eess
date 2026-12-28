# [Spike 1095](./1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md): what an import is in Rust, and what cannot be had without the compiler

Run 2026-12-28, time-boxed to two hours, together with [spike 1096](./1096-what-plays-the-oracle-for-eess-rs.md) (the two
share one probe and used about forty minutes between them), on `proposal-eess-rs`, cut from `spike-eess-rs` at
a384a3016. No product code. It is the first of the two spikes
[spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) asked for before a dialect that judges Rust is
sized, and it is evidence for [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md). The question: which
crate and module does each way of naming code in Rust lead to; how often does each way occur; and for each, does a reader
that has Cargo's data and the syntax, and no compiler, resolve it exactly, resolve it to a set, or have to decline?

**Answer: an import in Rust is a path, and a reader without the compiler resolves almost all of them exactly where the
code is written plainly, and a third to a half where it is written through `cfg` and macros.** Over this repository's
`native/crates` a throwaway resolver was exact on 98.4% of 42,104 paths and declined 0.5%; where it was exact and
rust-analyzer's index answered, the two named the same module and item 48,921 times and another one never. Over tokio it
was exact on 50.6% and declined 45.9%, because tokio declares its modules inside macro calls; read with one more rule (a
macro call where an item stands, whose brackets parse as items, is read as those items) it was exact on 69.1%, gave a set
for 25.3% and declined 2.7%. Over rustix, which picks one of two backends by `cfg`, it was exact on 39.9%, gave a set for
28.1% and declined 29.2%. A set is honest: of 11,823 sets that the index also answered under that reading, the index's answer was in the set
for all but 3. What cannot be had at all is what a macro makes, what a build script sets or writes, which `cfg` branch a
build takes, and the target of a method call.

## Method

- **The corpora**, each as its default branch stood on 2026-12-28, cloned shallow outside the tree:

  | corpus          | what it is                                                        | at      | files | size    | crates in the workspace | packages Cargo names |
  | --------------- | ----------------------------------------------------------------- | ------- | ----- | ------- | ----------------------- | -------------------- |
  | `native/crates` | this repository's engine, vendored crates left out                | here    | 506   | 11.6 MB | 10                      | 220                  |
  | ripgrep         | a workspace of plain crates (BurntSushi/ripgrep)                  | 496a9db | 105   | 2.0 MB  | 10                      | 62                   |
  | tokio           | modules and items inside its own `cfg_*!` macros (tokio-rs/tokio) | 96a844a | 824   | 6.3 MB  | 10                      | 205                  |
  | rustix          | two backends chosen by `cfg` (bytecodealliance/rustix)            | 643f13e | 461   | 2.8 MB  | 1                       | 124                  |

  The 506 files of `native/crates` are [spike 1067](./1067-what-eess-rs-is-to-be-and-what-building-it-costs.md)'s 497 and
  nine under `native/conformance/replay`, which the crates' tests mount with `#[path]`.

- **A probe, thrown away**: a Rust program on `ra_ap_syntax` 0.0.374 that writes what it sees in each file as data (the
  modules, the items and their attributes, every leaf of every `use` tree, every path of two segments or more with where
  each segment stands, the macro calls with the paths their tokens spell, the `cfg` attributes above each of them), and a
  Python program that resolves over that data and over `cargo metadata`: the module tree of each target from its root
  file, `#[path]`, names by scope (a module's own items, its `use` items to a fixed point, its globs, the crates its
  manifest names, the standard library's prelude by a list), type and value names kept apart, a private name not taken
  through a glob. It read 506 files in 4.2 s and resolved in 12 s, the dependencies' sources among it.
- **Three readings**, to see what each thing buys: the members' sources and the dependencies' sources (4,294 files for
  `native`, Cargo saying where each lies); the same with a macro call where an item stands read as items when its
  brackets parse as items with no error; and the members' sources alone.
- **Every `cfg` branch is read** ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 7's
  rule for Python, the source as written), so a name written twice under two `cfg` attributes is two candidates.
- **The comparison**: each segment of each path against the occurrence rust-analyzer's index has at that place
  ([spike 1096](./1096-what-plays-the-oracle-for-eess-rs.md) says what the index is and costs). The index was made
  for one configuration, that of this machine, and expands macros.
- The probe resolves nothing by guessing: a name it does not find is declined with what it saw (the module calls a macro
  where an item stands; the module has a glob import; neither). It was corrected five times against the index while it
  was written; each correction was an error of the probe's, named under "Risk".

## What names code, and how often

Counted in the members' own files.

| form                                                                                  | native     | ripgrep | tokio    | rustix     |
| ------------------------------------------------------------------------------------- | ---------- | ------- | -------- | ---------- |
| leaves of `use` trees                                                                 | 5,955      | 1,075   | 7,272    | 4,788      |
| of them a glob (`use a::*`)                                                           | 178        | 50      | 129      | 151        |
| of them a re-export (`pub use`, `pub(crate) use`)                                     | 82         | 107     | 317      | 970        |
| of them renamed (`as`)                                                                | 39         | 21      | 60       | 252        |
| of them inside a function's body                                                      | 313        | 145     | 449      | 960        |
| of them under a `cfg`                                                                 | 484        | 208     | 2,136    | 2,188      |
| `extern crate`                                                                        | 0          | 8       | 1        | 2          |
| paths of two segments or more outside `use` (expressions, types, patterns)            | 33,458     | 4,347   | 18,604   | 12,147     |
| of them under a `cfg`                                                                 | 4,078      | 1,028   | 7,573    | 6,439      |
| paths of one segment (a name in scope)                                                | 248,049    | 28,442  | 78,651   | 39,301     |
| method calls                                                                          | 81,667     | 9,155   | 22,426   | 6,737      |
| macro calls                                                                           | 17,858     | 3,810   | 10,105   | 3,947      |
| of them called by a path (`serde_json::json!`)                                        | 451        | 119     | 415      | 168        |
| of them where an item stands                                                          | 23         | 851     | 1,235    | 409        |
| of those, with brackets that parse as items                                           | 21         | 0       | 401      | 0          |
| paths of two segments or more spelt in a macro call's tokens                          | 2,644      | 606     | 3,539    | 2,649      |
| share of the source inside a macro call's brackets                                    | 12.0%      | 15.4%   | 16.1%    | 15.9%      |
| `macro_rules!` definitions, and of them with a body that writes items                 | 7, 1       | 38, 17  | 176, 37  | 38, 21     |
| derives, and of them not the standard library's                                       | 2,129, 136 | 736, 10 | 692, 1   | 715, 0     |
| attributes on items that are no built-in attribute (an attribute macro or its helper) | 65         | 11      | 1,243    | 11         |
| `mod` declarations, and of them in a file of their own                                | 768, 525   | 126, 84 | 260, 143 | 518, 433   |
| `mod` under a `cfg`                                                                   | 262        | 44      | 141      | 347        |
| `#[path]` on a `mod`                                                                  | 153        | 0       | 0        | 0          |
| `#[cfg_attr(…, path = …)]` on a `mod`, and `mod`s with several                        | 0, 0       | 0, 0    | 0, 0     | 7, 4       |
| files mounted into more than one crate                                                | 18         | 0       | 7        | 31         |
| `include_str!`, `include_bytes!` (data, not code); `include!`                         | 50; 0      | 7; 0    | 0; 0     | 0; 0       |
| `unsafe` blocks; comments that say `SAFETY:`                                          | 1; 1       | 4; 4    | 792; 181 | 1,159; 213 |
| build scripts: the members', the dependencies'                                        | 1, 32      | 1, 16   | 0, 33    | 1, 42      |
| procedural-macro crates among the packages                                            | 18         | 3       | 12       | 4          |
| dependencies the members declare                                                      | 76         | 73      | 110      | 20         |
| of them optional (behind a feature)                                                   | 8          | 6       | 24       | 4          |
| of them for one target only                                                           | 3          | 4       | 32       | 10         |
| of them renamed                                                                       | 0          | 1       | 0        | 5          |
| of them declared and absent from the graph Cargo resolved                             | 0          | 3       | 6        | 2          |

Three things in it decide the design. A path outside `use` is two and a half to five and a half times as common as a
`use` leaf, so an import rule that reads `use` alone reads between a sixth and a third of the edges. `#[path]` is this
repository's own habit (153, the shared replay modules of the tests) and nobody else's. And `cfg` stands over 8% of
`native`'s `use` leaves and over 45% of rustix's.

## What the reader made of each

Each cell: exact / a set / declined / passed over. The first reading: the members' sources and the dependencies'.

| form                            | native                   | ripgrep                | tokio                     | rustix                      |
| ------------------------------- | ------------------------ | ---------------------- | ------------------------- | --------------------------- |
| `use`                           | 5,634 / 22 / 47 / 0      | 902 / 3 / 10 / 0       | 2,231 / 58 / 918 / 0      | 1,645 / 1,233 / 783 / 0     |
| `pub use`                       | 81 / 0 / 0 / 0           | 107 / 0 / 0 / 0        | 99 / 1 / 34 / 0           | 155 / 473 / 174 / 0         |
| `use`, a glob                   | 179 / 0 / 0 / 0          | 50 / 0 / 0 / 0         | 53 / 2 / 8 / 0            | 131 / 12 / 1 / 0            |
| a path in code                  | 32,476 / 107 / 146 / 312 | 4,013 / 8 / 13 / 188   | 4,857 / 213 / 3,710 / 268 | 5,005 / 2,590 / 3,632 / 515 |
| the path of a macro call        | 439 / 12 / 0 / 0         | 118 / 0 / 0 / 0        | 94 / 9 / 190 / 0          | 87 / 81 / 0 / 0             |
| a path in an attribute          | none                     | 0 / 0 / 1 / 0          | 2 / 0 / 1,116 / 0         | 0 / 0 / 6 / 0               |
| a path in a macro call's tokens | 2,630 / 11 / 7 / 1       | 595 / 0 / 9 / 0        | 869 / 9 / 1,466 / 9       | 625 / 996 / 1,003 / 0       |
| **all**                         | 41,439 / 152 / 200 / 313 | 5,785 / 11 / 33 / 188  | 8,205 / 292 / 7,442 / 277 | 7,648 / 5,385 / 5,599 / 515 |
| **in shares**                   | 98.4 / 0.4 / 0.5 / 0.7   | 96.1 / 0.2 / 0.5 / 3.1 | 50.6 / 1.8 / 45.9 / 1.7   | 39.9 / 28.1 / 29.2 / 2.7    |

In tokio 402 of the 824 files are reached by no module tree, and 12,013 paths stand in them (they are in no row above):
their `mod` declarations are inside `cfg_rt! { … }` and its like. The same in the other three: 1, 2 and 9 files.

**Where the paths lead** (`use`, `pub use`, globs and paths in code that resolved):

| leads to                       | native | ripgrep | tokio | rustix |
| ------------------------------ | ------ | ------- | ----- | ------ |
| the crate it is written in     | 18,876 | 2,478   | 1,010 | 6,786  |
| another crate of the workspace | 2,472  | 528     | 672   | none   |
| a dependency                   | 7,506  | 820     | 1,093 | 2,084  |
| the standard library           | 10,096 | 1,375   | 4,844 | 2,542  |

**The second reading: a macro call where an item stands is read as the items its brackets spell**, when they parse as
items with no error (`cfg_rt! { mod a; pub use b::C; }`, `thread_local! { static X: … }`; not `bitflags! { struct F: u32 { … } }`,
which is no item).

| all forms                              | native                   | ripgrep               | tokio                      | rustix    |
| -------------------------------------- | ------------------------ | --------------------- | -------------------------- | --------- |
| macro calls read so, and not           | 21, 2                    | 0, 851                | 401, 877                   | 0, 409    |
| files no module tree reaches           | 1                        | 2                     | 15                         | 9         |
| exact / a set / declined / passed over | 41,453 / 152 / 184 / 313 | 5,785 / 11 / 33 / 188 | 20,346 / 7,431 / 802 / 847 | unchanged |
| in shares                              | 98.5 / 0.4 / 0.4 / 0.7   | unchanged             | 69.1 / 25.3 / 2.7 / 2.9    | unchanged |

tokio's sets are its `cfg` pairs: an item written once in `cfg_rt!` and once in `cfg_not_rt!`.

**The third reading: the members' sources alone**, with the second reading's rule. A dependency is then a crate known by
its name and nothing of its inside.

| all forms                              | native                    | ripgrep                | tokio                      | rustix                      |
| -------------------------------------- | ------------------------- | ---------------------- | -------------------------- | --------------------------- |
| exact / a set / declined / passed over | 38,804 / 2,908 / 77 / 313 | 5,814 / 5 / 10 / 188   | 20,863 / 7,326 / 390 / 847 | 8,914 / 7,250 / 2,468 / 515 |
| in shares                              | 92.2 / 6.9 / 0.2 / 0.7    | 96.6 / 0.1 / 0.2 / 3.1 | 70.9 / 24.9 / 1.3 / 2.9    | 46.6 / 37.9 / 12.9 / 2.7    |

The 2,908 sets of `native` are one thing: a module with a glob of a dependency (`use oxc_ast::ast::*`, 25 such globs)
cannot say whether a bare name comes from that glob or from the prelude until the dependency is read. Fewer are declined
here because a dependency that is not read cannot be found wanting: its path is taken as written. So the dependencies'
sources buy the sets of a dependency's glob and the second answer of a re-export (below), and cost eight times the files.

**Why a path was declined**, first reading:

| what the reader saw                                                              | native | ripgrep | tokio | rustix |
| -------------------------------------------------------------------------------- | ------ | ------- | ----- | ------ |
| the name is in no source read, and its module calls a macro where an item stands | 159    | 27      | 7,026 | 599    |
| the name is in no source read, and its module has a glob import                  | 7      | 4       | 352   | 4,258  |
| the name is in no source read                                                    | 34     | 2       | 64    | 742    |

Read one by one, the kinds were: a crate that makes its public names by a macro (`serde::Serialize` and
`serde::Deserialize`, 26 `use` leaves in `native`; `sha2::Digest`; `oxc_syntax`'s indices; `pyo3`'s exceptions); a type
a macro makes (`bitflags!` in rustix: `Mode::empty`, `OFlags::RDONLY`); every name of `libc` and of `linux_raw_sys`,
which are written by macros and by a generator (rustix's `c::SOL_SOCKET`); and a path into the half of a `cfg` pair whose
file is another architecture's.

## Against rust-analyzer's index

Each segment of each path, at the place it stands, first reading. "The standard library" is the reader's exact answer by
the crate's name alone: its source was not read.

| the reader                                            | the index                                                                    | native | ripgrep | tokio  | rustix |
| ----------------------------------------------------- | ---------------------------------------------------------------------------- | ------ | ------- | ------ | ------ |
| exact                                                 | the same module and item                                                     | 48,921 | 6,207   | 9,290  | 1,095  |
| exact                                                 | the same macro: written at the root it is exported to, defined in a module   | 741    | 114     | 297    | 0      |
| exact                                                 | the same crate (the standard library)                                        | 24,879 | 3,564   | 11,768 | 569    |
| exact                                                 | the same crate, another module or item                                       | 0      | 5       | 47     | 5      |
| exact                                                 | another crate, the reader's by its own resolution                            | 0      | 1       | 11     | 0      |
| exact                                                 | another crate, written through the standard library's or a crate's re-export | 21     | 32      | 5      | 3      |
| exact                                                 | says nothing                                                                 | 1,209  | 160     | 2,675  | 427    |
| a set                                                 | its answer is in the set                                                     | 151    | 10      | 377    | 1,789  |
| a set                                                 | its answer is not in the set                                                 | 0      | 0       | 1      | 1      |
| a set                                                 | says nothing                                                                 | 0      | 0       | 16     | 747    |
| declined                                              | answers                                                                      | 330    | 50      | 10,702 | 160    |
| declined                                              | says nothing                                                                 | 0      | 2       | 2,149  | 441    |
| passed over (the member of a type, `Self`, a generic) | answers                                                                      | 19,483 | 3,081   | 934    | 328    |

- **Where both are exact they agree**: 48,921 to 0 in `native`. The 5, 47 and 5 of the other corpora were not each read;
  those read were the probe's (a `super` inside an inline module, a name bound twice under two `cfg`s that the probe
  took for one).
- **Where the index says nothing and the reader is exact** it is a primitive type's name (`str::to_string`,
  `u32::MAX`: the index has no occurrence for it) or code the index's configuration leaves out. In rustix the index has
  67 of the 461 files: the rest are the other backend, other architectures and other systems.
- **Where the reader declines and the index answers** is what macro expansion gives: 330 segments in `native`, 10,702
  in tokio. Read with the second rule, tokio's 10,702 become 632.
- **With the second reading** a set held the index's answer 9,870 times in tokio and 1,789 times in rustix, and missed
  it twice and once.
- **Without the dependencies' sources** (the third reading) the reader named the crate a path was written through and
  the index the crate that defines it: 297 exact answers and 77 sets in `native` (`rayon::ThreadPool` is `rayon-core`'s,
  `oxc_ast::ast::UnaryOperator` is `oxc_syntax`'s). A re-export between crates has two true answers, and a rule about a
  crate means the one that is written.

## The forms, sorted: the Rust twin of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s clauses

**Judged exactly**, from Cargo's data and the source as written:

1. **An edge between crates**: what the crate's manifest declares, with its kind (normal, dev, build), its rename, its
   target and whether it is optional. Cargo's own answer, 0.13 s for `native`.
2. **A `use` leaf**, through groups, renames, `self` in a group and a `use` inside a function's body: the module tree
   from each target's root file, `crate`, `self`, `super`, a name in scope, a dependency's name.
3. **A path of two segments or more** in an expression, a type or a pattern, by the same resolution.
4. **A re-export** (`pub use`), followed to what it names: two answers, as written and as defined
   ([ADR-017](../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)'s "as written or resolved").
5. **A glob of a module or an enum that is read**: its public names.
6. **`#[path]`** on a `mod`.
7. **A macro's own name**, by path or through `#[macro_export]` (written at the crate's root, defined in a module).
8. **`extern crate`**, with its rename.
9. **A name that is a module and a function at once** (`mod text; pub use text::text;`): types and values are kept apart.
10. **The standard library by name**: `std`, `core`, `alloc`, `proc_macro`, `test` are crates no manifest names. The
    crate is exact; the module is as written.

**Resolved to a set**, each candidate with the `cfg` it stands under:

11. **A name written more than once under `cfg`**: an item, a `mod`, a `use`.
12. **A `mod` with several `#[cfg_attr(…, path = …)]` files** (rustix's two backends).
13. **A file mounted into several crates** by `#[path]`: its paths are judged once for each crate.
14. **A bare name in a module that has a glob of a crate whose source is not read**: the glob or the prelude.

**Passed over**, with no finding and no cause, as eess-ts and eess-py pass over what they do not read:

15. **The member after a type** (`Vec::new`, `Mode::empty`): the type is judged, which implementation holds the member
    is the compiler's. 19,483 in `native`.
16. **`Self::x`, a generic parameter's `T::x`**, and the member after `<T as Trait>`: the type and the trait written
    inside the brackets are paths of their own and are judged.
17. **A path of one segment**: it is judged where the `use` that brought it is.
18. **A method call's target**: a call is known by its name alone (81,667 in `native`). A rule about a method by its
    name says in its report that it matched the name.
19. **`include_str!` and `include_bytes!`**: data, not code.

**Declined by name, never a pass** ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)):

20. **A name no source as read defines**, with what the reader saw: its module calls a macro where an item stands, or
    holds an item under a derive or an attribute macro that is not the standard library's, or imports by a glob.
21. **A macro call where an item stands whose brackets are not items** (`bitflags!`, `cfg_if!` with its conditions,
    a macro of the crate's own): what it makes is not read. 2, 851, 877 and 409 here, after the second reading.
22. **A file no module tree reaches**: it is not judged as part of any crate, and is said, as eess-py says a file its
    walk left out.
23. **`include!`** of Rust source, and a module a build script writes (`OUT_DIR`).
24. **A `cfg` a build script sets**: it is read as written, as every `cfg` is, and whether it holds is not known.
25. **A path into a dependency that the manifest declares and Cargo did not resolve** for the features it was asked
    with (3, 6 and 2 here): the crate is known by its name, its source by nothing.
26. **A path written in a string** (`#[serde(with = "crate::codec")]`): not counted here, and no parser gives it.
27. **A `mod` whose file is not there.**

## What follows for a first release

- **The crates' graph needs no parser.** It is form 1, exact, and it holds `native/`'s layering.
- **`use` alone is not an import rule.** A rule that forbids a module must read forms 2 to 9 or it reads a sixth.
- **The members' sources are enough to start**: 92% exact on `native` with them alone, the rest sets that say why.
  Reading a dependency's source is a second step, for its globs and for the second answer of a re-export.
- **The second reading is worth a decision of its own.** It turns tokio from a crate that cannot be judged into one
  that mostly can, by reading tokens as items that no compiler has confirmed. It never disagreed with the index here
  where it was exact and its errors were set aside (18,779 the same, 70 another module, of which those read were the
  probe's), but a macro may do
  anything with its tokens. It belongs in the decision record as a clause, on or off, not in the engine by habit.
- **A set is an answer a rule must be able to use**: "none of the candidates is forbidden" passes, "one of them is"
  is a finding that names the `cfg`, and a rule that needs one answer says the set is a cause.
- **`cfg(test)` is on the `mod` declaration**, in the parent's file (`#[cfg(test)] mod tests;`). What is test code is
  therefore a fact of the module tree and of Cargo's targets, not of a file. By name alone `native/crates` has 120 calls
  of `unwrap` or `expect` outside its test targets and outside items marked as tests: 43 are in a file whose `mod` is
  under `cfg(test)` in its parent, and the other 77 are what clippy's lints pass (an invariant kept under
  `#[expect(…, reason = …)]`, a method of that name on another type), which were not sorted further.

## Risk

- One machine, one configuration of the index, four projects chosen for their shapes. Shares on other code differ.
- The resolver is 408 lines of Python written in the box and corrected against the index five times: a macro exported to the
  crate's root; a name that is a module and a function; a private `use` taken through a glob (it made `Vec::new` a
  dependency's 165 times); `use a::{self}`; and `super` twice. Each was the probe's shortcut, not Rust's doubt. More
  remain: 0, 6, 58 and 5 differences were not read one by one.
- It ignores visibility except through a glob, hygiene of `macro_rules!`, `#[macro_use]`, the 2015 edition's `use`
  in all but one case, and `pub(in path)`.
- "Parses as items" was decided by the parser's error count. A macro that takes items and changes them is read as if
  it did not.
- The standard library's source was not read, though the toolchain ships it: its prelude was a list of 42 names.
- What a rule does with a set was not tried: no rule was judged, only paths resolved.

## Not measured

- A workspace with procedural macros of its own that write modules or items the code then names.
- A crate on the 2015 edition among the members; `#[macro_use] extern crate` as the way names arrive (4, 10 and 7
  attributes here).
- Paths in strings; `include!` of Rust source (none in the four).
- How long the engine's own resolver would take: the probe is Python over JSON.
- Windows and macOS: every path here was a Linux path, and `cargo metadata` was asked for every platform.

## Artefacts (outside the repository)

The probe, the resolver, the reader of the index, the four clones, Cargo's metadata, the four indexes and the tables were
kept in a cache folder outside the tree while the spike ran, and were deleted at its end. None is committed.
