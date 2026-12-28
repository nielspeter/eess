# Plan 1101: TypeScript's builders, generated from a description

## Status

- **State:** Draft — written 2026-12-28 on the ruling of
  [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), short on purpose: it is here so that the two
  combinations of a host and a dialect that are not built have one home, and it is sized and split before it is Ready.
- **Implements:** [proposal 036](../proposals/036-rs-eess-rs-a-dialect-that-judges-rust.md), its ask "Step 4, TypeScript
  builders from a description", reshaped: it is the family's, not eess-rs's.
- **Priority:** Medium — [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 1 asks for every
  dialect in every host; a TypeScript project cannot write an eess-py rule today, nor an eess-rs rule when
  [plan 1100](./1100-eess-rs-crates-rules-over-a-cargo-workspace.md) ships.
- **Effort:** Medium — about 14 to 16 tasks as sized below, from what Python's generator took. Not final.
- **Created:** 2026-12-28
- **Ruled:** 2026-12-28 by the coordinator under the owner's delegation ("you decide"); the owner may overrule.

## Problem

A dialect whose source is its description
([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3: "A dialect with no TypeScript builders
(eess-py, and each dialect after it) has its description as its source from its first day") has builders in Python,
written by the emitter under `scripts/api/`, and none in TypeScript. `scripts/check-api.mjs` names `TypeScript eess-py`
in `NOT_YET`, with its home in [plan 1062](./1062-eess-py-after-its-first-release.md)'s "Out of scope", which says of
them "packaging them for npm is a plan of its own after this one". eess-rs will be the second such dialect. This is
that plan, for both.

What exists: the description format and its schema; the extractor; `check:api`; the replay, which already writes a
recorded plan back as a TypeScript rule (`scripts/api/replay-typescript.mjs`) for the dialects that have TypeScript
builders; TypeScript's runtime, which the kernel's own builders run on. What does not: an emitter that writes a
TypeScript builder package from a description, and a hook in TypeScript for a dialect that has none.

## Its size, from what Python's took

Python's side of the generator is 2,463 lines in five files (the emitter, its layout, its words, its elements), a
runtime of 2,475 lines written by hand, and a hook for each dialect
([spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md), "What of the Python host is the
generator's"). TypeScript's is smaller in two ways: the description's names are TypeScript's already, so there is no
respelling and no keyword to step around; and the runtime exists. It is not smaller in the hooks.

| part                                                                                                                                                          | tasks  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------ |
| The emitter: the step classes and the chain; options and values; exported functions, selectors and the docs; the element types                                | 4      |
| `check:api`: the generated TypeScript held against the description; the two `NOT_YET` rows taken out as each package is built                                 | 1      |
| The replay for a dialect with no TypeScript source, and its type tests                                                                                        | 2      |
| What TypeScript's runtime lacks for a builder it did not write by hand                                                                                        | 2      |
| eess-rs: its hook (it starts Cargo and passes the answer on, [ADR-029](../../adr/029-eess-rs-reads-its-crates-from-cargos-own-data.md) clause 1), its package | 2      |
| eess-py: its hook, its package                                                                                                                                | 2 to 4 |
| The documents and the releases                                                                                                                                | 1      |

## What it needs first

1. **A decision on who reads the interpreter when the host is not Python.**
   [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 1 has eess-py's Python builder
   read the interpreter that runs the rules. A TypeScript host has none: it starts one, or refuses by name. No record
   decides it ([spike 1067](../spikes/1067-what-eess-rs-is-to-be-and-what-building-it-costs.md), "Not decided, for the
   host"). eess-rs's hook has no such question, so its package can come first.
2. **The home of `TypeScript eess-py` moved here**, in `scripts/check-api.mjs`, in this plan's first pull request, and
   [plan 1062](./1062-eess-py-after-its-first-release.md)'s line pointing here (done with this plan's filing).
3. **[Plan 1100](./1100-eess-rs-crates-rules-over-a-cargo-workspace.md)'s description**, for eess-rs's half.

## Out of scope

- Python's builders of eess-ts, which wait for eess-ts's syntax-only views and its argument checks in the engine
  ([plan 1062](./1062-eess-py-after-its-first-release.md), "Out of scope").
- Rust as a host.
- Generating the TypeScript builders of the dialects that have them written by hand
  ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 3, phase 2).

## Progress

- [ ] The decision on the interpreter, as a record.
- [ ] The emitter and `check:api`.
- [ ] eess-rs's package, then eess-py's.
