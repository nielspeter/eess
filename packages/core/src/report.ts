import { type CollectResult, mergeCollectResults } from './collect-result.js'
import { called as nativeCalled, passed as nativePassed, kernelOneOf } from './native-seam.js'

import type { OutputFormat } from './check-options.js'
import { ArchRuleError } from './errors.js'
import { nativeReported, nativeFinished, nativeRunState } from './native-seam.js' // prettier-ignore: one line (finding 4285)

/**
 * How a preset delivers its violations (plan 0070, ADR-008):
 * - `throw` (default) — emit, then throw `ArchRuleError` (today's behavior)
 * - `return` — return the violations, emit nothing (the caller owns reporting)
 * - `warn` — emit as a report, but do not throw
 */
export type ReportMode = 'throw' | 'return' | 'warn'

/** Emission options shared by the reporter and the preset finisher. */
export interface ReportOptions {
  /** Output format. Default `terminal` (rich text to stderr). */
  readonly format?: OutputFormat
  /** Rationale threaded into the emitted output. */
  readonly reason?: string
}

/** Reporting controls a preset accepts, on top of its own options. */
export interface PresetReportOptions extends ReportOptions {
  /** Delivery mode. Default `throw`. */
  readonly report?: ReportMode

  /**
   * Declare that this preset's subject legitimately does not exist here —
   * [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md) §3.
   *
   * **On the shared options type, not on six preset interfaces**, because
   * ADR-010 §3's second clause is about presets as a class: "A preset user does
   * not hold the builder; if a preset option cannot carry the user's
   * empty-declaration to the mint, their only reachable remedy is disabling the
   * option — deleting coverage permanently (ADR-009 rule 1's trained-suppression
   * dynamic, reproduced by this ADR's own gate if unaddressed)." A preset that
   * examines nothing and cannot be told so leaves its user exactly one exit, and
   * it is the wrong one.
   *
   * **It expires**, which is the only reason it is admissible at all: declare
   * this and then examine something, and the emitter reports
   * `emitter/expired-declaration`. A claim nothing can contradict is not an
   * assertion — the property ADR-014 §3's 2026-09-05 amendment turns on when it
   * refuses to infer a declaration from `overrides: 'off'`.
   *
   * Use it for a corpus with no ER diagrams, a suite with no exemptions, a
   * project that genuinely has none of this preset's subject. Do not use it to
   * quiet a preset whose glob is wrong: the day the glob is fixed, this reddens.
   */
  readonly expectEmpty?: boolean
}

/**
 * How many violations this module has actually WRITTEN, ever.
 *
 * Read as a delta by a caller that aggregates reporting, to answer one question it
 * cannot otherwise answer: *did something emit while I was loading that module?*
 *
 * The alternative a caller might reach for — counting the writes it SUPPRESSED and
 * inferring "then nothing was written" — is a double negative and is unsound: a
 * module that suppresses one terminal and leaks through another satisfies it while
 * leaking. Measured on `eess-ts`, which shipped that inference and fell into
 * exactly that case. Count emissions, not silences.
 */
export function violationsEmittedCount(): number {
  return nativeRunState({ read: true }).written // the native kernel's reports (finding 4285)
}

/**
 * The single place that *emits* violations — text (stderr), JSON, or GitHub
 * annotations (stdout), written by the native kernel, which gates them first. `executeCheck` (the `.check()` path) and `finishPreset` (the preset
 * path) both delegate here, so the two reporting paths can no longer diverge
 * (plan 0070). Emits nothing for an empty set.
 */
export function reportViolations(
  violations: CollectResult,
  options?: ReportOptions,
): CollectResult {
  const given = nativePassed([violations, options])
  if (options === undefined) options = {}
  return nativeCalled('reportViolations', '@nielspeter/eess', given, () => {
    // ADR-025 clause 1 (finding 4285): the native kernel gates, writes and decides; this throws.
    const native = nativeReported(violations, options)
    const gated = native.gated
    if (gated.length === 0) return gated
    if (native.threw) {
      throw new ArchRuleError(gated, options.reason)
    }
    return gated
  })
}

/**
 * Read a caller's delivery mode, refusing one outside `ReportMode` and the
 * dialect's own `extraModes` — bug 0508.
 *
 * `undefined` and `null` are the default, as `??` reads them. Anything else
 * that is not a mode used to fall through every comparison in `finishPreset`:
 * the violations were printed and nothing threw, so a caller without
 * TypeScript's check (a JavaScript rule file, a mode read from config) that
 * misspelt `'throw'` exited 0 over real violations (ADR-009). Read once, before
 * any comparison, or `'retrun'` slips past the `'return'` one.
 *
 * The one reader of a mode in the family: a dialect whose presets take more
 * modes (eess-ts's `'builders'`) passes them as `extraModes`, so the refusal
 * lists every mode that door accepts and no second list is kept by hand. The
 * reading and its refusal are the kernel's (finding 5956); the caller's value is
 * handed over as it is, a number as `String` writes it and any other value by its type.
 */
export function readReportMode<E extends string = never>(
  value: unknown,
  extraModes: readonly E[] = [],
): ReportMode | E {
  const given =
    value === undefined || value === null
      ? null
      : typeof value === 'string' || typeof value === 'boolean'
        ? value
        : typeof value === 'number'
          ? { number: String(value) }
          : { typeof: typeof value }
  return kernelOneOf('readReportMode', [given, extraModes], [...REPORT_MODES, ...extraModes])
}

/** `ReportMode`'s values. */
const REPORT_MODES: readonly ReportMode[] = ['throw', 'return', 'warn']

/**
 * Finish a preset: deliver its aggregated violations per the requested mode
 * (plan 0070). `throw` (default) emits then throws; `return` hands the
 * violations back untouched (the caller owns emission and control flow);
 * `warn` emits, and throws only the configuration findings (`bypassFilters`),
 * as a builder's `.warn()` does. Always returns the violations, so a caller can
 * inspect them regardless of mode.
 */
export function finishPreset(
  violations: CollectResult,
  options?: PresetReportOptions,
): CollectResult {
  const given = nativePassed([violations, options])
  if (options === undefined) options = {}
  return nativeCalled('finishPreset', '@nielspeter/eess', given, () => {
    // ADR-025 clause 1 (finding 4285): the native kernel gates, writes and decides; this throws.
    const mode = readReportMode(options.report)
    const native = nativeFinished(violations, { ...options, report: mode })
    const gated = native.gated
    if (mode === 'return') return gated
    if (mode === 'throw' && gated.length > 0) throw new ArchRuleError(gated, options.reason)
    if (native.escalated.length > 0) throw new ArchRuleError(native.escalated, options.reason)
    return gated
  })
}

/**
 * A preset a dialect's engine judges whole (finding 5209): its rules, their merged receipt and what
 * they write (an unknown override key's line, a `warn` rule's findings: finding 4993) are the
 * engine's, handed back as this merge's receipt (`registerNativePreset`), for the call `name` of
 * `from` recorded where the preset is defined (`given`, what it was called with; finding 5495). eess-md's
 * `adrEnforcement` and `honestyAtClose`, one body.
 */
export function enginePreset(
  name: string,
  from: string,
  given: ArrayLike<unknown>,
  options: PresetReportOptions,
): CollectResult {
  return nativeCalled(name, from, given, () => finishPreset(mergeCollectResults([]), options))
}
