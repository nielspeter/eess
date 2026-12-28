# ADR-029: eess-rs reads its crates from Cargo's own data, and a manifest for position only

- **Status:** Proposed (2026-12-28). Drafted with
  [plan 1100](../work/plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md) on the ruling of
  [proposal 036](../work/proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), which the coordinator
  made that day under the owner's delegation. The owner has not read this wording: it is accepted or
  changed when it goes to `main`.
- **Extends:** [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  (clause 6, what a host may answer; clause 10's target, what a host may hold; clause 5's list of
  reasons) to eess-rs, the dialect that judges Rust.
- **Applies:** [ADR-012](./012-the-kernel-borrows-a-lexer-it-cannot-own.md) (the lexer a dialect
  lends, to a manifest's comments), [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)
  (cannot judge, to what is test code) and
  [ADR-026](./026-eess-py-reads-its-environment-from-the-interpreter.md)'s pattern (the host fetches
  what only the environment knows; the engine resolves over that data). The relations are prose,
  since the corpus gate reads only `**Extends:**`.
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
it, and reads a manifest only to say where a finding stands and what a comment waives. Nothing of
the project runs. Where Cargo gives nothing the run fails by a named reason, and where the source
does not say whether code is test code, that is a third answer and never a guess.**

1. **The host runs Cargo and passes what Cargo said, unread.** The builder's `project()` starts
   `cargo metadata --format-version 1 --no-deps --offline` in the project's folder and sends, as
   data in the request: whether Cargo could be started at all, its exit status, what it wrote to
   standard output and what it wrote to standard error. The host does not parse, filter or judge
   any of it. Every reading of Cargo's answer, and every refusal that depends on what it holds, is
   the engine's. The engine never starts Cargo. This is the one thing of eess-rs a host writes by
   hand, and it is the same few lines in every host.
2. **A crate, and what it depends on, are what Cargo's data declares.** The engine reads the
   members and their declared dependencies from that answer: each edge is direct, and carries its
   kind, its rename, its target and whether it is optional. It does not read the lock, the resolved
   graph, a registry or a feature's effect. A value Cargo has resolved (`edition`, `rust_version`,
   `license`, `publish`) is read as resolved: whether a manifest wrote it or inherited it is not
   known, and no rule of eess-rs may claim it.
3. **The engine reads a manifest for position and for waivers, and never for meaning.** For a
   finding about a crate or an edge it reads that crate's manifest, through the kernel's door, to
   find the line the name is written on; and it reads the manifest's comments for the family's
   waivers, through a masker built from the reader's own tokens
   ([ADR-012](./012-the-kernel-borrows-a-lexer-it-cannot-own.md)). What a crate is and what it
   depends on stay Cargo's. Two consequences are part of the decision:
   - **A place that is not found changes no verdict.** The finding stands at the manifest with no
     line. A waiver binds only to a line that was found, so a manifest the engine cannot place a
     name in can hide nothing.
   - **The reader is `toml_parser`**, pinned, a new crate in the lock with `winnow`. A reader of
     TOML written here would have to be right about four kinds of string before it could say what
     is a comment, and a comment that is misread is a waiver that suppresses a real finding.
4. **Nothing of the project runs, and nothing is fetched, in a judging run.** No build script, no
   procedural macro, no compiler, no indexer and no network request, in any host. A tool that
   records cases for eess-rs's own tests may run such things on its fixtures; that is not a judging
   run, and no verdict of an adopter's run rests on it.
5. **Where Cargo gives nothing, the rule is refused by name, and the run fails.** Three reasons
   join the closed list of
   [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5: Cargo
   could not be started; Cargo refused (a manifest it cannot read, a workspace it cannot load
   offline), with Cargo's own words; and an answer in a format the engine does not read. Each says
   what to do instead. None is ever a pass, a warning or an empty workspace.
6. **Whether code is test code has three answers.** For the step that reads Rust source:
   - **test**: it stands under `#[cfg(test)]` written exactly so, or under `#[test]`, or its file is
     reached only from a target Cargo calls a test, a bench or an example;
   - **not test**: none of these holds, no `cfg` above it names `test`, and its file is reached only
     from library and program targets;
   - **undecided**, otherwise: a `cfg` or `cfg_attr` that names `test` in any other form; a file
     reached from a test target and from one that is not; a file no module tree reaches; a `mod`
     declared inside a macro call.

   A filter over that fact follows
   [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md): an undecided subject is
   neither selected nor dropped, and is one unsuppressable finding for each rule whose verdict
   depends on it.

## Why this, and not the alternatives

- **The host reads Cargo's answer and sends crates.** Then each host holds a reader of Cargo's
  format, and three hosts drift: a field one reads as absent another reads as empty. The Python
  builder of eess-py reads the interpreter because only it can; any host can pass bytes on.
- **The engine starts Cargo.** The engine would spawn a process, which no engine of the family
  does, and a recorded case could not be replayed without Cargo on the machine.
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

## Consequences

- eess-rs's first step brings two crates into the lock, `toml_parser` and `winnow`, and no parser
  of Rust.
- A recorded case holds Cargo's answer as text, so it replays with no Cargo, and the engine's
  answer for a request is the same on every machine.
- A rule cannot say "this crate inherits its edition from the workspace". It can say which edition
  a crate has.
- A project whose `cargo` cannot answer offline (a workspace member that is a git dependency not
  yet fetched) is refused by name until it can.
- **Where the evidence is weaker than this decision:** that `cargo metadata --no-deps --offline`
  runs nothing of the project was read from what it printed and how long it took, not proven; and
  on a machine where `cargo` is a toolchain manager's proxy, starting it may fetch the toolchain a
  project pins. That is the machine's, before Cargo answers, and the plan measures it.

## Enforcement

Nothing is built: [plan 1100](../work/plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md)
builds clauses 1 to 5, and the plan of the step after it clause 6. Every row is `pending` and names
the mechanism that plan is to make; none cites a file that does not exist yet.

| Clause                                                                                                                   | Tier | Mechanism                                                                                                                                                                                                                                                                                                  | Status  |
| ------------------------------------------------------------------------------------------------------------------------ | ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| **1** — the host starts Cargo with those flags and passes its exit status and both outputs on                            | 2    | a test of each host's package that compares what the builder sends with what Cargo wrote for a fixture workspace, byte for byte. Not built                                                                                                                                                                 | pending |
| **1** — the host reads nothing of what it sends                                                                          | 1    | a check over the host's hook that it holds no reader of the answer; the shape is a rule over the Python package's source, which eess-py can write. Not built, and until it is this half rests on review                                                                                                    | pending |
| **1** — the engine never starts Cargo                                                                                    | 1    | a check over the engine crate's sources that no path names a process; it is the rule [ADR-026](./026-eess-py-reads-its-environment-from-the-interpreter.md)'s clause 1 also waits for, and needs the step of eess-rs that reads paths. Not built                                                           | pending |
| **2** — a declared dependency is an edge whatever Cargo resolved; an edge is direct and carries its kind                 | 2    | recorded cases over fixture workspaces (an optional dependency no feature turns on; a dev-dependency; a dependency for one target), replayed by the engine's runner and by a reference evaluator written apart from it. Not built                                                                          | pending |
| **2** — no rule claims where a resolved value came from                                                                  | 5    | the description of eess-rs's API holds no such condition; held by review of that description                                                                                                                                                                                                               | manual  |
| **3** — the manifest is read for position and waivers only: no verdict changes when it cannot be read                    | 2    | a recorded case judged twice, with the manifest as written and with it unreadable: the same findings but for their lines. Not built                                                                                                                                                                        | pending |
| **3** — a waiver binds only to a line that was found; a `#` inside a string is no comment                                | 2    | recorded cases for each string form of TOML and for a name the reader cannot place. Not built                                                                                                                                                                                                              | pending |
| **3** — the reader's licence is on the list                                                                              | 1    | cargo-deny over the lock, by the licence list in `native/deny.toml`, in CI's `native-lint`: it runs today and will judge the two crates the day they enter the lock                                                                                                                                        | pending |
| **4** — nothing of the project runs and nothing is fetched in a judging run                                              | 3    | a judging run of the recorded cases on a machine with no network and a fixture whose build script would leave a file behind: no file. Not built. That the engine's sources name no process and no socket is the Tier 1 half, and waits as clause 1's third row does                                        | pending |
| **5** — the three reasons are in the kernel's closed list, and each fails the run                                        | 2    | tests through the seam for each (no Cargo; a manifest Cargo refuses; another format), each asserting the reason's name and a non-zero exit of the host's command. Not built. The list itself is [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's, amended then | pending |
| **6** — test code has three answers, and an undecided subject is a finding where the verdict depends on it               | 2    | recorded cases for each undecided form named in the clause, each a rule that is red and not green. Belongs to the plan of the step that reads source; not built                                                                                                                                            | pending |
| Scope: paths, sets and macro calls read as items are not decided here                                                    | 5    | Context: the held ask of [proposal 036](../work/proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md)                                                                                                                                                                                                    | n/a     |
| Rationale: why not a reader in each host, the resolved graph, the manifests alone, no position, or a TOML reader of ours | 5    | Context; the measurements are the spikes' and this record's                                                                                                                                                                                                                                                | n/a     |
