import { nativeReceipt, nativeCitations, nativeCounts } from './native/glue.js' // one line: eess's line numbers stay
import type { CollectResult } from '@nielspeter/eess'
import { finishPreset, type PresetReportOptions } from '@nielspeter/eess'
import type { Corpus } from '@nielspeter/eess-md'
import type { FeatureSet } from '@nielspeter/eess-gherkin'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export { finishPreset, collectResult } from '@nielspeter/eess'
// The receipt type is this module's public return type, so a standalone
// consumer must be able to name it without a second kernel install (plan 0089).
export type { CollectResult } from '@nielspeter/eess'
export type { ArchViolation, PresetReportOptions } from '@nielspeter/eess'

export interface ScenarioCitationsResolveOptions extends PresetReportOptions {
  /** Glob selecting the markdown documents to scan. Default `**` (whole corpus). */
  readonly dir?: string
  /**
   * Custom citation extractor for transition periods — receives one
   * fence-stripped line and returns the citations on it, `[]` for none (any
   * other answer refuses the call, bug 1040). Default: a backticked feature
   * path plus an optional quoted title — `` `path/to/x.feature` `` · `'Title'`.
   */
  readonly extract?: (line: string) => readonly ExtractedCitation[]
}

export interface ExtractedCitation {
  /** The cited feature path, as written (may be a unique suffix). */
  readonly path: string
  /** The cited scenario title; absent for a file-level citation. */
  readonly title?: string
}

// The eess scenario-citation convention (plan 0069, frozen at plan-ready):
// a backticked feature path, then — optionally, same line — a quoted title.

function defaultExtract(line: string): ExtractedCitation[] {
  return nativeCitations(line)
}

/**
 * Cross-validate that every scenario citation in the markdown corpus resolves
 * against the loaded feature set — the md↔gherkin pairing (plan 0069 Phase 2),
 * the exact analogue of `adrCitationsResolve`'s `it('…')` title resolution.
 *
 * A citation is a backticked feature path with an optional quoted scenario
 * title on the same line. Three failure modes are gated: the cited feature
 * file doesn't exist in the set, the path is ambiguous (matches several
 * files), or the cited scenario title doesn't exist in that file. A citation
 * inside a fenced code block that closes never counts; one after a fence that
 * never closes is still read, since this preset does not report the fence.
 */
export function scenarioCitationsResolve(
  corpus: Corpus,
  set: FeatureSet,
  options: ScenarioCitationsResolveOptions = {},
): CollectResult {
  return finishPreset(
    nativeReceipt('scenarioCitationsResolve', [corpus, set, options], [defaultExtract]),
    options,
  )
}

/** Count citations/scenarios for a caller's non-vacuity summary line. */
export function scenarioCitationStats(
  corpus: Corpus,
  set: FeatureSet,
  options: ScenarioCitationsResolveOptions = {},
): { citations: number; features: number; scenarios: number } {
  const n = nativeCounts(
    'scenarioCitationStats',
    [corpus, set, options],
    [defaultExtract],
    ['citations', 'features', 'scenarios'],
  )
  return { citations: n('citations'), features: n('features'), scenarios: n('scenarios') }
}

// Referenced by tests to keep the default convention itself under test.
export { defaultExtract }
