import { type CollectResult, collectResult } from './collect-result.js'
import {
  called as nativeCalled,
  passed as nativePassed,
  kernelCall,
  kernelKept,
  kernelWarned,
  member,
} from './native-seam.js'
import type { RuleMetadata } from './rule-metadata.js'
import { type PresetReportOptions } from './report.js'
import { isRecord } from './type-guards.js'

/** Per-rule severity within a preset. */
export type RuleSeverity = 'error' | 'warn' | 'off'

/**
 * Base options every preset accepts: per-rule severity overrides, plus the
 * reporting controls (`report` / `format`) from ADR-008 — so every preset that
 * extends this can `{ report: 'return' }` without its own plumbing.
 */
export interface PresetBaseOptions extends PresetReportOptions {
  overrides?: Record<string, RuleSeverity>
}

/**
 * Anything with `.rule()` and `.violations()` — works with both
 * `RuleBuilder<T, P>` and `TerminalBuilder` hierarchies, across all dialects.
 */
export interface Dispatchable {
  rule(m: RuleMetadata): { violations(): CollectResult }
  violations(): CollectResult
}

/**
 * Dispatch a single rule within a preset.
 *
 * - `'off'`: skip entirely
 * - `'warn'`: log violations to stderr, do not collect for aggregated throw
 * - `'error'`: collect violations for aggregated throw
 */
export function dispatchRule(
  builder: Dispatchable,
  rule: string | (RuleMetadata & { id: string }),
  defaultSeverity: RuleSeverity,
  overrides: Record<string, RuleSeverity> | undefined,
): CollectResult {
  return nativeCalled(
    'dispatchRule',
    '@nielspeter/eess',
    nativePassed([builder, rule, defaultSeverity, overrides]),
    () => {
      // Accept either a bare id (existing layered/data-layer/boundaries callers) or
      // full metadata — the latter lets a preset attach because/suggestion/imperative
      // so the rule's guidance reaches `check --format json` and `explain --format
      // agent`, not just the id.
      const meta = typeof rule === 'string' ? { id: rule } : rule
      // The caller's override for the rule, read as `overrides?.[id]` reads it; what the rule's
      // severity does is the kernel's (finding 5956). `'off'`: a real, measured zero, deliberately NOT
      // `declaredEmpty` (ADR-014 §3, amended 2026-09-05: a declaration is one a caller MADE over a live
      // instrument, never one eess infers from a configuration; a preset with every rule off sums to
      // zero examined with no declaration, and the emitter reports it, bug 0261). `'warn'`: the
      // findings written on stderr, and only those that are errors anyway kept (`bypassFilters`
      // outranks a per-rule `'warn'`: a configuration finding is `UNSUPPRESSABLE` by its own text).
      const given: unknown = overrides?.[meta.id]
      const severity = kernelCall('dispatchRule', [
        given === undefined || given === null
          ? null
          : typeof given === 'string'
            ? given
            : { other: true },
        defaultSeverity,
      ])
      const off = member(severity, 'off')
      if (isRecord(off))
        return collectResult([], {
          examined: Number(off['examined']),
          notRun: off['notRun'] === true,
        })

      const violations = builder.rule(meta).violations()
      if (member(severity, 'warn') !== true) return violations
      return collectResult(kernelKept(violations, kernelWarned(violations)), {
        examined: violations.examined,
        declaredMissing: violations.declaredMissing,
        looked: violations.looked,
      })
    },
  )
}

/**
 * Validate override keys against known rule IDs. Warns for unrecognized keys
 * (likely typos).
 */
export function validateOverrides(
  // `Partial<Record<...>>` and `readonly`, widened from the narrower shapes this
  // signature had, so `eess-ts`'s byte-identical copy could be deleted rather
  // than kept for its types. Both are strictly more permissive: `Partial` admits
  // an explicit `undefined` value, `readonly` admits a frozen list. No caller
  // loses anything.
  overrides: Partial<Record<string, RuleSeverity>> | undefined,
  knownIds: readonly string[],
): void {
  return nativeCalled(
    'validateOverrides',
    '@nielspeter/eess',
    nativePassed([overrides, knownIds]),
    () => {
      // Which keys name no rule, and the line each is said in, are the kernel's (finding 5956).
      kernelCall('validateOverrides', [overrides ? Object.keys(overrides) : null, knownIds])
    },
  )
}
