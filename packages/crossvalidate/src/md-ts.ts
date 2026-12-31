import { nativeReceipt, nativeCounts } from './native/glue.js' // one line: eess's line numbers stay
import { finishPreset, type CollectResult, type PresetReportOptions } from '@nielspeter/eess'
import type { Corpus } from '@nielspeter/eess-md'
import { type ArchProject } from '@nielspeter/eess-ts'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export { ArchConfigError, correspondence, finishPreset, silent } from '@nielspeter/eess'
export type { SilentExclusion } from '@nielspeter/eess'
export type { ArchViolation, CollectResult, PresetReportOptions, Selection } from '@nielspeter/eess'

// The rule's reason, also the thrown error's, as `.check()` gave it (bug 0097).
const BECAUSE = 'an ADR that cites a test must cite one that exists'

export interface AdrCitationsResolveOptions extends PresetReportOptions {
  /** Glob selecting ADR files. Default `docs/adr/**`. */
  readonly dir?: string
  /** Enforcement section heading. Default `/^enforcement$/i`. */
  readonly section?: string | RegExp
  /** Header pattern locating the mechanism column. Default `/mechanism/i` — non-English corpora pass their own (e.g. `/umsetzung/i`). */
  readonly mechanismColumn?: RegExp
  /**
   * Declare that the ADRs cite at least one test (ADR-010 §3): zero citations is then a finding,
   * not a pass. Without it, zero citations passes, since nothing cited is missing (bug 0400).
   */
  readonly expectNonEmpty?: boolean
}

/**
 * Count what this preset would actually scan — the caller's non-vacuity guard.
 * `adrCitationsResolve` reports OK when it resolves zero citations, so a drifted
 * `dir` or `roots` reads exactly like a clean pass; a gate that prints this
 * number can tell the two apart. Mirrors `scenarioTestStats` in gherkin↔ts.
 */
export function adrCitationStats(
  corpus: Corpus,
  options: AdrCitationsResolveOptions = {},
): { citations: number; adrs: number } {
  const n = nativeCounts('adrCitationStats', [corpus, options], [], ['citations', 'adrs'])
  return { citations: n('citations'), adrs: n('adrs') }
}

/**
 * Cross-validate that every `it('…')` cited in an ADR's enforcement table
 * actually exists as a test in the project. It resolves titles against real test
 * call expressions (via eess-ts's public API; no ts-morph here, per ADR-007). Since
 * bug 0111 it is the only title check in the family: `eess-md`'s `adrEnforcement`
 * checks cited paths and leaves titles here, because its text-level reading matched
 * a title as a prefix and could not tell a commented-out test from a live one.
 *
 * It finishes as every preset does, through `finishPreset` (ADR-008, bug 0097): by default it
 * prints the findings and throws `ArchRuleError`; `{ report: 'return' }` hands them back instead.
 */
export function adrCitationsResolve(
  corpus: Corpus,
  project: ArchProject,
  options: AdrCitationsResolveOptions = {},
): CollectResult {
  return finishPreset(nativeReceipt('adrCitationsResolve', [corpus, project, options]), {
    ...options,
    reason: options.reason ?? BECAUSE,
  })
}
