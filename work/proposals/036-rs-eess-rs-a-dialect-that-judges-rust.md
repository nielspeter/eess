# Proposal 036 — rs: eess-rs, a dialect that judges Rust

**State:** Draft — filed 2026-12-28; reviewed the same day by the product, architect and enforcement lenses; **ruled
Split and sequence** the same day by the coordinator under the owner's delegation, which the owner may overrule (the
second Review section at the end). Two asks have plans, one is to be planned when the first ships, one is held, so it
is not promoted. Surveyed (the family's code and the tools that exist for Rust), and
measured in three records: [spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) (what it is and
costs), [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md) (what an import
is in Rust) and [spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md) (what plays the oracle). Nothing is built.
**Priority:** Medium — it extends reach: Rust code joins the family. It also closes one gap between what this
repository claims and what it checks: [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
first enforcement row ("only the cross-validation crate depends on dialect crates") is `pending`, its mechanism "not
written".
**Origin:** self-found — the owner, 2026-12-28, for this repository's own Rust: "our native engine is written in what?
and why should we not dogfood eess-rs?"
**Affects:** nothing yet. If accepted: a new engine crate (`native/crates/eess-rs-native`), a feature of the seam, a
description (`native/api/eess-rs.json`), a package for each host, one new decision record, and this repository's own
rule file over `native/`.

## Problem

Every rule eess runs is judged by a Rust engine: ten crates under `native/crates`, about 500 files, 11.6 MB. This repository
holds its TypeScript with `arch.rules.ts`, its documents with `spec.rules.ts` and the corpus gates, and its diagram with
`mermaid.rules.ts`. **Nothing of eess holds its Rust.** What holds it is clippy, `native/deny.toml`, two tests that read
the sources as text, the ratchets, and review. The rule the engine's architecture rests on, that the kernel names no
dialect and a dialect names the kernel alone, is held by review of ten manifests.

The family has no dialect for Rust at all, so a project written in Rust can hold its documents and diagrams with eess and
not its code.

By the family's naming (`native/README.md`: "the suffix names the language checked, never the implementation's")
**eess-rs is the dialect that judges Rust**, as eess-ts judges TypeScript and eess-py Python. Rust as a host language,
in which a Rust project would write its rules, is the other half of
[spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md): it is decided by
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md), asked about in
[proposal 034](./034-rs-a-rule-file-run-as-a-rust-script.md), a plan of its own, and not this proposal. That ADR and that
proposal call the host's plan "the eess-rs plan"; the name is used here for the dialect, as the owner used it.

## Existing code survey

- **No dialect reads Rust.** `native/api/` holds the kernel and six dialects; none takes a `.rs` file.
- **Two tests of the workspace are architecture rules written by hand**, each reading sources as text:
  `native/crates/eess-md-native/tests/rule_ids.rs` (a rule id is spelt in one module only) and
  `native/crates/eess-seam/tests/seam/env_read.rs` (every read of the environment names a listed variable).
- **Two enforcement rows wait for a check over Rust sources** that nobody has built:
  [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1 ("A check over the engine crate's
  sources that it spawns no process is not built") and clause 2 ("that it opens no configuration file by name is not
  built"); and one waits for a check over the crates:
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 1.
- **The family already has what a new dialect stands on**: the kernel's door, stamps and kept reads, the waiver lexer a
  dialect lends ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), "cannot judge"
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), bounded instruments
  ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)), the terminal, the report, and
  eess-py's engine as the nearest model: 32,257 lines, with its modules, its imports, its cycles and their identity. The
  generator writes Python's builders from a description (`scripts/api/`).
- **It does not have TypeScript builders for a dialect whose source is its description.** `scripts/check-api.mjs` names
  `TypeScript eess-py` in `NOT_YET`, with its home in [plan 1062](../plans/1062-eess-py-after-its-first-release.md)'s "Out
  of scope". eess-rs would be the second dialect to need them.

## Evidence

### What `native/` says about itself, and who holds it

Every rule the workspace states of its own code, read on 2026-12-28 from `CLAUDE.md` ("The native engine"),
`native/README.md`, `native/Cargo.toml`, `native/clippy.toml`, `native/deny.toml`, `native/rust-toolchain.toml`,
`native/code-quality/run.sh`, `native/code-coverage`, CI's `native-lint` job, the two tests above and the pending rows.
The last column is what a tool must read to hold the rule: Cargo's data alone (crates), `use` and other paths resolved,
the items and attributes of a file, its comments, or types and method calls, which only the compiler has.

| #   | rule                                                                                             | held today by                                        | reading                             |
| --- | ------------------------------------------------------------------------------------------------ | ---------------------------------------------------- | ----------------------------------- |
| 1   | the kernel names no dialect                                                                      | nothing (review)                                     | crates                              |
| 2   | a dialect names the kernel alone                                                                 | nothing                                              | crates                              |
| 3   | the cross-validation crate and the seam alone name dialects; a host library names the seam alone | nothing                                              | crates                              |
| 4   | no crate of ours is published to crates.io (`publish = false`)                                   | nothing: each manifest inherits it by its own line   | crates                              |
| 5   | every crate of ours takes its edition, compiler version and licence from the workspace           | nothing                                              | crates                              |
| 6   | a vendored crate is not ours: no member lies under a `vendor` folder                             | `exclude` in the manifest, by hand                   | crates                              |
| 7   | every dependency's licence is on the list; no yanked version                                     | cargo-deny                                           | crates                              |
| 8   | every crate of ours opts in to the workspace's lints (`[lints] workspace = true`)                | nothing                                              | none: a table Cargo does not report |
| 9   | the pinned toolchain, `rust-version` and CI's version are one                                    | nothing                                              | none: three configuration files     |
| 10  | no `unsafe`                                                                                      | rustc (`unsafe_code`)                                | items                               |
| 11  | an `unsafe` block carries a `// SAFETY:` comment (1 block, 1 comment)                            | nothing (review); clippy has the lint, not turned on | comments                            |
| 12  | no `unwrap` or `expect` outside tests                                                            | clippy                                               | types                               |
| 13  | no `panic!`, `todo!`, `unimplemented!`, `dbg!` outside tests                                     | clippy                                               | items                               |
| 14  | never `#[allow]`                                                                                 | clippy (`allow_attributes`)                          | items                               |
| 15  | an `#[expect]` says why (161 of 161 do)                                                          | nothing; clippy has the lint, not turned on          | items                               |
| 16  | a read's modules reach the disk through the door only (48 denied methods)                        | clippy (`disallowed_methods`)                        | types                               |
| 17  | two denied types                                                                                 | clippy (`disallowed_types`)                          | paths                               |
| 18  | each module of a read carries the attribute that denies them (6 files)                           | nothing                                              | items                               |
| 19  | a patch to a vendored crate is marked (`eess-native patch N`; 153 marks)                         | nothing (review)                                     | comments                            |
| 20  | and listed where the crate is patched                                                            | nothing (review)                                     | none: a manifest's comments         |
| 21  | a rule id is spelt in one module only                                                            | a test that reads the sources                        | items (a literal)                   |
| 22  | every read of the environment names a listed variable                                            | a test that reads the sources                        | paths                               |
| 23  | eess-py's engine starts no process                                                               | nothing (a `pending` row)                            | paths                               |
| 24  | eess-py's engine opens no configuration file by its name                                         | nothing (a `pending` row)                            | items (a literal)                   |
| 25  | a function is at most 100 lines                                                                  | the ratchet's curated lint                           | items                               |
| 26  | complexity, casts and the ratchet's other curated lints                                          | the ratchet (clippy)                                 | types                               |
| 27  | duplicated lines do not grow                                                                     | jscpd, by the ratchet                                | none: not a dialect's               |
| 28  | coverage does not fall; mutants                                                                  | the ratchets                                         | none                                |
| 29  | the code is formatted                                                                            | rustfmt                                              | none                                |
| 30  | the binding's notices are what the lock gives                                                    | a script in CI                                       | none                                |
| 31  | input a user can write never panics                                                              | tests and review                                     | none: behaviour                     |

**Counted by the reading each needs**: crates 7; items and attributes 8; comments 2; paths 3; types and method calls 3;
no reading of Rust source 8. So Cargo's data alone would hold 7 of the 31; with a file's items and attributes 15; with
its comments 17; with paths resolved 20; with the compiler 23; and 8 are no dialect's.

**Counted by who holds them**: 15 are held by nothing but review or a line someone must remember (1 to 6, 8, 9, 11, 15,
18, 19, 20, 23, 24). Of those, 6 need Cargo's data alone, 2 a file's items, 1 paths, 1 comments, 3 no reading of Rust,
and 2 are a clippy lint that exists and is not turned on. Two more are tests written by hand (21, 22).

Three things in the list were measured and not only read:

- **Rules 11 and 15 are clippy's already.** On clippy 1.100.0 a five-line probe crate got "unsafe block missing a
  safety comment" from `clippy::undocumented_unsafe_blocks` and "`expect` attribute without specifying a reason" from
  `clippy::allow_attributes_without_reason`. Neither is in `[workspace.lints]`. They are one line each there, and are
  not eess-rs's to rebuild.
- **Rule 12 is not a rule about a name.** By name alone `native/crates` has 120 calls of `unwrap` or `expect` outside
  its tests; clippy passes them, because it knows the type and the `#[expect]`
  ([spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)).
- **Rules 1 to 3 are what Cargo says**: the members' graph in `cargo metadata` is the layering as written
  ([spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md), "What Cargo says"), in 0.13 s.

### What the two spikes found

- **An import in Rust is a path, not a `use`** ([spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)):
  paths outside `use` are two and a half to five and a half times as many as `use` leaves.
- **A reader with Cargo's data and the syntax resolves plain code almost wholly**: 98.4% of 42,104 paths exact on
  `native/crates`, 96.1% on ripgrep, and where it was exact and rust-analyzer's index answered they agreed 48,921 times
  to none. (Corrected 2026-12-28 by the review: the first draft gave this figure without the caveat its own source
  carries. [Spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md), "Risk": the agreement was measured against a
  throwaway resolver corrected five times against the same index, "not an independent proof of either", and whether
  rust-analyzer's answers equal rustc's was not measured.)
- **It does not on code written through `cfg` and macros**: 50.6% exact on tokio and 39.9% on rustix. With one more
  rule (a macro call where an item stands is read as the items its brackets spell) tokio is 69.1% exact, 25.3% a set
  and 2.7% declined. A set was honest: the index's answer was in it 11,820 times of 11,823.
- **The oracle exists on the stable toolchain** ([spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md)):
  rust-analyzer's index of the whole workspace in 106 s, the same occurrences on a second run. It answers for one
  configuration, runs build scripts and procedural macros, and promises no stability.

## Proposed API

A sketch in the family's words: the names are the description's to settle (`native/api/eess-rs.json`, its source from
the first day, [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3), each spelt by its host's
emitter. Shown as Python writes eess-py.

```python
from eess_rs import workspace, crates, crates_named, third_party, stdlib, strings, modules, modules_named

ws = workspace("native")  # what `cargo metadata` says of it, read by the host and sent as data

# the layering: rules 1 and 2
crates(ws).that().have_name_matching("eess-kernel-native").should() \
    .not_depend_on(crates_named("eess-*-native")).rule("native/kernel-names-no-dialect").check()
crates(ws).that().have_name_matching("eess-{ts,md,mermaid,gherkin,py}-native").should() \
    .only_depend_on(crates_named("eess-kernel-native"), third_party(), stdlib()).check()

# a file's facts: rule 21
strings(ws).that().match(r"^(corpus|ledger)/").and_().do_not_reside_in("**/rule_ids.rs") \
    .should().not_exist().check()

# paths, after the first release: rule 23
modules(ws).that().reside_in("crates/eess-py-native/src/**").should() \
    .not_import(modules_named("std::process")).check()
```

**Subjects**, entries as eess-py has `modules()`, `calls()`, `comments()`:

| subject                 | what one is                                                        | first filters                                     | first conditions                                                       |
| ----------------------- | ------------------------------------------------------------------ | ------------------------------------------------- | ---------------------------------------------------------------------- |
| `crates()`              | a package of the workspace, with its declared dependencies by kind | `haveNameMatching`, `resideIn`, `doNotResideIn`   | `notDependOn`, `onlyDependOn`, `bePrivate` (not published), `notExist` |
| `attributes()`          | an attribute on an item or a module, outer or inner                | `areNamed` (`allow`, `expect`, `cfg`), `resideIn` | `haveAReason`, `notExist`                                              |
| `macroCalls()`          | a macro call by the name it is written with                        | `areNamed`, `resideIn`                            | `notExist`                                                             |
| `unsafeBlocks()`        | an `unsafe` block, function or implementation                      | `resideIn`                                        | `haveASafetyComment`, `notExist`                                       |
| `strings()`             | a string literal in code                                           | `match`, `resideIn`                               | `notExist`                                                             |
| `comments()`            | a comment                                                          | `match`, `resideIn`                               | `notExist`; `select()` for a correspondence                            |
| `functions()`           | a function or method                                               | `arePublic`, `resideIn`                           | `notExist`                                                             |
| `modules()`, with paths | a module of a crate, with every path that leaves it                | `resideIn`, `doNotResideIn`                       | `notImport`, `onlyImport`, `beFreeOfCycles`                            |
| `calls()`, with paths   | a call written as a path; a method call by its name, said as such  | `call`, `resideIn`                                | `notCall`                                                              |

- Every subject has the kernel's `expectEmpty`, `expectNonEmpty`, `because`, `rule`, `excluding`, `check`, `warn` and
  `violations`, and the family's refusals: a selection that matches nothing, a name that names nothing
  ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)), a verdict without evidence.
- **Test code** is a fact of every subject (`#[cfg(test)]` on the item or on its `mod` in the parent's file, `#[test]`,
  and Cargo's test, bench and example targets), with the filters `areTestCode` and `areNotTestCode`.
- **Selectors** as eess-py has `modulesNamed`, `stdlib` and `thirdParty`: `cratesNamed`, `members`, `thirdParty`,
  `stdlib`, and with paths `modulesNamed`.
- A word that is both a filter and a condition takes [ADR-023](../../adr/023-a-predicate-and-a-condition-that-share-a-word.md)'s
  prefix from the first day (`notExist` is a condition everywhere; `resideIn` a filter).
- `dependOn` is Cargo's word and is kept for crates; `import` is the family's and is kept for modules.

### The first release, cut from the list

**Two steps, each a release that holds something of `native/` on the day it ships.**

1. **Crates.** Cargo's data and no parser. It holds rules 1 to 6: the six that need Cargo's data and that nothing
   holds. [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s row for clause 1 goes
   from `pending` to `gated` by a rule file of this repository's own.
2. **A file's facts.** The parser, and the items, attributes, macro calls, strings and comments of each file, with what
   is test code. It holds rules 18, 21 and 24, the first by a rule nothing has, the other two in place of a test
   written by hand and a `pending` row.

**After the first release: modules and paths**, which is resolution and the oracle. It holds rules 22 and 23, and
rules nobody has stated yet because nothing could hold them: which module of a crate may name which, and no cycle
between a crate's modules.

**What stays where it is, because something holds it well:**

| rules              | stays with                                                                                                             |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------- |
| 10, 13, 14, 25     | rustc and clippy. eess-rs could read them and would add nothing                                                        |
| 11, 15             | clippy, by turning on the two lints that exist                                                                         |
| 12, 16, 26         | clippy: they need the type. eess-rs declines a method call's target                                                    |
| 17                 | clippy; a path rule of eess-rs could hold it after the first release, and need not                                     |
| 7                  | cargo-deny: licences and advisories are its matter                                                                     |
| 8, 9, 20, 27 to 31 | what they have. None is a reading of Rust source                                                                       |
| 19                 | review, until a correspondence between the marks and a list a dialect can read is wanted: the marks alone prove little |

So of the 15 rules that nothing holds, eess-rs takes 9 (1 to 6, 18, 23, 24), clippy takes 2 by a line each, and 4 stay
with review (8, 9, 19, 20). It also replaces the two tests written by hand (21, 22).

### What it declines, by name

The forms are [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)'s, with
their counts there. In the first release, which resolves no path:

- **A file that does not parse** is a finding and a cause of every rule whose verdict it could change; a file deeper
  than the engine's bound likewise ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)).
- **What a macro makes is not read.** A rule over attributes, strings or `unsafe` reads the source as written; of a
  macro call's brackets it reads nothing, and a rule that asserts absence says so beside its pass, as eess-py says
  what its verdict rests on.
- **A machine without Cargo**, a workspace Cargo cannot read, and a `cargo metadata` that would need the network: the
  host refuses by name. It never guesses a graph.

With paths, the decision record's clauses (below) say which forms are judged, which give a set, which are passed over
and which are declined.

### The parser, the oracle, and how rules are written

- **The parser: `ra_ap_syntax`, pinned**, as [spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md)
  chose it: it keeps comments, gives a tree for a broken file, and is the grammar the oracle reads with.
- **The oracle**, by [spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md): `cargo metadata` for crates, with a
  reference evaluator over the same data written apart from the engine; rust-analyzer's index for what a path names,
  run by a recorder and held by three laws (the same where both are exact; in the set where the engine gives one;
  nothing asserted where the index is silent); a second parser, `syn`, in the crate's tests. The recorder and the
  evaluator are Python, beside eess-py's.
- **Rules are written in Python from the first day**, from the emitter there is, and run by `eess check` or pytest
  ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 6). This repository's own rule file is
  then Python, in CI's Python job.
- **In TypeScript from the first day as well, if the builders' generator is built first**: TypeScript builders for a
  dialect whose source is its description do not exist, and eess-py waits for the same thing. It is counted below as
  work of its own, shared. Until it is built, `TypeScript eess-rs` is named in `check:api`'s `NOT_YET` with its home,
  as the gate requires.
- **In Rust when the host is built**: the dialect is then one more description for the Rust emitter.

### Its size, and the order

[spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) sized the dialect at 82 tasks. The two
spikes add to it, and the cut above orders it. As sized here (no plan has):

| step, in order            | tasks | what, and what changed from [spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md)'s phases                                                                                                                                                                                                                                                                                                                                     |
| ------------------------- | ----- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Crates                 | 24    | the engine crate and the seam's feature; the request's schema for Cargo's data; the host's read of `cargo metadata` and its refusals; `crates()` and its conditions; the family's terminal, empty selection, exclusions and receipt; the description and Python's builders; the reference evaluator and its cases; this repository's rule file in CI. New here: it needs no parser, so it comes first                                                     |
| 2. A file's facts         | 30    | its phases A and B (the parser pinned, the door, a broken file, the bounds, the waiver's lexer; the facts) and the rules on them, less everything that resolves. New: what is test code needs the module tree and Cargo's targets, so the tree is built here                                                                                                                                                                                              |
| 3. Modules and paths      | 41    | its phase C and the rest of D. New, from [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md): a set as an answer a rule can use (3); a macro call read as items, on or off (2); the dependencies' sources as a second step (3). New, from [spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md): the recorder, the reader of the index, the evaluator and the three laws (6 where it had 2) |
| 4. TypeScript's builders  | 14    | not in its count: the generator of TypeScript builders from a description, their hook and its read of Cargo, the replay, the package. Shared with eess-py's, counted once here                                                                                                                                                                                                                                                                            |
| CI, publishing, documents | 8     | its phase F, less the wide comparison (in step 3) and this repository's rules (in each step)                                                                                                                                                                                                                                                                                                                                                              |

117 tasks as sized, against its 82: 21 more for what the spikes found and for the evaluator it did not count, and 14
for TypeScript. At the rate eess-py's plan grew by (1.35, derived there) about 158. Steps 1 and 2, the first release,
are 54 tasks and their share of the last row, about 58, and about 78 at that rate. The least known part is unchanged:
step 3.

**The first thing that runs is the layering rule over `native/`**, at the end of step 1.

## Alternatives considered

- **A gate script over `cargo metadata`, and nothing more.** Forty lines of JavaScript or Python would hold rules 1 to
  6 this week: the data is there and exact. It would be one more `check:*` script written by hand, with its own
  report, no receipt, no exclusions and no fixture unless each is written again
  ([proposal 012](./012-a-family-config-declares-the-artifact-graph.md) measured what that costs). It serves this
  repository and no adopter. It is the honest floor: if the dialect is not wanted for others, this is the answer.
- **cargo-deny's own bans.** Measured on `native/` with cargo-deny 0.22.3 and a configuration outside the tree:
  `deny = [{ crate = "eess-ts-native", wrappers = ["eess-seam", "eess-crossvalidate-native"] }]` passes, and with the
  cross-validation crate taken out of `wrappers` it fails in 0.6 s and names the edge. Its documentation
  (`docs/src/checks/bans/cfg.md`, 20320c6, read 2026-12-28): "This field allows specific crates to have a direct
  dependency on the banned crate but denies all transitive dependencies on it." It is in CI already. What it lacks,
  measured: an entry that names a crate that does not exist passes with nothing said ("bans ok"), and a wrapper never
  met is a warning; a rule is written once for each protected crate, so a new dialect crate is covered by nothing until
  someone adds its entry; and it says who may depend on a crate, not what a crate may depend on.
- **Clippy lints of our own.** Clippy takes configuration, not plugins: `disallowed_methods`, `disallowed_types` and
  `disallowed_macros` are lists, and two lints it has would hold rules 11 and 15 today. A lint of our own is Dylint's
  matter (README, c37ae99: "Dylint is a Rust linting tool, similar to Clippy. But whereas Clippy runs a predetermined,
  static set of lints, Dylint runs lints from user-specified, dynamic libraries."), whose libraries are built against
  the compiler's internals (`rustc_private = true` in its own example). It would hold what needs types, on a pinned
  nightly, in a report that is not the family's.
- **A tool that exists.** Each from its own documentation, fetched as raw text on 2026-12-28:

  | tool                                       | what it says it does                                                                                                                                                                      | what it lacks for this                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
  | ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
  | `archunit` 1.0.0 (ArchUnitRust, 2fa30c4)   | "Enforce architecture rules in Rust with ordinary Cargo tests." "If the source selector matches no files, the test fails, so a renamed directory cannot silently disable the rule."       | by its own "Known limitations": "The dependency graph has one node per source file." "It does not expand macros." "A path into another crate of the workspace leads to that crate's root file rather than to the module it names." "Because a false dependency fails a correct project, it skips what it cannot read reliably". It is written in Rust for Rust tests: no rule from another host, no crate-level rule from Cargo's data, and what it skips is not a cause |
  | `cargo_pup` 0.1.9 (cargo-pup, 9973377)     | "lets you write assertions about your Rust project's architecture"                                                                                                                        | "you must use this nightly toolchain, as pup depends on compiler internals that are otherwise unavailable!" It has what eess-rs declines (traits and their implementations, by the compiler) at the price this workspace's pinned stable toolchain does not pay                                                                                                                                                                                                          |
  | `rust_arkitect` 0.3.7 (c1b9cf3)            | "provides a developer-friendly DSL to define and validate architectural constraints"                                                                                                      | a count of violations as a baseline; its README says nothing of macros, `cfg` or what it cannot resolve; last released 2025-01-25                                                                                                                                                                                                                                                                                                                                        |
  | `archaven` 1.1.0 (79b676a)                 | "a source-level checker, not a full Rust compiler front-end."                                                                                                                             | "Macro-generated paths, complex re-exports, trait dispatch, scoped/shadowed aliases, and every possible Rust name-resolution pattern may require explicit paths in code or future scanner improvements."                                                                                                                                                                                                                                                                 |
  | `arch_test_core` 0.1.5 (ArchTest, 8c9c070) | "It applies static analyses on the specified rust project to extract use relationships."                                                                                                  | `use` relationships only, which [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md) measured as a sixth to a third of the edges; last released 2021-06-15                                                                                                                                                                                                                                                              |
  | `cargo-modules` 0.28.0 (8c0252f)           | "A cargo plugin for visualizing/analyzing a crate's internal structure." With `--acyclic`: "it will search for cycles in the directed graph and return an error for any cycles it found." | one rule (no cycle), one crate at a time; no layering                                                                                                                                                                                                                                                                                                                                                                                                                    |

  ArchUnitRust is the nearest, and good: it fails on an empty selection, prints the rule's reason and the line, and
  states its limits. Two things remain that are eess's reason to exist and not its: what it cannot read it skips, where
  the family says a cause and fails ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)); and it
  is one tool for one language, where this repository wants its Rust in the report, the waivers, the baseline and the
  rule files that hold its TypeScript, its documents and its diagrams. A project that is Rust alone and wants module
  rules in `cargo test` today is well served by it, and eess-rs should say so in its own documentation.

## What needs a decision record, and which crates it brings

**One new ADR, the Rust twin of [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)**, extending
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md): eess-rs reads its workspace from
Cargo, and declines what only the compiler knows. It is needed before step 3 and is short for steps 1 and 2. Its clauses,
as the spikes leave them (this proposal does not write it):

1. **The host asks Cargo and sends the answer as data**: `cargo metadata`, as it stands. The engine runs no Cargo, no
   compiler, no build script and no macro, and reads no manifest.
2. **A dependency is what a manifest declares**, with its kind, target and whether it is optional: not what Cargo
   resolved for one set of features.
3. **The source is judged as written**: every `cfg` branch is read, and a name written under more than one is a set.
4. **A path is resolved as the compiler's name resolution would, over that data**: the forms judged exactly.
5. **What is passed over**: the member after a type, `Self`, a generic parameter, a method call's target.
6. **What is declined by name**: what a macro makes, what a build script sets or writes, `include!`, a file no module
   tree reaches, a dependency no source is known for.
7. **A macro call where an item stands, read as the items its brackets spell**: yes or no, and what a rule says when
   its verdict rests on such a reading.
8. **The standard library is known by name.**
9. **A dependency's source may be read and is never run.**

Clause 7 is the one the spikes could not settle: it is the difference between judging tokio and declining it, and it
reads tokens no compiler confirmed. Clause 3 gives the family a new kind of answer, a set, and the kernel's "cannot
judge" was written for two.

**New crates in `native/Cargo.lock`** (each a decision; licences against `native/deny.toml`'s list):

- **`ra_ap_syntax` 0.0.374**, MIT OR Apache-2.0, from crates.io with an exact pin, as eess-ts takes oxc. On Linux it
  brings 36 packages. Eight are in the lock at that version; nine are other versions of crates the lock has, which
  Cargo may or may not unify; **19 are names the lock does not have**: itself, `ra_ap_parser`, `ra_ap_edition`, `ra_ap_stdx`,
  `ra-ap-rustc_lexer`, `rowan` (0.18.0-alpha.2, an alpha), `rustc-literal-escaper`, `smol_str`, `text-size`,
  `triomphe`, `countme`, `memoffset`, `unicode-properties`, `winnow`, `borsh`, `bytes`, `cfg_aliases`,
  `crossbeam-channel`, `jod-thread`. Every licence among the 36 is on the list (the one compound one is
  `(MIT OR Apache-2.0) AND Unicode-3.0`). It wants Rust 1.98; the workspace has 1.100. It has a release a week and
  promises nothing between them, so the pin is raised on purpose, with the recorded cases run.
- **`syn`**, as a dev-dependency of the engine crate for the second parse: 2.0.119 is in the lock already.
- **Nothing for Cargo's data** (the host sends JSON, and `serde_json` is there) **and nothing for the index** (the
  recorder is Python).
- **Outside the lock, a tool**: a pinned rust-analyzer binary on the machine that records cases. It runs the build
  scripts and procedural macros of what it indexes.

## Acceptance criteria

Each is a fixture that must go red, through the public door (`rule.check()` or `eess check`), and a recorded case with
its oracle.

**Crates.**

- A dependency of the kernel on a dialect, added to a fixture's manifest: `notDependOn` reds and names the edge, its
  kind and the manifest's line. The same as a dev-dependency reds, and says `dev`; with `kinds` narrowed to normal it
  passes and says what it left out. (Corrected 2026-12-28 by the review: "the manifest's line" contradicts clause 1
  of the decision record sketched above, "reads no manifest", and `cargo metadata` reports no line. A finding's line
  and a waiver written in `Cargo.toml` need the manifest read for its positions, by someone, and step 1's 24 tasks do
  not count that. Who reads it is settled after the ruling.)
- An optional dependency that no default feature turns on is an edge (Cargo's resolved graph does not hold it).
- A rule that names a crate the workspace does not have is a finding, not a pass: the case cargo-deny passes.
- A selection that matches no crate reds as every dialect's does; `expectEmpty` says it is meant.
- A new member that no rule's selector matches is seen by a rule written as `onlyDependOn`: the fixture adds a crate
  and the rule reds without being edited.
- Without Cargo on the path, with a manifest Cargo refuses, and with a lock that would need the network: three
  refusals, each by its name, and no verdict.
- Non-vacuity: this repository's own rule file with the kernel's manifest sabotaged, as a row of the non-vacuity
  proofs; and the receipt's `examined` is the number of crates selected.

**A file's facts.**

- A string that spells a rule id outside the registry module reds; the same string in a comment, and in a test, does
  not, and the rule says which it read.
- A module of a read without its denying attribute reds; the attribute under `cfg_attr` is read as written.
- A file that does not parse is a finding and makes a rule over its folder a cause, never a pass. A file nested past
  the bound is declined by name and aborts nothing.
- A macro call that holds what a rule forbids (`panic!` inside `vec![…]`'s brackets) is not seen, and the rule's
  report says that macro calls' brackets are not read, with their count.
- The same facts from the second parser over every fixture and over `native/crates`.

**Modules and paths**, when they come: the three laws against the recorded index; a path under a `cfg` that is off on
the recording machine is in a set and reds a `notImport` when one candidate is forbidden; a module whose names a macro
makes is a cause; a method call is never the reason for a pass or a finding about a type.

## Open questions

For the owner. Each is money, taste, a risk to accept, or an order of work.

1. **Whether the first release stops before paths.** Crates and a file's facts hold 9 of this repository's rules and
   are about 58 tasks; modules and paths are the larger and less known half, and are what an adopter would expect of
   a dialect that sits beside eess-ts and eess-py.
2. **The layering today, by another hand, or only by eess-rs.** Eight lines in `native/deny.toml` or a script of forty
   would turn [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s row `gated`
   this week, and be taken out when step 1 ships. Dogfooding says wait; the open row says do not.
3. **The two clippy lints** (rules 11 and 15): turning them on is a one-line change each to `[workspace.lints]`, by
   whoever owns that file. It is not this proposal's, and it is the cheapest thing in it.
4. **TypeScript from the first day, or named `NOT_YET`** as eess-py's are: 14 tasks that eess-py's TypeScript builders
   also need.
5. **Nineteen new crate names in the lock**, an alpha of `rowan` among them, for one parser.
6. **A recorder that runs rust-analyzer**, a binary fetched from its releases and pinned, and with it the build scripts
   and macros of what it indexes: on our fixtures, and on public crates if a wide comparison is wanted as eess-py had.
7. **The entry's name**: `workspace()` (Cargo's word, proposed here) or `project()` (eess-py's and eess-ts's).
   (Corrected 2026-12-28 by the review: this question left out that eess-ts already exports `workspace(tsConfigPaths)`
   from `packages/ts/src/core/project.ts`, with another meaning: several projects made one. All three lenses then
   answer `project()`.)
8. **Where it stands in the queue**: beside or behind [plan 1062](../plans/1062-eess-py-after-its-first-release.md), and
   before the Rust host, as [spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) recommended.

For the review and the decision record, not the owner: clause 7 (a macro call read as items), what a rule does with a
set, and whether a dependency's source is read in the first release that resolves paths.

## Scope

In: a dialect that judges Rust source and a Cargo workspace; its first two steps; this repository's `native/` as its
first user; the decision record it needs; the crates it brings.

Out: Rust as a host language ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md),
[proposal 034](./034-rs-a-rule-file-run-as-a-rust-script.md), and the four amendments
[spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md) lists). Anything clippy, rustc, rustfmt,
cargo-deny or the ratchets hold well. Types, traits and their implementations, and a method call's target. Running the
project's code. A crossvalidate binding between Rust and another dialect. The plan and the decision record themselves.

## Review — 2026-12-28

Reviewed by the product, architect and enforcement lenses, each apart, on the proposal as filed. **No ruling is
recorded here.** Product and the architect recommend Split and sequence; enforcement recommends Ship with changes.
The findings agree and the labels differ, so the ruling is the owner's, and it is being put to them. Until it is given
this proposal stays a Draft with nothing dispatched, and no design change is made to the text above: only the three
corrections below, each marked where it stands.

### Where the three agree

- **Step 1, crates, is ready and falsifiable.** Every acceptance criterion is a red fixture through the public door,
  the declared graph is chosen over the resolved one, and a name that names nothing is a finding. It can be planned
  now, as a plan of its own.
- **The rest is split.** One plan of 117 tasks cannot close with a pull request. Step 2 is a second plan; step 3
  waits for its decision record; step 4 is the family's generator and not this dialect's.
- **Tokens inside a macro call's brackets must be read by a rule that forbids something.** As filed, a rule that
  asserts absence passes over the brackets and says so beside its pass. `native/crates/eess-md-native/tests/rule_ids.rs`
  reads every source line as text, so it sees a rule id inside `format!(…)`; `strings()` as filed would not, and the
  replacement would be weaker than the test it replaces. A token tree is lexed exactly, so its strings and comments
  are known as written.
- **Test code is three-valued**, by [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md): test,
  not test, or undecided. `areNotTestCode` removes subjects from a selection, and the proposal gives it two values.
- **What a rule does with a set is bound in the proposal, not left to the decision record**: a condition that forbids
  fires on any candidate; a condition that allows or requires passes only when every candidate satisfies it; a set
  in a filter's place is undecided; and an open set (one that may lack its true member) is a cause for a rule that
  would pass on it.
- **The entry is `project()`**, because eess-ts already exports `workspace()` with another meaning.
- **The 48,921 agreements carry [spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md)'s own caveat.**
- **Step 1 reads `cargo metadata --no-deps --offline`** and needs neither the lock nor the network. But a finding's
  line and a waiver in `Cargo.toml` need the manifest read for position, which step 1 did not count.
- **The non-vacuity matrix cannot run a Python rule file today**, and that work is not counted in step 1.

### Product

Recommends Split and sequence: five shippable things of very different certainty (crate rules; a file's facts;
modules and paths; TypeScript builders; two one-line changes that are not eess-rs at all).

- **Who it is for.** The honest audience is a repository that already holds something with eess and also has Rust:
  this one, and projects with a Rust core under TypeScript or Python. The proposal says so in one sentence of its
  survey; it should be its stated audience. A team that writes Rust only is not served by the first release: it needs
  Python or Node to write a rule until the Rust host exists, and for module rules the proposal itself sends it to
  another tool. Say it on the README's first screen.
- **What it gives for crates that the others do not** is small and real: the layering as an allow-list, a name that
  names nothing as a finding, and declared edges with dev and optional ones. A diagram of crates held against Cargo's
  graph is the natural consumer after step 1, to be named as a follow-up and not built here.
- **The survey omits the competitors for step 2**: syntax-pattern tools that read Rust (ast-grep and Semgrep, named
  from the reviewer's knowledge and not checked that day). Step 2 must be argued against them as step 1 is argued
  against cargo-deny.
- **Steps 1 and 2 are previews, not a first release.** A package named eess-rs with no `modules().should().notImport()`
  reads as a missing feature. Step 1 as a public release is "crate dependency rules for a Cargo workspace, preview".
- **Four of step 2's seven subjects have no consumer by the proposal's own table**: `macroCalls()`, `unsafeBlocks()`
  with `haveASafetyComment`, `functions()` and `comments()` serve rules the proposal leaves with clippy, rustc, the
  ratchet and review. Step 2 holds rules 18, 21 and 24: thirty tasks for three rules. Cut it to what has a consumer.
- **The sketch does not write the rules the steps claim.** Rule 18 is a presence rule over modules or files, and
  `attributes()` has only `haveAReason` and `notExist`, with `modules()` after the release. Rule 5 has no condition in
  the table, and Cargo's data reports the resolved value, not the inheritance (the reviewer could not run Cargo to
  check). The crates' criteria cover rules 1 to 3 only. Each claimed rule needs the rule written and its red fixture.
- **The binding.** Step 2 brings 19 new crate names into the one library every dialect's user installs: state its size
  before and after, and whether the feature is in the default build.
- **Names.** `project()`. `bePrivate` is wrong in Rust, where private means visibility: `notBePublished`. One word for
  "has this name" across subjects (`haveNameMatching` is already in two packages; `areNamed` is new). Check
  `strings().that().match(…)` against eess-ts's `matching`. `unsafeBlocks()` is too narrow a name for what it selects.
- **The eight questions**: 1 yes to the order, as previews; 2 the cargo-deny lines now, the row saying its limits,
  taken out when step 1 ships; 3 turn the two lints on now; 4 `NOT_YET`, the generator built once for eess-py and
  eess-rs; 5 accept the crates at step 2 and not before; 6 the recorder on our own fixtures, public crates decided
  with step 3; 7 `project()`; 8 step 1 beside [plan 1062](../plans/1062-eess-py-after-its-first-release.md), steps 2 and
  3 behind eess-py's release, all before the Rust host.

### Architect

Recommends Split and sequence, with a disposition for each ask: step 1 accepted, reshaped, a plan of its own; step 2
accepted, reshaped, a plan after it; step 3 held; step 4 accepted, reshaped, as a family plan; the two clippy lints
rejected here, as correctly not this proposal's. Step 3 would be unheld by the decision record accepted with its
clauses 3 and 7 decided, after a two-hour spike that judges real rules over sets on tokio and rustix, and by a
decision on whether a cycle's identity moves to the kernel.

- **cargo-deny holds rules 1 to 3 today**, by the proposal's own measurement: turn
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s row `gated` now with the
  `[bans]` entries, as a record of its own, and let step 1 replace it. What step 1 then adds is what the proposal
  measured cargo-deny lacks, which is reason enough for it.
- **`notDependOn`, `onlyDependOn` and `beFreeOfCycles` are the family's words already** (eess-ts's, eess-mermaid's,
  eess-py's), not only Cargo's: say they are reused and mean the same relation.
- **[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) fits with no amendment**, on two conditions the
  gate sets: the home of a `NOT_YET` row must be an open plan the gate can read, so step 4 is a plan before step 1
  ships; and every other missing pair is named the same way when the Rust host exists.
- **The host's read of Cargo must stay thin**: the host runs Cargo and passes its bytes; every reading of them, and
  every refusal that depends on their content, is the engine's. The decision record's clause 1 should say "the host
  does not read what it sends", or three hosts drift.
- **"The engine reads no manifest" contradicts the first acceptance criterion** (corrected in place, above). Step 1 is
  not "no parser": someone reads `Cargo.toml` as text, for position and waivers at least, through a lexer the dialect
  lends ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)). No TOML reader is in `native/Cargo.lock`.
  It is a clause, a possible new crate, and tasks step 1 does not count.
- **Step 1 needs neither the lock nor the network.** Measured by the reviewer:
  `cargo metadata --no-deps --offline` in `native/`, 0.09 s, gives the ten members with each declared dependency's
  name, kind, `optional`, target and path, and `publish`, `edition`, `license`, `rust_version`; `resolve` is null. So
  the third refusal of step 1 need not exist, and the optional-dependency criterion is met by construction.
- **Critical for step 2: the macro brackets.** Token-level subjects (`strings()`, `comments()`) read them; item-level
  subjects (`attributes()`, `unsafeBlocks()`, `functions()`, nested `macroCalls()`) do not, and the decision record
  says whether that is a note or a cause. Add the criterion that a rule id inside `format!` reds.
- **The set arrives in step 2, not step 3**: the module tree is built there for test code, and a `mod` with several
  files, a file mounted into several crates and a file no tree reaches make "is this test code" a question with more
  than one answer or none. So the decision record is not short for step 2.
- **A set needs no new kernel kind.** Each use of it projects onto what the kernel has (forbid: any; allow: all; a
  cycle: the union of candidates, a false finding at worst; a filter: undecided). What must still be decided, and
  measured first: a set is a sound basis for a pass only if it is complete. The index's answer was outside the set 3
  times of 11,823; a bare name beside a glob of an unread crate is open by construction.
- **The decision record is needed before step 1, not before step 3**: its clauses 1 and 2 accepted first, clauses 3
  to 9 marked proposed, as [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) carries its own.
- **Kernel or dialect.** Nothing of steps 1 and 2 belongs in the kernel. A new refusal reason is a row in the
  kernel's closed list: name the rows in the plan. For step 3, `beFreeOfCycles` would be judged a third time (it is
  in eess-ts's engine and in eess-py's, neither through a kernel module the reviewer found): decide before step 3's
  plan whether cycle detection and its identity move to the kernel.
- **No build script, no procedural macro, no indexer and no network in a judging run**, in any host: that belongs to
  the recorder alone, on pinned fixtures. A wide comparison over public crates should not be planned here.
- **Order and size.** The order is right; keep `ra_ap_syntax` out of step 1's lock. Step 1 at 24 tasks is believable:
  say what they buy (plumbing every later step stands on), and add what the manifest read uncounted. Step 3 at 41 is
  the number not to trust; put none on it in a plan until its spike is done. Steps 1 and 2 at about 58, about 78 at
  the rate, is the figure to plan against.
- **The dogfood rule file is Python**, outside `npm run validate` and `check:fast`: say where the row is `gated`, that
  the job runs on a change to any manifest under `native/`, and give it its non-vacuity row there.

### Enforcement

Recommends Ship with changes: step 1 is falsifiable as written; step 2 and the path step each leave one fail-open
reading available to a plan, and the oracle's three laws are satisfied by an engine that answers wrongly in the
false-pass direction. Four changes close them, and none changes the proposal's shape.

- **Critical 1: a pass over unread macro brackets.** By
  [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) rule 4 a cause is a finding where the
  verdict depends on it, and for `notExist` over a file with a macro call it depends on the brackets. With 17,858
  macro calls in `native/crates` the note is on every run and read by no one. Making every macro call a cause would
  red every absence rule. The fail-closed reading is by polarity: a condition that asserts absence reads the tokens
  in the brackets (a string, `unsafe`, `name!`, a comment) and a match is a finding marked as found in a macro call's
  tokens; a condition that asserts presence does not count them. The same polarity settles `cfg_attr`: an `allow`
  inside it is an `allow` for a rule that forbids one, and a `deny` inside it is not the attribute for a rule that
  requires one.
- **Critical 2: test code has no undecided value, and the selection's source is not named.** The forms that are not
  exact all occur here: a compound `cfg` (`any(test, feature = "x")`, `not(test)`, `cfg_attr(test, …)`); a file
  mounted into a library and a test target at once; a file no module tree reaches; a `mod tests` inside a macro call.
  The proposal must also say whether `strings()` and its siblings select from the files on disk or from the files the
  module trees reach, and carry [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)'s
  form 22 into the first release's list. The only fixture for test code is a green one.
- **What is passed over.** A method call's target hides violations of rules the proposal gives to the path step:
  rule 23 is green on a helper's `.spawn()` where no path names `std::process`. When
  [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)'s two rows go `gated` on these rules, the
  mechanism checks "no path into `std::process` is written" and "no literal spells the file's name", which are
  narrower than the clauses, and the rows must say so.
- **Sets.** The proposal carries one half as a criterion and hands the rest to the decision record, which leaves
  `onlyImport`, `beFreeOfCycles`, `notCall` and any selector unbound. Bind it. The three sets the index's answer was
  not in were not read one by one, and each is a false pass under this very rule until explained.
- **The oracle's laws have no denominator.** An engine that declines everything, or answers every path with every
  module, satisfies all three. An engine that answers "exact" where the truth is a set passes the first law whenever
  the recording machine's configuration picks the candidate it kept, and the index cannot see it: it has one
  configuration. So each recorded case pins, for every place, which class the engine gave and a set's exact members;
  at least one fixture with a `cfg` pair is recorded under both configurations or carries a decided answer; and the
  recorder records twice and refuses on a difference.
- **Tier honesty is not stated.** One paragraph is owed: crates are exact (Cargo's own answer, a second evaluator); a
  file's facts are confirmed by a second parser and blind to what a macro makes; paths are confirmed by a second
  implementation of name resolution on one configuration, and unconfirmed for other `cfg` branches, primitive types'
  names and everything passed over.
- **Dogfood.** Step 1's sabotage row is the right shape and has no runner: `scripts/check-nonvacuity.mjs` runs no
  Python rule file. The new gate also needs its line in `CLAUDE.md`'s table. Step 2 names no row for rules 18, 21 and
  24; rule 21's must hold an id inside a macro call's brackets, and the two tests written by hand are deleted only in
  the pull request where the eess-rs rule is shown red on the sabotage each reds on.
- **Minor.** `notDependOn`: say direct, not transitive, and that rule 3 is written over every member not named. Say
  which string forms `strings()` reads (byte, raw, C strings, `concat!`). A refusal fails the run (it says "no
  verdict"). The reviewer also notes that the brief it was given listed rules for the first release that the proposal
  leaves with clippy.

### Corrections to this record

Marked in place, each because all three lenses or a measurement show the text was simply wrong:

- **The 48,921 agreements** were quoted under "What the two spikes found" without the caveat their source states.
- **"Names the manifest's line"** in the crates' acceptance criteria stands against "reads no manifest" in the sketched
  decision record, and Cargo's data holds no line.
- **Open question 7** did not say that eess-ts already exports a `workspace()`.

Everything else the reviews ask for is a design change, and waits for the ruling: the split into plans, the macro
brackets read by polarity, three-valued test code, the set's rule, `project()` and the other names, the uncounted work
of step 1, step 2 cut to its consumers, the tier paragraph, and the decision record before step 1.

## Review — 2026-12-28, the ruling

**Ruling: Split and sequence**

Ruled 2026-12-28 by the coordinator under the owner's delegation; the owner may overrule. The owner was asked for the
ruling, answered a later question "you decide", and that delegation is taken for this too. It is the recommendation
the three reviews above support: product and the architect by that name, and enforcement's "Ship with changes" for
step 1 with its changes made conditions here. These are not the owner's words.

### Disposition, per ask

| ask                                            | disposition        | owner, or what would unhold it                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ---------------------------------------------- | ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Step 1, crates                                 | Accepted, reshaped | [plan 1100](../plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md), with [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) (Proposed). Reshaped: `project()`; Cargo asked with `--no-deps --offline`; the manifest read for position and waivers, counted; 30 tasks, not 24; rule 5 not held, a weaker rule beside it (reworded 2026-12-28 on the architect's review of the plan: it read "held in two of its three parts")       |
| Step 2, a file's facts                         | Accepted, reshaped | a plan of its own, written when [plan 1100](../plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md) ships and not before. Reshaped: cut to the subjects that have a consumer (`macroCalls()`, `unsafeBlocks()`, `functions()` and `comments()` have none by this proposal's own table), under the conditions below                                                                                                                                         |
| Step 3, modules and paths                      | Held               | Unheld by both of: the clauses on sets and on a macro call read as items decided in a decision record, after a spike of two hours that judges real rules (`notImport`, `onlyImport`, `beFreeOfCycles`, and a filter) over sets on the macro-heavy project and the two-backend project of [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md); and a decision on whether a cycle's identity moves to the kernel |
| Step 4, TypeScript builders from a description | Accepted, reshaped | [plan 1101](../plans/1101-typescript-builders-generated-from-a-description.md). Reshaped: the family's and not eess-rs's, the one home of both `NOT_YET` rows of `scripts/check-api.mjs`                                                                                                                                                                                                                                                                         |
| The two clippy lints (rules 11 and 15)         | Rejected           | Not this proposal's, as it said itself, and done elsewhere: the owner had them turned on, in pull request #497                                                                                                                                                                                                                                                                                                                                                   |

### Conditions of the accepted asks

The points the three reviews agree on. Each binds the plan of the ask it names, and the text above is not rewritten to
them: where it says otherwise, this section holds.

- **The entry is `project()`.** eess-ts's `workspace()` means another thing. (Steps 1 and 2.)
- **What ships is a preview until module rules exist**, and is called one: "crate dependency rules for a Cargo
  workspace, preview". (Steps 1 and 2.)
- **The audience is said honestly**: a repository that already holds something with eess and also has Rust. A team
  that writes Rust only needs Python to write a rule until the Rust host exists, and is sent elsewhere for module rules.
  (Steps 1 and 2.)
- **`notDependOn` is direct**, and the family's existing words are reused with the meaning they have. (Step 1.)
- **A rule that forbids something reads the tokens inside a macro call's brackets**: a string, a comment, a macro's
  name, `unsafe`. A match there is a finding, marked as found in a macro call's tokens; a condition that asserts
  presence does not count them. The two tests written by hand are deleted only in the pull request where the rule that
  replaces each is shown red on the sabotage the test reds on, a rule id inside `format!(…)` among them. This replaces
  "of a macro call's brackets it reads nothing" under "What it declines, by name". (Step 2.)
- **Whether code is test code has three answers**, the third undecided
  ([ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) clause 6,
  [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)). (Step 2.)
- **What a rule does with a set**: a condition that forbids fires on any member; a condition that allows or requires
  needs every member; a set in a filter's place is undecided; an open set is a cause for a rule that would pass on it.
  This replaces "what a rule does with a set" in the list left to the review, under "Open questions". (Step 3, and
  step 2 where the module tree gives a file more than one answer.)

### Not ruled

The proposal's eight questions are answered by the dispositions and conditions but for two, which stay the owner's:
question 2 (the layering held by cargo-deny in the meantime) and question 6 as far as public crates go (a recorder
that runs other projects' build scripts; the architect asks that no wide comparison be planned).
