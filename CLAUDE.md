# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**eess** is a deterministic "compiler for specs" that grounds AI coding agents: markdown specs, diagrams, ADRs, and architecture rules are validated against the code — and each other — so drift fails the build. It is a **family**: a dialect-independent kernel (`@nielspeter/eess`) with sibling dialects — `eess-ts` (the flagship TypeScript dialect, evolved from ts-archunit's engine), `eess-mermaid`, `eess-md`, and `eess-crossvalidate`. The repo dogfoods itself — the validate chain enforces these specs against this code.

**Spec:** `docs/manifesto.md` is the design specification, together with the binding decisions in `/adr/`. All implementation must align with them.

## Architecture Decision Records (ADRs)

**CRITICAL:** All architectural decisions are documented in `/adr/`. These decisions are **binding** and must be followed in all plans and code. Read relevant ADRs before implementing features.

| ADR                                                                               | Title                | Key Takeaway                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| --------------------------------------------------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [001](./adr/001-toolchain-node-vitest-eslint-prettier.md)                         | Toolchain            | Node 24 + TS ~5.9 + Vitest 4 + ESLint 10 + Prettier 3.8. No Bun. (Amended by ADR-020 and ADR-025: a pinned Rust toolchain, recorded cases under `cargo test`; and by ADR-025's checker, built in [bug 0725](./work/bugs/fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md): TypeScript is no longer pinned to ts-morph)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| [002](./adr/002-ts-morph-ast-engine.md)                                           | AST Engine           | ts-morph 27 for all AST and type checking. No tree-sitter/SWC/raw TS API. (Superseded by ADR-025 at the cutover release)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| [003](./adr/003-fluent-builder-dsl.md)                                            | DSL Pattern          | Fluent builder with method chaining. `entry(p).that().<predicate>.should().<condition>.check()`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| [004](./adr/004-esm-only-package.md)                                              | Module Format        | ESM only. `"type": "module"`, Node.js >=24. No dual CJS/ESM.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| [005](./adr/005-no-any-no-type-assertions.md)                                     | Type Safety          | No `any`, no `as` casts. Use ts-morph type guards. Only `eslint-disable` at JS interop boundaries.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| [006](./adr/006-framework-rules-architecture.md)                                  | Framework Rules      | Rules are code, not config. Separate npm packages per framework. Presets are functions.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| [007](./adr/007-isolate-ast-engine-boundary.md)                                   | Engine Boundary      | Confine ts-morph behind one engine module; batch-first boundary. (Proposed; confinement superseded by ADR-025 and `deprecated`; the batch-first boundary met)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| [008](./adr/008-caller-owns-reporting.md)                                         | Reporting            | Detection is separate from emission. One `reportViolations`; presets take `{ report }` (default unchanged).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [009](./adr/009-agent-first-failure-surfaces.md)                                  | Fail-Closed          | A check that cannot fail is worth less than no check. Ported from `ts-archunit` ADR-008; six binding rules.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [010](./adr/010-a-pass-is-constructed-from-evidence.md)                           | Vacuity Proof        | A pass is constructed from evidence — `{ violations, examined }` — never a default. Prospective on the fold (plan 0088).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| [011](./adr/011-the-kernels-public-api-is-explicit.md)                            | Kernel API           | The kernel root is public API; family plumbing lives behind `@nielspeter/eess/internal`. (Accepted; 78 symbols moved)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| [012](./adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)                      | Borrowed Lexer       | The kernel owns one exclusion-comment parser and takes the lexer as an optional capability; its default is the conservative one. (Accepted)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [013](./adr/013-the-kernel-takes-the-fact-not-the-project.md)                     | Facts Not Project    | The kernel gains no project concept; it takes the emptiness fact a dialect materialises. Measured: the whole coupling was two members. (Accepted)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| [014](./adr/014-the-emitter-refuses-a-verdict-without-evidence.md)                | Evidence at Emission | ADR-010's evidence requirement extends from the terminal to the emitters and to every builder's `violations()`: the receipt is an `ArchViolation[]` carrying `examined` and its declarations, one kernel constructor and one fail-closed merge, and an evidence-free verdict is a configuration finding that throws on every door that hands nothing back. A required field, not a registry. (Accepted 2026-09-03; amended the same day, and again 2026-09-07)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| [015](./adr/015-the-kernel-extends-resolution-never-execution.md)                 | Loading a Rule File  | Module resolution may be extended; module execution may not be delegated to a second registry. The kernel may teach the host resolver TypeScript's `.js` → `.ts` substitution; the file is then imported by Node, into the CLI's own registry. (Accepted 2026-09-12)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| [016](./adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)       | Bounded Instruments  | A bounded instrument may limit knowledge and may never decide which way the build fails: running out is a finding, never a pass — unsuppressable, one per instrument-failure rather than per rule, and naming what consumed the budget so the remedy is real. Extends ADR-009/010 to instruments that can run out. (Accepted 2026-09-30)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| [017](./adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md)            | Heritage Relation    | `extend`/`implement`/`extendType` name a relation, not a clause: an ancestor at any depth, as a selector and a condition alike. Each level matches as written or resolved, so the walk only adds; one word means one thing across the family (eess-mermaid walks too; its `extend` still counts realization — C6b `pending`, bug 0377). Where the walk stops silently — unresolved bases, three resolved shapes, aliases past one level — is bugs 0373/0375/0383, undecided. (Accepted 2026-10-04; rule 3 amended the same day, bug 0376)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| [018](./adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) | Strings Name Code    | A string that names code is resolved against what the checker can see; naming nothing is a finding unless the author says nothing is meant. A name is resolved in its own list; a forbidden glob is dead where project, imports, disk and installed packages all lack it, a layer where the project reads no file of it, nothing lowers it, and `.expectMissing()` declares it (stale, expired or an unanswered near name is a finding). Rules 1 to 3 Accepted 2026-12-31; guards in a major.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| [019](./adr/019-a-code-blocks-language-tag-is-read-in-any-letter-case.md)         | Tag Letter Case      | Every part of the family that selects a code block by its language tag compares it case-insensitively (ASCII, on mdast's `lang`) and normalises nothing else; one owner in eess-md, gated by an arch rule. Selecting an untagged block is out of scope (bug 0431). (Accepted 2026-10-15; built in bug 0426)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| [020](./adr/020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md)    | Runtime Support      | A package claims a runtime other than Node per package, never for the family, declared once in its `engines` with CI jobs derived from it: every `exports` entry imported, and every `bin` run, by that runtime directly plus the suite on that runtime, each proving which runtime and version it ran on (spike 0438: a suite alone was green on a build that does not load, and vitest started through its node shebang ran on Node). A load guard may run without a claim; a claim is closed over family dependencies; excluded features refuse to run; skips only for a mechanism or an exclusion, pinned. Amends ADR-001's runtime half. (Accepted 2026-10-16, spike 0438)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| [021](./adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)               | Cannot Judge         | A predicate may declare it cannot judge a subject (`Predicate.undecided`). Membership is strong Kleene, decided once; only a definitely-selected subject is selected; each cause is one unsuppressable finding where the verdict depends on it; every door that hands no findings back refuses. Extends ADR-009 and ADR-014. (Accepted 2026-10-18, spike 0485; built by plan 0486, its seven clause rows `gated`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| [022](./adr/022-eess-mds-root-fixes-no-documents-shape.md)                        | eess-md Root         | eess-md's root offers building blocks and fixes no document's shape (no label, state, folder, section or box mark the caller did not name); a shape ships as an example under `examples/`; `honestyAtClose`/`adrEnforcement` stay under `rules/*`, built from the md and kernel roots only (arch rule `md/rules-import-only-the-root`; the three ledger edges were paid at the native cutover, and one edge to the engine's calls, `native-functions.ts`, is excluded, and the exclusion fails its rule once it is spent); no new preset; the frozen default of `corpus()` (and `corpusFromText`, plan 0455) is bug 0497's break. Extends ADR-006. (Accepted 2026-10-19)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| [023](./adr/023-a-predicate-and-a-condition-that-share-a-word.md)                 | Prefixed Twins       | A published plain name keeps the kind (predicate or condition) it was first published as; a twin of the other kind takes the prefix `predicate`/`condition` (`predicateHaveSection`, `conditionResideInFile`), never a suffix; dialects' plain names may differ in kind. Extends ADR-003. (Accepted 2026-10-19; clause 2 gated by `check:surface`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| [024](./adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)     | Registered Text      | A dialect whose files are not on disk registers a root's texts (`registerSourceText` on `/internal`); the kernel copies them and is their one reader, for waivers only. An unreadable registry makes every violating path a finding; a claimed path is read only from its texts, and two roots, a root or a reported path on disk, and a miss are each a finding, never a disk read. The disk bounds a forgery; the registry is versioned, on `globalThis`, per realm. Extends ADR-012; ADR-013's kind of fact, made ambient. (Accepted 2026-11-06, plan 0632)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| [025](./adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) | Native Engines       | eess judges natively: one Rust engine per dialect on one native kernel, called in-process through one seam of strings; the host languages write the rules as builders that emit a versioned plan, and run only the caller's own functions (called back, with a ts-morph-shaped view and TypeScript's own checker) and the kernel-compiled combinations. A rule is judged or refused by a named reason, and a refusal fails the run: no fallback engine. One cutover release after a freeze; a platform is claimed only where CI checks its library. Supersedes ADR-002 and ADR-007 rule 1; amends ADR-001 and ADR-011. Extends ADR-009, 010, 014, 020, 021. (Accepted 2026-12-09)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| [026](./adr/026-eess-py-reads-its-environment-from-the-interpreter.md)            | eess-py Environment  | eess-py's Python builder reads what only the interpreter and the runner know (`sys.path` as `python -I` gives it, the standard library's names, the source roots with their reasons) and sends it as data; the engine resolves as importlib's path finders would and reads no configuration. What the data cannot show (a meta-path finder, a codec other than UTF-8) is declined by name, never a pass. The source is judged as written: code that changes itself at run time (an import by a computed name among it) and code Python cannot import are passed over, as in eess-ts (amended 2026-12-25). Extends ADR-025. (Accepted 2026-12-12, [plan 0686](./work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md))                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| [027](./adr/027-every-host-language-writes-every-dialect.md)                      | Hosts Write Dialects | Every host language eess supports writes rules for every dialect: a project needs only its own toolchain (a Python project needs no Node). Builders are generated from one description per dialect (`native/api/*.json`, extracted from the TypeScript until eess-ts's builder bodies are empty, gated against drift), on one runtime per host; plans are replayed per host from the recorded cases, compared canonically; outside Node, eess-ts's type reads and `mermaidParser()` are refused by name. Extends ADR-025, replacing its Out of scope line on Python builders. (Accepted 2026-12-12, with plan 0686's amendment; clause 4 amended 2026-12-28: the kernel's `rule` of a correspondence may be written as steps, which the kernel reads into TypeScript's plan of facts)                                                                                                                                                                                                                                                                                                                                                                                                                         |
| [028](./adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md)             | Stale Waivers        | A waiver comment that names a rule and waives nothing is that rule's finding at the comment's line, in every file the rule's project takes in (a tsconfig's `files` and `include`, not what an import alone brought in): the rule's source of waivers names the files or a named reason it names none; the kernel scans. A rule that did not judge says nothing of its waivers. An error at every door from the release that ships it (the owner's decision, 2026-12-28; which version is the owner's to say): unsuppressable as ADR-021 clause 5 and ADR-014 §5 have it; one with no reason that waives nothing is this finding alone; a waiver that another rule of its id spent is in use where the whole run is seen, and a rule checked alone speaks only of the comments in files it examined, and is taken as the only one of its id there. An entry of `.excluding()` that matches no finding of its rule is that rule's error too (bug 1124), but one declared with `silent(pattern, reason)`; an entry that any rule of the same id used is in use where the whole run is seen, and no list is folded across ids. Extends ADR-009, 010, 021, 024; narrows ADR-018. (Proposed 2026-12-28; plan 1094) |
| [029](./adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md)                 | eess-rs Crates       | eess-rs's host runs `cargo metadata --no-deps --offline` and passes what Cargo said on unread; the engine reads the members and their declared dependencies from it (direct edges with kind, target and `optional`; never the resolved graph), and reads a manifest for a finding's position and for waivers only, with `toml_parser`. eess starts nothing but Cargo in a judging run. No Cargo, a refusal of Cargo's and an answer the engine does not read are refusals by name. Whether code is test code has three answers, the third undecided under ADR-021. Paths, sets and macros are not decided here. Extends ADR-025. (Proposed 2026-12-28, with [plan 1100](./work/plans/1100-eess-rs-crates-rules-over-a-cargo-workspace.md); not accepted)                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

### ADR authoring convention — the Enforcement table (eess enforcement-table v1)

Every ADR ends with a `## Enforcement` section: a table with **Clause | Tier |
Mechanism | Status** rows, one per enforceable clause. This is gated in CI —
`check:corpus` runs eess-md's `adrEnforcement` (section + tier validity +
cited paths exist), and `check:crossval` resolves cited `it('…')` titles against
the real test AST — the only title check since bug 0111, and it resolves only `packages/ts`'s tests (bug 0262). Rules:

- **Tier** (1–5, per the EESS manifesto): 1 static · 2 behavioral · 3 operational · 4 semantic · 5 ratification.
- **Mechanism**: name what actually checks the clause. Cite file paths in backticks (they must exist) and test citations as `` `path/to/file.test.ts` `` · `it('exact title')` on the same row (the title must exist in the project's tests and be unique across the suite — duplicate titles are ambiguous to the resolver. Cite the file that defines it: since bug 0111 nothing checks the title is in _that_ file — bug 0382).
  - **"Exact" means the raw source text of the title, character for character** — the resolver compares what the test file _says_, not what the string evaluates to. A title containing an escaped delimiter is cited with the escape: `it('it\'s fine')`, not `it('it's fine')`. A title containing a backtick is cited whole, which means the code span needs a double-backtick fence: ``` ``it('catches `HACK` in a comment')`` ```. Prefer titles that need no escaping — a raw-text key is your formatter's to change, so `prettier` restyling a quoted title can turn a correct citation red.
- **Status** (fixed vocabulary): `gated` (mechanism runs in CI, failing blocks) · `warn` (runs, reports, doesn't block) · `pending` (decided, mechanism known, not yet green/wired) · `manual` (human review; no mechanism possible) · `n/a` (context/rationale; nothing to enforce) · `deprecated` (no longer in force, kept for history).

**Relations between ADRs.** An ADR that extends another says so in its Status
block — `**Extends:** [ADR-NNN](…)` — and the extended ADR answers with an
`**Extended by:** [ADR-MMM](…)` link back. `check:corpus` enforces it
(`corpus/adr-extends-linked-back`, plan 0406): a declaration whose target does
not link back fails the build. Write the colon; `**Extends** [ADR-NNN]` without
it is not read (bug 0408).

**Authoring a row.** To make a clause enforceable, use the `eess-adr-author` skill
(translate the clause → the right mechanism + an honest row), then `eess-adr-validate`
(adversarial faithfulness check) — or run both as one enforced step via
`.claude/workflows/adr-enforce.mjs`, which keeps the author and validator as separate
agents on different models so neither blesses its own work (plan 0077).

## IMPORTANT: ADR Compliance

**Before writing ANY code or plan, check the ADRs.** Every ADR is binding. Specifically:

- **ADR-005 (Type Safety):** Never use `any`. Never use `as` type assertions. Use ts-morph `Node.isClassDeclaration()` etc. for type narrowing. Use explicit type annotations instead of `as` on literals. Only `eslint-disable` at unavoidable JS interop boundaries (with explanation).
- Reference ADRs by number when making design decisions in plans or code comments.

## Plans

Implementation plans are in `/work/plans/`. Completed plans move to `/work/plans/completed/`. The roadmap is `/work/plans/ROADMAP.md`. (ADRs stay at `/adr/`.)

Plans follow a specific format: Status/Priority/Effort header, Problem section, phased implementation with real code examples, Files Changed per phase, Test inventory, Out of Scope section. See existing plans for examples.

## Key Implementation Rules

From the ADRs:

- **TypeScript strict mode** with `noUncheckedIndexedAccess: true` (ADR-001)
- **ESM only** — `"type": "module"`, `module: "Node16"`, `moduleResolution: "Node16"` (ADR-004)
- **The native engine parses and judges** (ADR-025, which supersedes ADR-002): host code builds rules and runs only the caller's own functions; where it reads a node, it reads eess's ts-morph-shaped view, and types come from TypeScript's own checker, the project's own `typescript`, which eess-ts loads only when a rule reads a type ([bug 0725](./work/bugs/fixed/0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)); a ts-morph project the caller holds (`_project`) is read with its own ts-morph's TypeScript
- **Fluent builder pattern** — rules read like English: `.that().extend('X').should().notContain(call('Y')).check()` (ADR-003)
- **Vitest for tests** — fixture-based, no mocking of ts-morph
- **No `any`, no `as` type assertions** — use ts-morph type guards (`Node.isClassDeclaration()` etc.) for narrowing, explicit type annotations instead of `as` on literals. Only `eslint-disable` at unavoidable JS interop boundaries with explanation. (ADR-005)

## Dependencies

| Package                    | Purpose                                                                                                                                                                                                                                                                                                                                                                                                                 | Required in           |
| -------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------- |
| `@nielspeter/eess-binding` | The native engine, one prebuilt library per platform                                                                                                                                                                                                                                                                                                                                                                    | Core                  |
| `ts-morph` ^27 \|\| ^28    | A peer dependency of eess-ts: its public types are ts-morph's, shared with the adopter's code, and the view writes every enum value in its numbering; not loaded to judge or check (its TypeScript is read only to number the view's enums; ts-morph itself only for `_project` or a file the engine builds no view of); a devDependency (^27.0.2) for eess-ts's tests and its shape file, CI running them on 27 and 28 | eess-ts (peer), Dev   |
| `jiti` ^2                  | Loading a rule file or config Node's own `import()` refuses                                                                                                                                                                                                                                                                                                                                                             | eess-ts, eess-mermaid |
| `vitest` ^4                | Test runner                                                                                                                                                                                                                                                                                                                                                                                                             | Dev / peer dep        |
| `typescript` ~5.9          | TypeScript's own checker, loaded only when a rule reads a type: the project's own `typescript`, eess-ts's where the project resolves none (ADR-025 clause 6); and the toolchain's compiler                                                                                                                                                                                                                              | eess-ts, Dev          |
| `eslint` ^10               | Linting (flat config, `eslint.config.ts`)                                                                                                                                                                                                                                                                                                                                                                               | Dev                   |
| `typescript-eslint` ^8     | Type-checked ESLint rules (unified package)                                                                                                                                                                                                                                                                                                                                                                             | Dev                   |
| `prettier` ^3.8            | Formatting                                                                                                                                                                                                                                                                                                                                                                                                              | Dev                   |

No runtime dependencies beyond these (and eess-md's `@types/mdast`, the type of the tree it hands out). The tool is a dev dependency.

## Project Structure (target)

```
eess/
├── adr/                    # Architecture Decision Records (binding)
├── docs/                   # manifesto, walkthrough, VitePress guide
├── work/                   # engineering corpus (mutable work artifacts)
│   └── plans/              # implementation plans (→ completed/, wont-do/)
├── packages/
│   ├── core/               # @nielspeter/eess — the dialect-independent kernel (rule engine)
│   ├── ts/                 # @nielspeter/eess-ts — TypeScript dialect; the flagship
│   ├── mermaid/            # @nielspeter/eess-mermaid — Mermaid class diagrams
│   ├── md/                 # @nielspeter/eess-md — Markdown corpus (links, pointers, ADR tables)
│   ├── crossvalidate/      # @nielspeter/eess-crossvalidate — bind two dialects, fail on drift
│   ├── gherkin/            # @nielspeter/eess-gherkin — Gherkin features (scenarios as citable elements)
│   ├── py/                 # eess-py — Python source, rules written in Python (uv/pip, not npm; no Node)
│   └── binding/            # @nielspeter/eess-binding — the native engine's Node library (no TypeScript)
├── native/                 # the native engine: the Cargo workspace, its recorded cases (see below)
├── scripts/                # check-*.mjs dogfood gates + nonvacuity fixtures
├── skills/                 # AI integration layer: eess-adr-author + eess-adr-validate agent skills
├── .claude/workflows/      # adr-enforce.mjs — enforced author→validate→fix loop, separate agents (plan 0077)
├── kit/                    # the portable working-method kit (plan 0068): skills + templates + bootstrap
├── arch.rules.ts           # dogfood: architecture rules over this repo
├── family.rules.ts         # dogfood: sibling dialects re-export what they need (plan 0089)
├── spec.rules.ts           # dogfood: bind README/ADR-index specs to code
├── mermaid.rules.ts        # dogfood: diagram ↔ code correspondence
├── arch_rules.py           # dogfood: eess-py judges its own package, a rule file in Python (CI's py-tests)
├── docs/architecture.mmd   # the kernel diagram (cross-validated)
├── tsconfig.json
└── package.json
```

## The native engine (`native/`)

Every rule is judged by the Rust engine in `native/` ([ADR-025](./adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)),
called in-process through `@nielspeter/eess-binding` (`packages/binding`), and from Python through the
`eess-binding` wheel (`native/crates/eess-seam-python`, built by its `wheels.py`). `npm run build` builds
its library first (`build:native`, `packages/binding/scripts/build.mjs`), so Rust is part of the
toolchain ([ADR-001](./adr/001-toolchain-node-vitest-eslint-prettier.md)): 1.100.0 with rustfmt and
clippy, pinned in `native/rust-toolchain.toml` (raise it, `rust-version` in `native/Cargo.toml` and
nothing else in one deliberate edit). `native/README.md` says what lives where.

- **Commands**, from `native/`: while iterating, one crate and one test target,
  `cargo clippy -p <crate> --all-targets`, then `cargo test -p <crate> --test <target>` (use clippy,
  not `cargo check`: the two invalidate each other's cache). Before a pull request: `cargo fmt --check --all`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p <crate>` for each crate
  touched, and the quality ratchet (`code-quality/run.sh report` then `check`). Coverage is measured by CI on the pull
  request, and its ratchet is judged there: do not run `code-coverage/run.sh` on a shared machine, for it starts
  thousands of processes. The runners read stock eess 8595143 from `native/eess-stock`
  (`native/README.md`, "Running the cases").
- **Errors and panics.** No `.unwrap()` or `.expect()` outside tests: `Result` and `?`. Input a user
  can write never panics (the command lines abort on a panic): it is a finding or a refusal by a named
  reason, and a refusal never changes a verdict. A true invariant may keep an `expect` under
  `#[expect(clippy::expect_used, reason = "…")]`; never `#[allow(…)]`. No `panic!`, `todo!`,
  `unimplemented!` or `dbg!` in finished code. These are denied in `[workspace.lints]`
  (`native/Cargo.toml`); `native/clippy.toml` lets tests unwrap, expect and panic.
- **No `unsafe`** without the owner's agreement; any `unsafe` block carries a `// SAFETY:` comment.
  Both, and an `#[expect(…)]` without a `reason`, are denied in `[workspace.lints]` too.
- **Never loosen a lint or silence a warning** to get green, and never delete, `#[ignore]` or weaken a
  failing test, a recorded case or a comparison: fix the cause.
- **Vendored crates are not ours** (`native/vendor/regress`, `native/crates/eess-md-native/vendor/markdown`,
  `native/crates/eess-py-native/vendor/ruff`): no lints, no formatting, each
  patch marked (`eess-native patch N`, `eess-md-native patch N`, `eess-py-native patch N`) and
  listed where the crate is patched; their licences ship with them.
- **The oracle** (`native/conformance/SCHEMA.md`): every expected answer names its oracle. A
  recorded stock answer (eess 8595143) is never edited and never re-recorded from native. An answer
  that differs from stock on purpose is a decided answer in the `decided.json` beside the case, with
  the record that decided it, written by running native only in the pull request that changes the
  engine and names that record; regenerating the decided answers wholesale is refused. A
  `known-differences.json` holds only limits of the replay, each with its record.
- **Dependencies**: a new crate is a decision (say what it is for); `native/deny.toml`'s licence
  allow-list is checked in CI, and `packages/binding/THIRD-PARTY-NOTICES.md` is regenerated
  (`node packages/binding/scripts/notices.mjs`) with every change to `native/Cargo.lock`.
- **Releases**: a change under `native/crates`, `native/vendor` or the workspace's Cargo files is a
  change to `@nielspeter/eess-binding` for `check:release` (RELEASING.md).
- **Records**: "finding NNNN" under `native/` names a record of the eess-rust lab the engine was
  built in (`native/README.md`); new work cites this repository's records.

The mutation runs (`code-quality/run.sh mutants`, hours) are a tool run before a release, not a CI job.

## Common Commands

```bash
npm run test          # run vitest
npm run lint          # eslint
npm run format        # prettier --write
npm run typecheck     # tsc --noEmit
npm run build         # tsc (emit to dist/)
npm run validate      # full gate chain (build + all check:* + typecheck + lint + format + test)
```

## For coding agents

This repo validates its own specs against its own code — treat those gates as
compiler feedback, not optional lint. When you change code, docs, ADRs, plans,
or diagrams, run the relevant gate and fix what it reports:

- `npm run check:spec` — the README Packages table and the ADR index table
  above must stay in sync with the workspace and `adr/`. If you add/remove a
  package or an ADR, this fails until you update the matching table row.
- `npm run check:corpus` — cross-links and `path:line` code pointers in
  `work/`, `adr/`, and `docs/` must resolve. A pointer you cite must hit the
  real line. It also binds `work/proposals/` to `work/plans/`: an accepted
  proposal (`**Ruling: Ship as-is**`/`Ship with changes`) needs a plan that
  declares `**Implements:** proposal NNN` against it (a prose mention doesn't
  count), and a malformed `**Ruling:**`/`**Implements:**` line or one naming a
  proposal that doesn't exist is reported rather than silently ignored.
  A record mentioned by number (`bug 0338`, `plan 0541`, `proposal 019`,
  `ADR-010`) must be a link to it (plan 0541), and the rule holds zero: plan 0542
  linked every mention in the corpus, so any unlinked one is red. Link what you
  write; a quoted example goes in a fenced code block. A number that means
  ts-archunit's record is written right after `ts-archunit` or `ts-archunit's`
  (a straight apostrophe) and is not judged, but only inside the range
  ts-archunit's numbering reached (10 ADRs, 106 plans, 80 bugs, 28 proposals,
  69 spikes); a number past it is eess's, and red unlinked. A linked mention must
  also open the record it names. Each finding's `Fix:` line says what to write:
  the link, the ts-archunit form, or to correct a number no record holds. The
  eight files of seven fold-era records (`LEFT_OUT` in
  `scripts/lib/record-mention.mjs`) are not judged, and are pinned: editing one
  is red as `corpus/record-mention-left-out`.
- `npm run check:ledger` — honesty at close: a _done_ plan (a terminal `State:`
  token, or a plan in `work/plans/completed/`) carries no silently-open `- [ ]`.
  Close a plan by disposing every box (done-otherwise / deferred→<home> /
  dropped-on-purpose / validation-owed) and moving it to `completed/`. Dogfoods the
  `eess-md` `honestyAtClose` preset that the portable kit under `kit/` ships.
- `npm run bugs` — the bug board. It is written from the records (each one's title, and the
  `State`, `Severity` and `Origin` lines under its `## Status`) into `reports/bugs-board.md`,
  which git ignores, and CI puts it in the `test` job's summary. `work/bugs/BUGS.md` holds the
  lane's rules and template and no rows: filing or closing a bug edits the record and nothing
  else, so no two branches meet in a table. It is a view and no gate; the counts by State are
  `check:ledger`'s to print.
- `npm run check:arch` / `check:diagram` / `check:crossval` — architecture,
  the kernel diagram, and their agreement.
- `npm run check:family` — each sibling dialect (`eess-md`, `-mermaid`,
  `-gherkin`, `-crossvalidate`) re-exports every kernel symbol its own
  source imports, so installing one dialect never requires a second, direct
  `@nielspeter/eess` install (plan 0089).
- `npm run check:api` — each dialect's rule-writing API is described once, in
  `native/api/<dialect>.json` (the format: `native/api/eess-api-1.schema.json`), and every host
  language's builders are generated from it (ADR-027). The gate extracts the descriptions from the
  TypeScript builders again and writes the generated files again (eess-py's
  `packages/py/src/eess_py/_builder.py`), and fails on a difference. After changing a builder method,
  an exported function or an option in TypeScript, or `native/api/eess-py.json`, run
  `npm run generate:api` and commit what it writes; never edit a generated file. The gate reads
  `src`; the tests after it hold the descriptions to the recorded plans and to the built packages, and
  write each recorded plan of eess-md and eess-ts back as its rule, which must make the same plan
  (`node scripts/api/replay.mjs typescript '<case>'` shows one), so run `npm run build` first where a
  package's `dist` is not of your tree.
- `npm run check:release` — every package you changed declares a release. Touch
  anything under `packages/<name>/` and that package needs a changeset naming it
  (`npx changeset`), or an explicit `'@nielspeter/eess-<x>': none` if the change
  ships nothing a consumer can observe. Tests and package-local docs count as
  changes — the definition is changesets' own, and declining the bump is your
  call to declare, not the tool's to guess. It reads a **base ref**:
  `EESS_RELEASE_BASE`, else the PR's target, else `origin/main`,
  else `main`, and it hard-errors rather than pretending nothing changed, so a
  shallow clone fails loudly (CI needs `fetch-depth: 0`).
  It also reads the changeset **body**: one that marks a breaking change — a line
  starting `**Breaking …**`, a `## Breaking` heading, or `BREAKING CHANGE` — must
  bump the package that owns it to `major`, because npm refuses to re-publish a
  version and `publish.yml` ships with provenance. From 1.0 every break is a
  `major` (RELEASING.md). An UNMARKED break is not caught — the gate reads
  the marker, not your prose (bug 0184). A break in a package others depend on
  must also NAME them in the same changeset — otherwise the dependent ships the
  break to its own adopters under a changelog reading "Updated dependencies"
  (bug 0185).

Each gate prints a violation with a file, a line, a message, and (often) a fix.
The output is written to be **agent-actionable** — every violation surfaces its
rationale (`.because`), a `Fix:` line (the rule's `suggestion`), and a `Docs:`
link where present, so a failing gate reads as an instruction, not just an error.
Add `--format json` for a machine-readable stream, e.g.
`eess-ts check spec.rules.ts --format json` — each violation carries
`file`/`line`/`message`/`ruleId`/`because`/`suggestion`/`docs`. A gate
failing is not a blocker to route around; it is the repo telling you a spec and
the code have drifted. Fix the drift (either side), then re-run.

For a fast pre-commit / on-save loop, `npm run check:fast` runs the workspace,
release, spec and architecture gates (integrity + release + corpus + spec + arch

- family), skipping build, tests, lint, and the slower gates — the "shift
  feedback left" tier. Run the full `npm run validate` before proposing a commit.

`check:integrity` leads the chain deliberately. It is the gate that can
recognise a leftover non-vacuity probe — a file a killed fixture left behind,
which `.gitignore` hides from `git status` — and name it for what it is. Without
it first, `check:arch` reports that file as a defect in your own code and the
reader goes looking for a change they never made (bug 0231).

On success, **every** gate reports what it actually scanned — a denominator and
(mostly) an elapsed time — so a fast green is provably non-vacuous rather than a
silent no-op. They do it in three formats, which is worth knowing because a grep
for one of them will miss the other two:

| format                       | gates                                                                             | shape                                                                                                                                                           |
| ---------------------------- | --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| dialect CLI (`✓`, stderr)    | `check:arch` · `check:spec` · `check:family`                                      | `✓ eess-ts — N rules across M files · 0 failing (T)`                                                                                                            |
|                              | `check:diagram`                                                                   | `✓ eess-mermaid — N rules across M files · 0 failing (T)`                                                                                                       |
| script summary (`✓`, stderr) | `check:corpus`                                                                    | `✓ corpus integrity — N checks across M documents, 0 violations (T)`, with per-check counts above it                                                            |
|                              | `check:ledger`                                                                    | `✓ honesty at close — N done-items across M records (… plans + … bugs + … proposals), M with a readable State, 0 findings (T)`                                  |
|                              | `check:api`                                                                       | `✓ api — N descriptions extracted again from N source files (…) · N generated files written again · 0 differences, N steps whose kind only the engine says (T)` |
|                              | `check:mermaid-parses`                                                            | `✓ mermaid parses — N mermaid blocks parsed with mermaid X.Y.Z, across M documents git sees · K exclusions, each suppressing a failing block (T)`               |
|                              | `check:bun-load` (CI)                                                             | `✓ bun load — N entries and M bins across P packages, loaded by Bun X.Y.Z (T)` (CI only: ADR-001 keeps Bun out of `validate`)                                   |
|                              | `check:baseline`                                                                  | `✓ baseline (recommended) — 4 floor rules across N source files · 0 violations (T)`                                                                             |
|                              | `check:docs-code` · `check:vacuity` · `check:release`                             | `✓ <name> — N …`                                                                                                                                                |
| bare `OK` line (no `✓`)      | `check:integrity` · `check:numbers` · `check:review-harness` · `check:nonvacuity` | `<name>: OK — N …` (e.g. `next-number: OK — 140 numbered items`)                                                                                                |
|                              | `check:crossval`                                                                  | one `OK` line **per check**, each with its own count — no single summary                                                                                        |
|                              | `check:examples`                                                                  | vitest's own `N passed (N)`                                                                                                                                     |

**A previous version of this section claimed four gates printed "nothing — a bare
exit 0".** That was false, and the way it was measured is the lesson: the check
was `grep '^✓'`, which cannot see a `name: OK — N …` line. An instrument that
looks for one format and reports absence is the same fail-open shape these gates
exist to catch — so if you extend this table, run the gate and read its output,
don't grep for a symbol.

**The counts above are written as `N`/`M`/`T` on purpose.** An earlier version of
this table pinned live numbers (`906 checks across 118 documents`) and was wrong
within a few commits — the same drift `RELEASING.md` records for its own
`**Breaking**` table. What the table is for is _which gates print a denominator at
all_; the live number is the gate's to print on every run, and that copy cannot go
stale.

`eess-ts` prints its summary with `✗` and an `N of M rules failing` breakdown when
it reds. The symbol is derived from the same error-severity count as the exit code,
so a warn-only run reads `✓ … · N warnings` beside `exit 0` rather than
contradicting itself.

**Read how much each rule looked at, not only the summary.** The counts in the `✓` line are _declared_ rules, which do not drop when a
selector goes dead. `eess-ts check` and `eess-mermaid check` say under it how much their rules looked at (`examined`, ADR-010; plan 1285), the smallest part
first and at most eight names:

```
  the rules that looked at least, of N:
    2 of M modules: `eess/md-one-link-resolver`
```

A rule about one file looks at 1, and that is right: compare the number with what the rule should match, after you moved a folder,
changed a glob or touched a `tsconfig.json`. `every rule looked at everything: all 3 modules` over a project of hundreds is a
`tsconfig.json` that no longer loads them. `(N other rules do not say)` are rules that
eess has no count of: of a builder class written here, or a receipt made by hand. A rule that compares two lists says both, `ADR index row (28) and ADR file
(28)`: a side that fell is seen there and nowhere else. With many rules
compare the JSON of two runs (`docs/cli.md`, "How much each rule looked at"). That a rule can go red is another question, and
`check:nonvacuity` and `check:vacuity` answer it.

These summaries print to **stderr in terminal format only**, so `--format json` /
`github` output on stdout stays machine-clean.

## Commit Messages

- Use conventional commits (feat:, fix:, refactor:, test:, docs:, chore:)
- First line under 72 characters
- No AI attribution in commits or PRs
