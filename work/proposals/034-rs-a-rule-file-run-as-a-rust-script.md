# Proposal 034 — rs: a rule file run as a Rust script

**State:** Draft — filed 2026-12-15, not reviewed; rust-script's documentation read, nothing measured.
**Priority:** Low — it shapes how a Rust project will run its rules once eess-rs exists; nothing
ships today that it changes.
**Origin:** self-found — the owner, 2026-12-15, for the planned Rust host.
**Affects:** nothing yet: the eess-rs plan, not yet written ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)).

## Problem

[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) decides that every host language
writes rules for every dialect, Rust included, and that a project needs only its own toolchain. Rust's
builders write the plan and judge it in process through `judge_with`, with closures as the host (lab
finding 6216, refined there). It does not say how a Rust project runs its rule file.

A TypeScript adopter writes `arch.rules.ts` and runs `eess-ts check arch.rules.ts`, or runs the rules
inside its test runner. A Rust adopter needs the same two ways: a standalone rule file a gate runs, and
rules inside its tests.

## Evidence

rust-script runs a single `.rs` file as a script, read on 2026-12-15 at <https://rust-script.org/>
(quoted from the page's text):

- a script declares its dependencies in the file, in an embedded manifest or a `// cargo-deps:` line;
- "The first invocation of the script will be slower as the script is compiled", and "subsequent
  invocations of unmodified scripts will be fast as the built executable is cached";
- `--force`: "Force the script to be rebuilt"; `--test`: "Compile and run tests";
- a shebang, `#!/usr/bin/env rust-script`, runs it on Unix;
- "Rust 1.74 or later is required".

Not on the page, and so not known: where the compiled script and its dependencies are kept, whether
dependencies are shared between scripts or built again per script, how a script's arguments are passed,
and the release date of the current version.

What it would compile is not small: eess-rs depends on the native engine's crates (the TypeScript,
Markdown, Mermaid, Gherkin and Python readers), which take minutes to build from cold on this
repository's machine.

## Proposed API

Two entries for a Rust project, both over the same Rust builders:

1. **Rules as a test of the adopter's crate** (`tests/architecture.rs`, run by `cargo test`): built
   once in the project's own target folder, with no extra tool. The main entry.
2. **A standalone rule file run by rust-script** (`eess.rs`, with a shebang and its dependencies in the
   file), for a gate that runs the rules alone, as `eess-ts check` runs a rule file. An option, if the
   spike below shows its first run and its cache are affordable.

## Alternatives considered

- **An eess-rs command that compiles a rule file itself,** as `eess-ts check` loads a rule file
  through jiti. It owns the build and its cache, at the cost of a second build tool to maintain.
- **A `[[bin]]` target in the adopter's crate,** run by `cargo run --bin`. Plain Cargo, but a rule
  file stops being one file.
- **Only `cargo test`.** No standalone file; a gate runs the test.

## Acceptance criteria

- A rule file run by rust-script gives the same verdicts and findings as the same rules run by
  `cargo test` (one rule set, two entries, compared whole).
- A rule that fails turns the script's exit code non-zero: a run that cannot fail is a defect
  ([ADR-009](../../adr/009-agent-first-failure-surfaces.md)).

## Open questions

- **The spike (about an hour):** the cold and the cached time of a rust-script rule file depending on
  eess-rs; whether a second rule script, or an edit to the first, builds the engine again or reuses
  it; where the build is kept and how large it is.
- How rust-script passes arguments to a script (the page does not say), for options such as
  `--format json`.
- Whether rust-script is maintained: the page shows no version and no date.
- Whether the standalone entry is worth a second way at all, or `cargo test` alone serves.

## Scope

In: how a Rust project runs eess-rs rules. Out: the Rust builders themselves, which are the eess-rs
plan's, and any change to the TypeScript or Python hosts.
