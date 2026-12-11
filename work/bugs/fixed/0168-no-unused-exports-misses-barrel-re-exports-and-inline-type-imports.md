# Bug 0168: `no-unused-exports` misses barrel re-exports and inline `type` specifiers

## Status

- **State:** Fixed — 2026-12-09. Already fixed before 8595143: repro/0168 shows symbols used only
  through a barrel `export type {} from` or an inline `type` specifier are not flagged while a
  control unused export is; stock and native answer the same. eess's waivers citing 0168 are now
  stale.
- **Found:** 2026-08-19, auditing the `eess-exclude` directives added on
  `adopt-ts-archunit-tests`.

## Symptom

`eess/no-unused-exports` reports three symbols as unused that are demonstrably
used, two of them from the package's own public barrel:

| Symbol                      | Actually used by                                                                                                                                                                            |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `FunctionCollectionOptions` | `packages/ts/src/index.ts:155` **and** `src/builders/function-rule-builder.ts` line 13 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/fn_eval.rs`) |
| `ObjectLiteralFunction`     | `packages/ts/src/index.ts:156`                                                                                                                                                              |
| `resetStderrGuardForTests`  | gone from the barrel since filing — see the note below                                                                                                                                      |

**Two corrections, 2026-09-04, both surfaced by [bug 0254](./0254-an-ambiguous-pointer-passes-and-is-counted-as-grounded.md).**
The three citations above were written as a bare `src/index.ts`, which
suffix-matches five barrels in this workspace. Because an ambiguous pointer was
skipped rather than reported, nothing checked them, and both line numbers had
drifted (147 → 155, 150 → 156) without the gate noticing. They now carry the
package.

The third row is the substantive one: **`resetStderrGuardForTests` no longer
exists anywhere under `packages/ts/src`.** The symbol this record cites as an
example of a barrel-only export has been removed since filing, so that row is
evidence about code that is gone. The remaining two still demonstrate the defect;
whoever fixes this record should re-derive the example set rather than trust the
list above.

Measured: deleting `export` from any of them makes `npm run typecheck` fail with
`TS2459` naming those exact call sites. The export is load-bearing; the rule says
nothing uses it.

## Root cause

Two distinct blind spots in the usage scan, both about **type-position imports**:

1. **Barrel re-exports.** `src/index.ts` uses `export type { X } from './m.js'`.
   That form is a re-export, not an import binding, and the scan does not count
   it as usage. `index.ts` is in `ENTRY_POINTS` so it is excluded as a _subject_ —
   correctly — but excluding it as a subject must not also mean ignoring what it
   consumes.
2. **Inline `type` specifiers.** `function-rule-builder.ts` line 13 at 8595143 writes
   `import { collectFunctions, type FunctionCollectionOptions } from '…'` — a
   value import with an inline `type` specifier. The scan sees the value
   specifier and misses the type one beside it.

## Why it matters beyond the noise

This is the failure class [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) is about, pointed the wrong way. A false
positive on a correct export teaches the reader that the honest response to this
rule is a waiver comment — and once waiving is the habit, the _true_ positives
get waived the same way. That is exactly what happened on this branch: 51
directives were added at once, and 35 of them were suppressing a finding whose
fix was to delete one word.

## Fix

Count both forms as usage:

- `export … from` re-exports, including `export type { … } from`.
- Inline `type` specifiers inside a value import clause.

## Verification

- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ A red test first: a fixture with a symbol used **only** via
      `export type { X } from` in an entry point, and one used only via an inline `type` specifier —
      both must be reported today and silent after the fix.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ The three waivers in `packages/ts/src` carrying the
      `see work/bugs/0168` reason are removed, and `check:arch` stays green.
- [x] dropped-on-purpose — already fixed before 8595143 (see State): nothing is left to fix or to
      test here. _Criterion as written:_ `scripts/check-nonvacuity.mjs` still reds when the rule is
      emptied.

Deferred: none

## Out of scope

The **test-only** exports (13 of the 16 surviving waivers). Those are a true
positive: the gate reads `tsconfig.build.json`, which excludes tests, so an
export used only by tests genuinely has no `src` consumer. Widening the scan to
count test usage would disarm the rule against test-only surface that ships in
the package — the wrong fix. Whether such seams should live behind a separate
entry point is a design question, not this bug.
