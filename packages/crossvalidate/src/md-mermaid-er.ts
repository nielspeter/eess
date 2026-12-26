import { nativeReceipt, nativeCounts } from './native/glue.js' // one line: eess's line numbers stay
import type { CollectResult } from '@nielspeter/eess'
import { finishPreset, type PresetReportOptions } from '@nielspeter/eess'
import type { Corpus, MdDocument } from '@nielspeter/eess-md'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export { finishPreset, collectResult } from '@nielspeter/eess'
// The receipt type is this module's public return type, so a standalone
// consumer must be able to name it without a second kernel install (plan 0089).
export type { CollectResult } from '@nielspeter/eess'
export type { ArchViolation, PresetReportOptions } from '@nielspeter/eess'

export interface TableErAgreeOptions extends PresetReportOptions {
  /** Glob selecting the documents to check. Default `**`. */
  readonly docs?: string
  /**
   * The consumer's table shape (never baked in): which section holds the
   * property table, and which headers carry the property name and —
   * optionally — its type.
   */
  readonly table: {
    readonly section: RegExp
    readonly name: RegExp
    readonly type?: RegExp
  }
  /**
   * Which diagram entity a document describes — e.g. `JobSchedule` from an
   * `# Entity: Job Schedule` heading. Return `undefined` (or `null`, in JavaScript)
   * to skip the document; any other answer that is no text refuses the call (bug 1040).
   */
  readonly entity: (doc: MdDocument) => string | undefined
}

/**
 * Cross-validate that a document's property table and its own `erDiagram`
 * describe the same entity (plan 0069 Phase 3): the entity the document is
 * about must appear in the diagram, and every diagram attribute of that
 * entity must be a row of the table (attributes ⊆ properties). Where the
 * consumer maps a type column, attribute types must match it too
 * (case-insensitive).
 *
 * Documents with no erDiagram block, or for which `entity()` returns
 * `undefined`, are skipped — gate diagram *presence* separately with
 * `docs()` conformance if the corpus requires one.
 */
export function tableErAgree(corpus: Corpus, options: TableErAgreeOptions): CollectResult {
  return finishPreset(nativeReceipt('tableErAgree', [corpus, options]), options)
}

/** Count compared docs/entities/attributes for a caller's non-vacuity summary. */
export function tableErStats(
  corpus: Corpus,
  options: TableErAgreeOptions,
): { docs: number; entities: number; attributes: number } {
  const n = nativeCounts('tableErStats', [corpus, options], [], ['docs', 'entities', 'attributes'])
  return { docs: n('docs'), entities: n('entities'), attributes: n('attributes') }
}
