# Plan 1100: eess-rs, crate rules over a Cargo workspace

## Status

- **State:** Draft — written 2026-12-28 on the ruling of
  [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md); revised the same day on the architect's
  review of it (accept with changes). Not Ready. It waits for three things: for
  [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md), which is Proposed and which the owner has
  not read; for [plan 1101](./1101-typescript-builders-generated-from-a-description.md) to exist as the home of
  `TypeScript eess-rs` (it does, as a Draft); and, for task 10 alone, for
  [ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)'s section of 2026-12-19 (a dialect lends its
  comments), which is proposed and not accepted. The code that section describes exists, so that is a condition on a
  status and not on work.
- **Where it lands:** an integration branch, `eess-rs`, cut from `main` when the first pull request is ready. Each
  reviewed group of tasks is a pull request into it, and it is merged into `main` once, when the step ships, as
  eess-py's was: `main` never holds an engine crate and a feature of the binding that nothing can call.
- **Implements:** [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), its ask "Step 1, crates"
- **Priority:** Medium — it extends reach by one small thing, and it turns one `pending` row of
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) `gated`: clause 1, "only the
  cross-validation crate depends on dialect crates".
- **Effort:** Medium to Large — 30 tasks of an hour or two: the proposal's 24, and 6 the reviews found uncounted (the
  manifest read for position and waivers, 3; the three refusals, 1; the row that shows this
  repository's own rule red, 1; what Cargo's proxy does on a machine without the toolchain, 1).
- **Created:** 2026-12-28
- **Ruled:** 2026-12-28 by the coordinator under the owner's delegation ("you decide"); the owner may overrule. The
  ruling is Split and sequence, and this is its first accepted ask, reshaped.
- **Conditions of the ruling that bind this plan:** the entry is `project()`; what ships is called a **preview** until
  a later step has module rules; the audience is said honestly (a repository that already holds something with eess
  and also has Rust; a team that writes Rust only needs Python to write a rule until the Rust host exists);
  `notDependOn` is direct; the family's existing words are reused with the meaning they have.
- **Context:** [spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md),
  [spike 1095](../spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md),
  [spike 1096](../spikes/1096-what-plays-the-oracle-for-eess-rs.md), and the three reviews recorded in the proposal.

## Problem

Ten crates under `native/crates` judge every rule eess runs. The rule their architecture rests on, that the kernel names
no dialect and a dialect names the kernel alone, is held by review of ten manifests.
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s enforcement row for it says
"a workspace check over the engines' crates (`native/Cargo.toml`); not written". No dialect of eess reads a Cargo
workspace.

This plan builds the smallest thing that holds it in the family's own report: a dialect, eess-rs, that in this step
reads Cargo's own data about crates and no Rust source. It is also the plumbing every later step of eess-rs stands on
(the engine crate, the seam's feature, the description, Python's builders, the reference evaluator, the job in CI), and
that is most of what its tasks buy: a script of forty lines would hold the same six rules.

## What is decided

By [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md), Proposed: the host starts
`cargo metadata --format-version 1 --no-deps --offline` and passes what Cargo said on unread; the engine reads the
members and their declared dependencies from it; the engine reads a manifest for a finding's position and for waivers
only, with `toml_parser`; eess starts nothing but Cargo; no Cargo, a refusal of Cargo's and an
answer the engine does not read are refusals by name.

By this plan, each overrulable:

- **A crate resides in the folder of its manifest**, and the words are eess-ts's for a folder: `resideInFolder`, and
  beside it `doNotResideInFolder`, formed as eess-py forms `doNotResideIn`. (Decided 2026-12-28 on the architect's
  review of this plan: it first used eess-py's `resideIn`, which is a glob over a file's path, for a folder.) The glob
  is matched against one thing: the folder that holds the crate's manifest, as a path from the workspace's root, with
  no slash at its end (`crates/eess-seam`; a crate at the root is the empty path). So `crates/eess-kernel-native`
  names one crate exactly, `crates/*` every crate one folder down, and `**/vendor/**` a crate whose folder has a
  `vendor` folder above it: rules 1 and 6 read the same way. "Every crate but these" needs no new negated name
  filter.
- **A dependency is direct.** `notDependOn(x)` is red when a manifest of the selected crate declares `x`. A crate that
  reaches `x` through another crate is not a finding of that rule; a layering is written as a rule for each layer, or
  over every crate not named (rule 3 below).
- **Every kind counts unless the rule says otherwise.** A dev-dependency, a build-dependency, an optional dependency and
  a dependency for one target are edges, and the finding's element says which (`eess-seam -> eess-seam (dev)`). The
  option `kinds` narrows it, and a rule that narrows says what it left out.
- **`thirdParty()` is every package that is not a member of the workspace**, a vendored crate taken by its path among
  them. `members()` is the workspace's own. The standard library is not in Cargo's data and has no selector here.
- **The words.** Reused, with the relation they already name: `notDependOn` and `onlyDependOn` (eess-ts's slices,
  eess-mermaid), `resideInFolder` and `haveNameMatching` (eess-ts), `doNotResideInFolder` after eess-py's `doNotResideIn`, `thirdParty`
  (eess-py: what the project does not own), `notExist`, `expectEmpty`, `expectNonEmpty`, `because`, `rule`,
  `excluding`, `check`, `warn`, `violations` (the kernel). New: `crates`, `cratesNamed`, `members`,
  `notBePublished`, `haveEdition`, `haveLicense`. The proposal's `bePrivate` is not used: in Rust private means
  visibility.

## The six rules, written out

Rules 1 to 6 of the proposal's list, as Python writes them, each with the fixture that must make it red. `p` is
`project("native")`.

**Rule 1, the kernel names no dialect.**

```python
crates(p).that().reside_in_folder("crates/eess-kernel-native").should().only_depend_on(third_party())
```

Red: the kernel's manifest gains `eess-md-native = { path = "../eess-md-native" }`. The finding's element is
`eess-kernel-native -> eess-md-native`, at that line of the kernel's manifest. Red also as a dev-dependency.
`examined` is 1.

**Rule 2, a dialect names the kernel alone.**

```python
crates(p).that().reside_in_folder("crates/eess-{ts,md,mermaid,gherkin,py}-native").should() \
    .only_depend_on(crates_named("eess-kernel-native"), third_party())
```

Red: eess-md's manifest gains eess-ts. `examined` is 5. A glob alternative that names no crate (`py` after a rename) is
a finding of its own ([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)).

**Rule 3, the cross-validation crate and the seam alone name a dialect, and a host library names the seam alone.**
Three rules, the first two over every crate not named, so that a crate added tomorrow is judged with no edit:

```python
crates(p).that().do_not_reside_in_folder("crates/eess-crossvalidate-native", "crates/eess-seam").should() \
    .not_depend_on(crates_named("eess-{ts,md,mermaid,gherkin,py}-native"))
crates(p).that().do_not_reside_in_folder("crates/eess-seam", "crates/eess-seam-{node,python}").should() \
    .not_depend_on(crates_named("eess-seam"))
crates(p).that().reside_in_folder("crates/eess-seam-{node,python}").should() \
    .only_depend_on(crates_named("eess-seam"), third_party())
```

Red: a new member `crates/eess-new` that depends on eess-ts reds the first without the rule being edited; the Node
library gaining the kernel reds the third. The seam's dev-dependency on itself is why the seam is left out of the
second by its folder and not by an exclusion.

**Rule 4, no crate of ours is published.**

```python
crates(p).should().not_be_published()
```

Red: a member's manifest loses `publish.workspace = true`. Cargo's data then has `publish: null` for it, where a crate
that is not published has an empty list. `examined` is 10.

**Rule 5, every crate takes its edition, compiler version and licence from the workspace: rule 5 is not held; a
weaker rule beside it is.** Cargo's data gives the value a crate ends up with and not whether its
manifest wrote it or inherited it, and [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) clause
2 forbids a rule to claim it. What can be written is the value:

```python
crates(p).should().have_edition("2024").and_should().have_license("MIT")
```

Red: a member's manifest writes `edition = "2021"`. A member that writes `edition = "2024"` itself, and inherits
nothing, is green: the rule holds what the crates are, not how they say it. **The compiler version is left out on
purpose**: a value written in the rule file would be a third place to edit when the toolchain is raised, and
`CLAUDE.md` asks for the pin, `rust-version` "and nothing else in one deliberate edit". The same reason holds for the edition, only less often. So this step holds five of the proposal's six rules (1, 2, 3,
4 and 6). What stands beside rule 5 is another property: the value a crate has, and in none of its parts where the
value came from.

**Rule 6, no member lies under a `vendor` folder.**

```python
crates(p).that().reside_in_folder("**/vendor/**").should().not_exist()
```

Red: a fixture workspace whose `members` takes in a crate under `vendor`. A selection that matches nothing passes here,
as every `notExist` rule's does: matching nothing is its purpose
([ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md)).

## Tasks

Each is an hour or two. The first pull request is tasks 1 to 5; the last is tasks 26 to 30. All of them go into the
branch `eess-rs`, which is merged into `main` once.

**A. The engine reads Cargo's data and answers one rule** (the first pull request)

| #   | task                                                                                                                                                                                                                                                      |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | The crate `eess-rs-native` in the workspace, with the workspace's lints and clippy's denial of `std::process::Command` in it, and the seam's feature for it: a request for it is refused by name until task 4                                             |
| 2   | The request's shape in the plan's schema: Cargo's answer as the host sends it (started or not, the exit status, both outputs) and the project's root                                                                                                      |
| 3   | The engine's reading of `cargo metadata`'s format 1 without dependencies: the members, where each resides, its declared dependencies with kind, rename, target, `optional` and path; which of them is a member; another format refused by its number      |
| 4   | One rule judged through the seam: `crates().that().resideInFolder(…).should().notDependOn(cratesNamed(…))`, with its receipt and `examined`, the element an edge, the file the manifest and no line yet                                                   |
| 5   | The first recorded cases (fixture workspaces as Cargo's answer and their manifests), their runner in the crate's tests, and a reference evaluator in Python over the same answer, written apart from the engine, that gives each case's expected findings |

**B. Refusals, position and waivers**

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 6   | The three reasons (no Cargo; Cargo refused, with its words; an answer the engine does not read), each a constant of `eess-rs-native` as `source-file-not-read` is eess-ts's (`native/crates/eess-ts-native/src/project/unread.rs`): the kernel crate is not edited. Each fails the run through the seam. With them the amendment of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's list in that pull request |
| 7   | `toml_parser` at an exact version and `winnow` in the lock: the licence check, the binding's notices regenerated, the changeset; a manifest read through the kernel's door                                                                                                                                                                                                                                                                                         |
| 8   | The place of a name in a manifest: a plain key, a dotted table, an inline table, a target's table, `workspace = true`, a rename by `package`; a place is found only when one line writes the edge (one name under two kinds is two places; a name twice under one kind is none); a finding's line and column                                                                                                                                                       |
| 9   | A name that cannot be placed: the finding stands at the manifest with no line. The case judged twice, with the manifest readable and not, gives the same findings but for their lines                                                                                                                                                                                                                                                                              |
| 10  | The reader's comments lent to the kernel ([ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md), its section of 2026-12-19, proposed) and the family's waivers in a manifest: a `#` in each of the four string forms is no comment; a waiver, by a line or a region, binds only to a finding whose line was found                                                                                                                                   |

**C. The rule language**

| #   | task                                                                                                                                                                                                           |
| --- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 11  | The filters `resideInFolder`, `doNotResideInFolder` and `haveNameMatching`, with the kernel's diagnosis of a glob that matches nothing                                                                         |
| 12  | The selectors `cratesNamed`, `members` and `thirdParty`: a name or an alternative that names no crate is a finding                                                                                             |
| 13  | `notDependOn` and `onlyDependOn`: direct, every kind unless `kinds` narrows it, the kind and the target in the element, and what a narrowed rule left out said beside its verdict                              |
| 14  | `notBePublished`, `haveEdition`, `haveLicense` and `notExist`                                                                                                                                                  |
| 15  | The kernel's terminal for the dialect: `check`, `warn`, `violations`, `because`, `rule`, `excluding` with a stale exclusion as a finding, `expectEmpty`, `expectNonEmpty`, an empty selection red              |
| 16  | Aligned with the family from the start, as eess-py's audit found late: rule-file findings, one report for one failure, the dead-glob diagnosis, the words of a rule's sentence, every field of `--format json` |

**D. Rules written in Python**

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 17  | The description, `native/api/eess-rs.json`, as the dialect's source from its first day, held by the seam's schema test; `TypeScript eess-rs` named in `check:api`'s `NOT_YET` with [plan 1101](./1101-typescript-builders-generated-from-a-description.md) as its home                                                                                                                                                                                                                                                                         |
| 18  | Python's builders generated by the emitter there is, in a package of their own beside eess-py's, typed under `mypy --strict`                                                                                                                                                                                                                                                                                                                                                                                                                   |
| 19  | The hook, the one thing written by hand: `project()` starts Cargo with the decided flags, with no shell, and passes its status and both outputs on. A test runs it with `cargo`, `rustc` and `rust-analyzer` replaced by programs that write down how they were started: one start, the decided flags, and what it sends is what the stand-in wrote, byte for byte, for an answer, for no JSON and for exit 101                                                                                                                                |
| 20  | Nothing of the project runs, shown: the host's command with the real `cargo` of the pinned toolchain over a fixture whose build script and whose procedural macro would each leave a file behind leaves none, and `cargo check` over the same fixture leaves both, so the fixture can tell. With it, an hour's spike: what starting `cargo` does where it is a toolchain manager's proxy and the project's pinned toolchain is absent (does it fetch?), and what the hook does about it. That ends in a sentence in the documents or a refusal |
| 21  | The replay: each recorded plan written back as its Python rule makes the plan again (`check:api`'s law for a host)                                                                                                                                                                                                                                                                                                                                                                                                                             |
| 22  | The acceptance criteria as tests, each red through `rule.check()` and through `eess check`: the six fixtures above; a name that names no crate; an empty selection; the three refusals, each with a non-zero exit                                                                                                                                                                                                                                                                                                                              |
| 23  | The reference evaluator finished, and the engine held to it over the recorded cases and over generated workspaces (random members and edges): the two answers agree whole                                                                                                                                                                                                                                                                                                                                                                      |

**E. Proof, this repository, and the release**

| #   | task                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 24  | A sabotage row for each branch of the engine that decides something (a kind dropped, an optional edge dropped, a member taken for third party, a waiver bound to a line not found), each shown red by a recorded case                                                                                                                                                                                                                                                                                                                                                                                                                         |
| 25  | The wheel and the Node library carry the dialect; the Python package's metadata; the changesets; what `check:release` asks                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| 26  | The rules above in this repository's Python rule file, `arch_rules.py`, each with its id, its reason and its fix                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| 27  | CI: `py-tests` runs them, as it runs that file today, and on a change to any manifest under `native/`; the run's summary line and its row in `CLAUDE.md`'s table of gates                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| 28  | The row that shows them red: a test beside `packages/py/tests/test_arch_rules.py`, parametrised as its `JUDGED` is, that runs the real rule file over a copy of `native/`'s manifests and plants once for each rule, each asserting that rule's own id and a non-zero exit: the kernel to a dialect (rule 1), a dialect to a dialect (rule 2), a new member to a dialect (rule 3), a host library to the kernel (rule 3). See "The copy, and Cargo on the path" below                                                                                                                                                                         |
| 29  | The documents: a page for the preview that says who it is for, that Python is needed to write a rule, what it does not read (no Rust source), and which other tools hold module rules today; the README's Packages table                                                                                                                                                                                                                                                                                                                                                                                                                      |
| 30  | The done run: [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s row for clause 1 `gated` by the rule file and task 28's test, **and reworded to the fact**: the seam depends on the dialects too, by six optional edges, and rule 3 leaves it out by its folder, so "only the cross-validation crate" becomes "the cross-validation crate and the seam alone"; [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md)'s rows set from the tree, the rows that say "each host" for the Python host alone and still `pending` for the others; the proposal's row; this plan closed |

### The first pull request

Tasks 1 to 5: the engine reads Cargo's answer for a fixture and answers one rule, red and green, with its receipt, and a
second answer in Python agrees. No host, no builder, no manifest read, no new crate in the lock.

### The last pull request

Tasks 26 to 30: this repository's rule file judges `native/` in CI, a test plants once for each
rule and sees that rule red by its id, and [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
row goes from `pending` to `gated`.

### The copy, and Cargo on the path (task 28)

- **A copy of the manifests alone is refused by Cargo.** Tried 2026-12-28: every manifest under `native/`, the lock and
  the toolchain file, copied to an empty folder: `cargo metadata --no-deps --offline` exits 101 ("failed to parse
  manifest": a package with no target file). With an empty file at `src/lib.rs` of each crate and at each `path` a
  manifest names for a target, it exits 0 and gives the 10 members. So the copy is the manifests and those stubs,
  and the test first asserts that the copy as it stands is green, so that a red is the plant's and not Cargo's.
- **Cargo is not on that test's path today.** Its helper runs `eess` with `PATH=/usr/bin:/bin` and nothing else of
  the environment; there `cargo` is not found, which is the first refusal, and a fair first case for its remedy.
  `py-tests` has Rust (the repository's own action installs the pinned toolchain before the wheel is built), and
  `cargo` there is a toolchain manager's proxy, which needs its own folder on the path and to know its home. So the
  helper of this test passes on the folder `cargo` was found in and the proxy's home, and names the toolchain it
  expects; and one case runs with the bare path and asserts the refusal by its name.
- **The proxy.** With the copy's toolchain file beside the manifests the proxy picks the pinned toolchain, which CI
  has installed. On a machine that lacks it the proxy may fetch it: task 20's spike says what the hook does then.

### What the reviews found uncounted, and where it is counted

- **The manifest read for position and waivers**: tasks 8, 9 and 10, and the two crates of task 7.
- **The three refusals**: task 6. The reviews called the list the kernel's; read on 2026-12-28, the kernel crate holds
  no enumerated type of refusals, and the newest reason of
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5 is a constant in
  its dialect's crate. The three are eess-rs's the same way, so this dialect makes no edit to the kernel.
- **A runner for a Python rule file in the non-vacuity matrix.** Read on 2026-12-28: `scripts/check-nonvacuity.mjs` runs
  commands from Node in the Node jobs and starts no Python, and the family already shows a Python rule file red
  another way: `packages/py/tests/test_arch_rules.py` runs the repository's real `arch_rules.py` over a copy with a
  planted import, in `py-tests`, which has the wheel. Task 28 follows that. The matrix is not taught Python by this
  plan, so the row is a test in `py-tests` and not a row of `check:nonvacuity`; if the owner wants it in the matrix, that
  is a task this plan does not count (a Python with eess installed in the matrix's jobs).
- **Not found by the reviews**: task 20, and that rule 5 cannot be written as stated.

## Files changed

- `native/crates/eess-rs-native/` (new), `native/crates/eess-seam/` (a feature, a request), `native/Cargo.toml` and
  `native/Cargo.lock` (two crates), `native/conformance/` (cases, the schema, the recorder's evaluator),
  `native/api/eess-rs.json` (new). Nothing under `native/crates/eess-kernel-native/`.
- `packages/rs/` (new: the Python package), `scripts/check-api.mjs` (one `NOT_YET` row), `packages/binding/` (notices).
- `arch_rules.py`, `packages/py/tests/` or the new package's tests (task 28), `.github/workflows/ci.yml`,
  `CLAUDE.md` (the gates' table, and the ADR index if the record's status moves),
  `adr/025-…` and `adr/029-…` (rows), `docs/` (one page), `README.md` (the Packages table).

## Test inventory

- The engine's recorded cases: Cargo's format read; each kind of edge; an optional dependency; a dependency for one
  target; a rename; a member under `vendor`; `publish` in its three forms; the six rules' fixtures.
- The manifest: each TOML form of a dependency placed; a `#` in each string form; a name not placed; the verdict the
  same with the manifest unreadable.
- The refusals: no Cargo; a manifest Cargo refuses; another format; no member; a field the engine reads that an older
  Cargo's answer lacks.
- Nothing runs: a fixture whose build script and whose procedural macro would each leave a file behind, under the
  host's command (no file) and under `cargo check` (both files).
- The host: what the hook sends against what Cargo wrote; the replay; the types.
- The laws: the engine against the reference evaluator, recorded and generated.
- This repository: `arch_rules.py` green over `native/` and over the copy as it stands, and red over the copy with
  each of four plants, by that rule's id; and refused by name with no Cargo on the path.

## Out of scope

- **Everything that parses Rust**: a file's facts, attributes, strings, comments, macro calls, test code, modules,
  paths. They are the proposal's later asks; `ra_ap_syntax` does not enter the lock here.
- **TypeScript's builders**: [plan 1101](./1101-typescript-builders-generated-from-a-description.md).
- **Rust as a host** ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md),
  [proposal 034](../proposals/034-rs-a-rule-file-run-as-a-rust-script.md)).
- **The resolved graph, features, the lock, the registry**; a transitive dependency rule; cycles between crates, which
  Cargo refuses but for dev-dependencies.
- **A diagram of crates held against Cargo's graph** (a crossvalidate binding): the natural consumer after this step,
  named by the product review, and a proposal of its own.
- **Rules 8 and 9 of the proposal's list** (the `[lints]` table; the toolchain's three files): Cargo's data does not
  hold them.
- **Holding the layering by cargo-deny in the meantime**: the proposal's question 2, a change of its own if it is
  wanted.

## For the owner

1. **The ruling itself.** It is the coordinator's, under delegation. The three reviews were not of one name (two Split
   and sequence, one Ship with changes), so it is the owner's to confirm or overrule.
2. **A new published package and its release**: `packages/rs`, a Python package of its own, released under the name
   of a preview. Publishing is the owner's.
3. **[ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)'s section of 2026-12-19**, accepted or not:
   a manifest's waivers stand on it.
4. **The proposal's questions 2 and 6**, which the ruling leaves open: the layering held by cargo-deny in the
   meantime, and a recorder run over public crates.
5. **Whether the non-vacuity matrix is to learn Python**, or the row stays a test in `py-tests` as this plan has it.
6. **Two new crates in the lock**, `toml_parser` and `winnow`: a new crate is a decision, and reading
   [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) clause 3 is where it is made.

## Progress

- [ ] A. Tasks 1 to 5: the first pull request.
- [ ] B. Tasks 6 to 10: refusals, position and waivers.
- [ ] C. Tasks 11 to 16: the rule language.
- [ ] D. Tasks 17 to 23: rules written in Python.
- [ ] E. Tasks 24 to 30: proof, this repository, and the release.
