# ADR-029: eess-rs reads its crates from Cargo's own data, and a manifest for position and waivers only

- **Status:** Proposed (2026-12-28). Drafted with
  [plan 1100](../work/plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md) on the ruling of
  [proposal 036](../work/proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), which the coordinator
  made that day under the owner's delegation. The owner has not read this wording: it is accepted or
  changed when it goes to `main`.
- **Extends:** [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  (clause 6, what a host may answer; clause 10's target, what a host may hold; clause 5's list of
  reasons) to eess-rs, the dialect that judges Rust.
- **Applies:** [ADR-012](./012-the-kernel-borrows-a-lexer-it-cannot-own.md) (a manifest's comments are
  lent to the kernel, by that record's section of 2026-12-19, which is itself proposed and not yet
  accepted: clause 3 rests on it), [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)
  (cannot judge, to what is test code) and
  [ADR-026](./026-eess-py-reads-its-environment-from-the-interpreter.md)'s pattern (the host fetches
  what only the environment knows; the engine resolves over that data). The relations are prose,
  since the corpus gate reads only `**Extends:**`.
- **Reviewed:** 2026-12-28 by the architect lens, after the validation below: accept with changes, of
  which one was this record's (the row for "nothing of the project runs" ran a stand-in for Cargo and
  could not go red); taken in, with clause 5's sentence on an older Cargo.
- **Validated:** 2026-12-28, by a second reader on the method of the `eess-adr-validate` skill, apart
  from its author. Its three critical and eleven important findings are taken into this text: the
  quantifier of clause 6, what clause 3 may read and how a waiver binds, clause 4's claim, clause 5's
  precedence, and seven of the enforcement rows.
- **Scope:** what the first two steps of eess-rs bind: the crates of a Cargo workspace, and one fact
  of the step after it, whether code is test code. **Paths, sets and macro calls read as items are
  not decided here.** They wait for the step that resolves paths
  ([proposal 036](../work/proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), its held ask), and
  come as an amendment of this record or a record of their own.
- **Context:** [spike 1067](../work/spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md),
  [spike 1095](../work/spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md),
  [spike 1096](../work/spikes/1096-what-plays-the-oracle-for-eess-rs.md), and the three reviews
  recorded in the proposal.

## The question

eess-rs judges Rust. Its first rules are about crates: which crate of a workspace may depend on
which. What a crate is, what it depends on and where its manifest lies are Cargo's answers, and no
source file says them. [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
puts reading and judging in the engine and lets a host hold only the rule language, the calls to the
caller's own functions, and the outside tools whose exact answers eess promises. So: who asks Cargo,
what is asked, who reads the answer, what the engine may read beside it, and what eess-rs does where
Cargo gives nothing.

One more thing is asked here because the next step's first filter rests on it: when is code test
code, and what is the answer when the source does not say.

## What was measured

- **Cargo answers for crates without the lock and without the network.** In this repository's
  `native/`, `cargo metadata --format-version 1 --no-deps --offline` took 0.09 s in the architect's
  review of the proposal and 0.16 s at a load of about 7 for this record (Cargo 1.100.0). It gives the
  10 members and, for each: its name, its manifest's path, its targets with their kinds, `edition`,
  `rust_version`, `license`, `publish`, its features, and every **declared** dependency with its
  name, its rename, its kind (normal, dev, build), `optional`, its target and, for a dependency by
  path, the path. `resolve` is `null`: nothing is resolved and nothing is fetched.
- **Without `--no-deps` it may want the network.**
  [Spike 1096](../work/spikes/1096-what-plays-the-oracle-for-eess-rs.md): asked of two public
  projects it downloaded 32 and 38 packages, and with `--offline` it refused by name.
- **The resolved graph is not the declared one.** An optional dependency no asked feature turns on
  is declared and absent from the graph Cargo resolved: 3, 6 and 2 in three public projects
  ([spike 1096](../work/spikes/1096-what-plays-the-oracle-for-eess-rs.md)).
- **Cargo's data holds no position and no comment.** A package's keys are `dependencies`,
  `manifest_path`, `targets` and the like; none is a line.
- **It holds values, not where they came from.** `edition`, `rust_version` and `license` are the
  values after a workspace's inheritance. `publish = false` reads as an empty list, and a crate with
  no `publish` line as `null`. Whether a manifest wrote a value or inherited it is not in the data.
  Nor is a manifest's `[lints]` table.
- **A reader of TOML that keeps positions and comments is two crates.** `toml_parser` 1.1.7
  (MIT OR Apache-2.0) and what it brings, `winnow` 1.0.5 (MIT): neither is in `native/Cargo.lock`
  today, both licences are on `native/deny.toml`'s list, both ask for a compiler older than the
  workspace's. `toml_edit` 0.25.22 brings those two and three more (`toml_datetime`, `toml_writer`,
  and itself).
- **What is test code is not always written.** In `native/crates` 153 modules are mounted with
  `#[path]` and 18 files are mounted into more than one crate; in a public project 402 of 824 files
  were reached by no module tree a reader without the compiler could build
  ([spike 1095](../work/spikes/1095-what-an-import-is-in-rust-and-what-cannot-be-had-without-the-compiler.md)).

## Decision

**Cargo answers for the crates. The host asks it and passes the answer on unread; the engine reads
it, and reads a manifest only to say where a finding stands and what a comment waives. eess starts
nothing but Cargo. Where Cargo gives nothing the run fails by a named reason, and where the source
does not say whether code is test code, that is a third answer and never a guess.**

1. **The host runs Cargo and passes what Cargo said, unread.** The builder's `project()` finds
   `cargo` on the path before it enters the project's folder, starts
   `cargo metadata --format-version 1 --no-deps --offline` there, and sends, as data in the request:
   whether Cargo could be started at all, its exit status, what it wrote to standard output and what
   it wrote to standard error. The host does not parse, filter, test or judge any of it, and raises
   nothing of its own for a status or an output: every reading of Cargo's answer, and every refusal
   that depends on what it holds, is the engine's. The engine never starts Cargo. This is the one
   thing of eess-rs a host writes by hand, and it is the same few lines in every host.
2. **A crate, and what it depends on, are what Cargo's data declares.** The engine reads the
   members and their declared dependencies from that answer: each edge is direct, and carries its
   kind, the package it names whatever it is renamed to, its target and whether it is optional. A
   crate that lies in the project's folder and is no member (an excluded or a vendored one) is no
   subject. The engine does not read the lock, the resolved graph, a registry or a feature's effect.
   A value Cargo has resolved (`edition`, `rust_version`, `license`, `publish`) is read as resolved:
   whether a manifest wrote it or inherited it is not known, and no rule of eess-rs may claim it.
3. **The engine reads a manifest for position and for waivers, and never to learn what a crate is
   or depends on.** For a finding about a crate or an edge it reads that crate's manifest, through
   the kernel's door, to find the line that writes it; and it lends the kernel the comments its
   reader found there, each from its `#` to the line's end and with its own line, for the family's
   waivers ([ADR-012](./012-the-kernel-borrows-a-lexer-it-cannot-own.md), the section of 2026-12-19:
   a masker cannot show a directive in such a file). It lends only what the reader's tokens say are
   comments. What follows is part of the decision:
   - **A place is found only when exactly one line of the manifest writes that edge**: its table's
     kind and target, and its name or the `package` it renames. The engine reads that much of a
     table to tell two lines apart, and nothing of it changes what Cargo said. More than one
     candidate is not found.
   - **A place that is not found removes no finding: it can only take a waiver away.** The finding
     stands at the manifest with no line, and a waiver, by a line or by a region, binds only to a
     finding whose line was found. So a manifest the engine cannot read, or cannot place a name in,
     hides nothing. It is not the unread source file of
     [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5: no
     verdict rests on it, so it refuses no rule.
   - **The reader is `toml_parser`**, a new crate in the lock with `winnow`. A reader of TOML
     written here would have to be right about four kinds of string before it could say what is a
     comment, and a comment that is misread is a waiver that suppresses a real finding.
4. **eess starts nothing but Cargo, with those flags, and asks it for nothing that builds or
   fetches.** In a judging run, in any host: no build script, no procedural macro, no compiler, no
   indexer and no request to the network is started by eess. What a toolchain manager does when
   `cargo` is its proxy, before Cargo answers, is the machine's (Consequences). A tool that records
   cases for eess-rs's own tests may run such things on its fixtures; that is not a judging run,
   and no verdict of an adopter's run rests on it.
5. **Where Cargo gives nothing, the rule is refused by name, and the run fails.** Three reasons
   join the closed list of
   [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5: Cargo
   could not be started; Cargo refused, with Cargo's own words; and an answer the engine does not
   read (another format, no JSON, no member, or a member without a field the engine reads, which an
   older Cargo's answer may lack: the refusal names the field). A non-zero exit is the second reason whatever
   standard output holds. An exit of zero is judged by standard output alone, and what Cargo wrote
   to standard error then decides nothing. Each reason says what to do instead. None is ever a pass,
   a warning or an empty workspace.
6. **Whether code is test code has three answers**, for the step that reads Rust source. Code may
   be reached at more than one place (a file mounted by two `mod` declarations, in one crate or
   two), so the answer is over every place it is reached at. A `mod` declaration's attributes hold
   for the file it mounts, and an inner `#![cfg(…)]` holds as the outer form does.
   - **test**: every place is under a `cfg` that is `test`, or an `all(…)` with `test` as a member,
     or under `#[test]`, or in a target whose kind Cargo calls `test` or `bench`;
   - **not test**: no place is, and no `cfg` above any place names `test` but as `not(test)`;
   - **undecided**, otherwise: some places test and some not; a `cfg` that names `test` in any other
     form; a `cfg_attr` whose attributes hold a `cfg`, a `path` or `test`; a file no module tree
     reaches; a file an `include!` names; a `mod` declared inside a macro call.

   An example target is not test code: a rule that leaves tests out still judges it. A `cfg_attr`
   that adds no `cfg`, `path` or `test` (one that sets a lint's level) is not read for this fact,
   and `cfg!(test)` in an expression is not a `cfg` above the code: the code stays in the rule. A
   filter over the fact follows
   [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md): an undecided subject is
   neither selected nor dropped, and each cause (the attribute, the file, the macro call) is one
   unsuppressable finding for each rule whose verdict depends on it.

## Why this, and not the alternatives

- **The host reads Cargo's answer and sends crates.** Then each host holds a reader of Cargo's
  format, and three hosts drift: a field one reads as absent another reads as empty. The Python
  builder of eess-py reads the interpreter because only it can; any host can pass bytes on.
- **The engine starts Cargo.** A recorded case could then not be replayed without Cargo on the
  machine, and the engine would start a process to learn what a project is, which no engine of the
  family does (the kernel starts `git` for a diff, and eess-ts's a checker: neither is how a
  project is read).
- **The resolved graph, for the dependencies.** It is the graph of one set of features on one
  platform, it needs the lock and may need the network, and it leaves out what a rule about
  layering most needs to see: a dependency that is declared and not yet turned on.
- **Read the manifests and not Cargo.** A manifest inherits, renames, patches and takes a path from
  the workspace's root. Reading that right is writing Cargo again.
- **No position: a finding names the manifest and no line.** Then a waiver in a manifest cannot be
  bound to one edge, and the family's waivers would not exist for this dialect, or would bind to a
  whole file.
- **A TOML reader of our own.** It adds no crate and a second parser of a format with four kinds
  of string and two kinds of table, for which the fail-closed reading still needs every string
  right.
- **Test code as yes or no.** Every "outside tests" rule removes what it calls test code from its
  selection. A subject wrongly called test code leaves the rule and the rule is green on it.
- **An example as test code.** It would take five folders of this repository's own out of every
  such rule without a word. A caller who wants examples out names them by their folder.
- **Every `cfg_attr` that names `test` as undecided.** Four modules here, one a crate's root, carry
  `#![cfg_attr(not(test), deny(…))]`, which gates no code: a whole crate would be one unsuppressable
  finding of every such rule.

## Consequences

- eess-rs's first step brings two crates into the lock, `toml_parser` and `winnow`, and no parser
  of Rust.
- A recorded case holds Cargo's answer as text, so it replays with no Cargo. For its crates and
  edges the engine's answer is then the same on every machine; a finding's line and what a comment
  waives are read from the manifests on the disk, which Cargo's answer names by absolute paths, so
  a case places its manifests where its answer says.
- A rule cannot say "this crate inherits its edition from the workspace". It can say which edition
  a crate has.
- Clause 3 stands on a section of [ADR-012](./012-the-kernel-borrows-a-lexer-it-cannot-own.md) that
  is proposed and not accepted. Should it be rejected, a manifest has no waivers and findings keep
  their lines.
- **Where the evidence is weaker than this decision:** that `cargo metadata --no-deps --offline`
  runs nothing of the project was read from what it printed and how long it took, not proven:
  clause 4's row is that proof. And on a machine where `cargo` is a toolchain manager's proxy,
  starting it may fetch the toolchain a project pins, before Cargo answers. The plan measures it.

## Enforcement

Nothing is built: [plan 1100](../work/plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md)
builds clauses 1 to 5, and the plan of the step after it clause 6. Every row that names a mechanism
is `pending` and says what that plan is to make; one is `manual` and two are context. None cites a
file that does not exist yet. A Tier 1 row goes `gated` only with a committed violation that shows
it red.

| Clause                                                                                                                                                                          | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | Status  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| **1** and **4** — each host starts Cargo once, with those flags, passes its status and both outputs on, and starts nothing else (a row set for each host as that host is built) | 2    | each host's own command run over a fixture workspace with `cargo`, `rustc` and `rust-analyzer` on the path replaced by programs that write down how they were started: exactly one start, `cargo metadata --format-version 1 --no-deps --offline`, and no other; what the host sends is what the stand-in wrote, byte for byte, for an answer, for bytes that are no JSON with exit 0, and for exit 101 with words on standard error, and the host raises nothing of its own. Not built                                                                                                                                             | pending |
| **1** — no host reads what it sends                                                                                                                                             | 1    | a check over each host's hook that it holds no reader of the answer; the shape is a rule over the Python package's source, which eess-py can write. It is narrower than the clause (a branch on the exit status is no reader), which is why the row above runs the hook. Not built                                                                                                                                                                                                                                                                                                                                                  | pending |
| **1** — the engine never starts Cargo                                                                                                                                           | 1    | clippy's `disallowed_types` for `std::process::Command`, denied in eess-rs's engine crate as the read's door is denied in its modules (the list in `native/clippy.toml`). It is narrower than the clause: it does not see a process started by the kernel or by a dependency. Not built                                                                                                                                                                                                                                                                                                                                             | pending |
| **2** — a declared dependency is an edge whatever Cargo resolved; an edge is direct and carries its kind and the package it names                                               | 2    | recorded cases over fixture workspaces: an optional dependency no feature turns on; a dev-dependency; a build-dependency; a dependency for one target; a dependency renamed (`ok = { package = "forbidden" }` is an edge to `forbidden`); and A to B to C, where a rule about A and C is green. Replayed by the engine's runner and by a reference evaluator written apart from it. Not built                                                                                                                                                                                                                                       | pending |
| **2** — no rule claims where a resolved value came from                                                                                                                         | 5    | the description of eess-rs's API holds no such condition; held by review of that description                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | manual  |
| **3** — a manifest never changes what Cargo said, and a place not found removes no finding                                                                                      | 2    | one recorded case judged three times: as written; with the manifest unreadable (with no waiver in it, the same findings but for their lines; with one, the waived finding returns); and with a manifest that declares other dependencies than the recorded answer (the findings are the answer's). Not built                                                                                                                                                                                                                                                                                                                        | pending |
| **3** — a place is found only when one line writes the edge; a waiver binds only to a found line; only the reader's comments are lent                                           | 2    | recorded cases: one name under two kinds with a waiver on one, and the other stays red; a name on two lines of one kind is not placed; a `#` in each of TOML's four string forms waives nothing; a finding with no line under a region open over the whole manifest stays red. Not built                                                                                                                                                                                                                                                                                                                                            | pending |
| **3** — the reader's licence is on the list                                                                                                                                     | 1    | cargo-deny over the lock, by the licence list in `native/deny.toml`, in CI's `native-lint`: it runs today and will judge the two crates the day they enter the lock                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | pending |
| **4** — nothing of the project runs                                                                                                                                             | 2    | each host's own command, with the real `cargo` of the pinned toolchain and no stand-in, over a fixture whose build script and whose procedural macro would each leave a file behind: no file. The same fixture under a command that does build (`cargo check`) leaves both, so the fixture is shown able to tell. Not built                                                                                                                                                                                                                                                                                                         | pending |
| **5** — the three reasons are in [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's list, and each fails the run                      | 2    | tests through the seam and through each host's command: no Cargo; a manifest Cargo refuses, with its standard error in the finding; a non-zero exit with readable JSON on standard output (the second reason); exit 0 with warnings on standard error (no refusal); another format; an answer with no member. Each asserts the reason's name, its remedy and a non-zero exit, and that following the remedy clears it. Not built. The reasons are constants of eess-rs's engine crate, as that list's newest reason is its dialect's (`native/crates/eess-ts-native/src/project/unread.rs`); the list in the record is amended then | pending |
| **6** — test code has three answers                                                                                                                                             | 2    | recorded cases for each of the three: for each exact `test` form, a rule that is green with the subject left out and `examined` pinned; for `not test`, a rule red on the subject's own violation and on no cause; for each undecided form, a rule red by its cause, and still red under an exclusion, a warning and a waiver; and for each near miss (a file mounted under `#[cfg(test)]` at one place and plainly at another; a file an `include!` names; an example; a lint's `cfg_attr`), that it is not `test`. Belongs to the plan of the step that reads source; not built                                                   | pending |
| Scope: paths, sets and macro calls read as items are not decided here                                                                                                           | 5    | Context: the held ask of [proposal 036](../work/proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | n/a     |
| Rationale: why not a reader in each host, the resolved graph, the manifests alone, no position, a TOML reader of ours, or two answers for test code                             | 5    | Context; the measurements are the spikes' and this record's                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | n/a     |
