/**
 * How much evidence an allowlist condition actually had — bug 0015.
 *
 * The `only*` family constrains **edges**, not subjects. Each iterates a
 * subject's imports (or importers) and reports one violation per edge outside
 * the allowlist, so a subject with **zero edges has nothing to violate and
 * passes**, however broken the allowlist. Measured: one file with no imports,
 * `onlyImportFrom('**\/nowhere/**')` → 1 subject selected, 0 violations.
 *
 * The shape it fails on is the target case, not an edge case: in a layered
 * architecture the innermost layer is the one an allowlist protects and is
 * characteristically the layer with the fewest outbound imports.
 *
 * ## Why this reports rather than fails
 *
 * [ts-archunit Bug 0015](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0015-allowlist-conditions-pass-vacuously-on-edgeless-subjects.md)
 * refuted failing, per-subject and per-rule, on measurement:
 *
 * - **Per-subject has no statable remedy.** 14 of this repo's `src/` files have
 *   zero static imports and 10 are pure leaf modules. `tarjan.ts` is a
 *   dependency-free algorithm — the ideal innermost-layer citizen — and would
 *   fail at error severity. The remedies available are: add an import (harmful),
 *   exclude a working rule, narrow the selector, or delete the rule. None
 *   improves anything, because **for the `only*` family zero edges is maximal
 *   compliance**, not absent evidence. That fails ADR-009 rule 2.
 * - **Per-rule multiplies.** Six boundaries and one dependency-free shared file
 *   make `strictBoundaries` emit 13 rules, **12** with subjects and zero edges.
 * - **`ignoreTypeImports` inverts it.** Counting edges after the filter means a
 *   layer whose only dependency is `import type` counts zero and fires on the
 *   best possible outcome — under the option the docs recommend for layers.
 *
 * So the remedy is genuinely optional and the reader must judge it, which under
 * ADR-009 rule 1 is a disclosure, not a failure. This module is the disclosure.
 *
 * ## Why module state rather than a field on `ConditionContext`
 *
 * `ConditionContext` is a **public exported type** backing the documented
 * `defineCondition()`, and bug 0015 records that extending `Condition<T>` for
 * this was one reason the failing design could not ship. `diff-disclosure.ts`
 * established the pattern for a run-scoped notice that conditions produce and
 * the CLI consumes; this follows it, including the test reset.
 */
import { nativeRunState } from './native-seam.js'

/**
 * Why a rule tested no edges. The three are not interchangeable, and saying the
 * wrong one is an ADR-009 rule 2 defect — a stated cause that is wrong for the
 * input.
 *
 * The first version of this module printed "correct for a genuinely
 * dependency-free module" for all three. Measured, that is false for two of
 * them: a subject whose imports were filtered by `ignoreTypeImports` **has**
 * dependencies, and a reader who opens the folder finds them and concludes the
 * tool is broken; and a rule whose allowlist matched no import is pointing at
 * the interesting case — the glob may be a typo — which that sentence hides.
 */
export type UntestedReason =
  /** The subjects have no edges of any kind. Usually correct, and the layered case. */
  | 'no-edges'
  /** Edges existed, and every one was filtered out before the check saw it. */
  | 'all-filtered'
  /** Edges existed, and none of them matched the allowlist glob. */
  | 'none-matched'

/** One rule's evidence: how many subjects it saw and how many edges it tested. */
export interface EdgeCoverage {
  readonly rule: string
  readonly subjects: number
  readonly edges: number
  readonly reason: UntestedReason
}

// The run's edge coverage is the native kernel's (ADR-025 clause 1, finding 4285).

/**
 * Rules that had subjects and tested no edges — the vacuous passes.
 *
 * A rule with **no subjects** is deliberately excluded: that is an empty
 * selector, which is `.expectNonEmpty()`'s business and plan 0067's, and
 * reporting it here would give one fault two owners.
 */
export function untestedRules(): readonly EdgeCoverage[] {
  return nativeRunState({ read: true }).untested
}

/**
 * The disclosure, or `undefined` when every allowlist was exercised.
 *
 * Names the rules rather than counting them (ADR-009 rule 4): "3 rules tested
 * nothing" sends the reader to grep, and the whole point is that they must
 * judge whether an edge-free population is correct here.
 */
export function edgeCoverageNotice(): string | undefined {
  return nativeRunState({ read: true }).coverageNotice ?? undefined
}

/** Drop the tally. The CLI resets per run; tests reset per case. */
export function resetEdgeCoverage(): void {
  nativeRunState({ reset: 'edge-coverage' })
}
