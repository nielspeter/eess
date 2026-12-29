import {
  finishPreset,
  type Direction,
  type PresetReportOptions,
  type CollectResult,
} from '@nielspeter/eess'
import { nativeReceipt, nativeCounts } from './native/glue.js' // one line: eess's line numbers stay
import type { Corpus } from '@nielspeter/eess-md'
import { type ArchProject } from '@nielspeter/eess-ts'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export { finishPreset, collectResult } from '@nielspeter/eess'
// The receipt type is this module's public return type, so a standalone
// consumer must be able to name it without a second kernel install (plan 0089).
export type { CollectResult } from '@nielspeter/eess'
export { correspondence, silent } from '@nielspeter/eess'
export type { SilentExclusion } from '@nielspeter/eess'
export type { ArchViolation, Direction, PresetReportOptions } from '@nielspeter/eess'

// A fence's language tag says it is Mermaid; it does not say which DIAGRAM it
// is, and `diagram()` only ever parses a class diagram. Selecting on the tag
// alone fed sequence/flow/state/gantt fences to the class-diagram parser, which
// threw out of the preset and abandoned every diagram in the corpus (bug 0209).
//
// So we select on content — but by EXCLUDING the diagram kinds we know are
// something else, never by requiring the `classDiagram` keyword. An allowlist
// is fail-open: it drops anything it fails to recognise, silently, and review
// measured exactly that (a `%%{init}%%` theme directive ahead of the keyword
// parses fine and was skipped). A denylist is fail-closed: an unrecognised
// header reaches `diagram()`, which either parses it or produces an attributed
// finding. A future Mermaid diagram kind therefore costs a false positive that
// is loud, not coverage that vanishes.
// Kinds we know eess-mermaid cannot parse but which ARE legal Mermaid. Used only
// to phrase the finding honestly — they still reach the parser (fail-closed), and
// blaming the author's syntax for a grammar gap is the wrong attribution.

export interface EmbeddedDiagramsMatchCodeOptions extends PresetReportOptions {
  /** Glob (matched against a class's directory) restricting which TS classes participate. */
  readonly scope?: string
  /**
   * Completeness direction. Default `left-to-right` — every class named in an
   * embedded diagram must exist in code (a diagram fragment in an ADR need not
   * list every code class).
   */
  readonly completeness?: Direction
}

/**
 * Cross-validate Mermaid **class diagrams** embedded as fenced ```mermaid blocks
 * in the markdown corpus against TypeScript code, with violations pointing at the
 * markdown file and the fence line. Composed from the kernel `correspondence()`.
 *
 * **Scope.** Only class diagrams are compared. A fence declaring another kind
 * (`sequenceDiagram`, `flowchart`, `gantt`, …) is skipped as a different
 * artifact — see {@link embeddedDiagramStats}'s `skipped` for how many. A fence
 * whose kind is unrecognised is still parsed, so an unknown diagram costs a loud
 * finding rather than silent coverage loss.
 *
 * **An empty selection.** A corpus with no class diagrams returns no
 * violations from the comparison; the kernel's evidence check still reports a
 * pass over nothing examined. Gate on {@link embeddedDiagramStats} if a
 * non-empty run is what you mean to assert.
 */
export function embeddedDiagramsMatchCode(
  corpus: Corpus,
  project: ArchProject,
  options: EmbeddedDiagramsMatchCodeOptions = {},
): CollectResult {
  return finishPreset(
    nativeReceipt('embeddedDiagramsMatchCode', [corpus, project, options]),
    options,
  )
}

/** What a run examined — a caller's non-vacuity evidence (ADR-010). */
export interface EmbeddedDiagramStats {
  /** Documents holding at least one fence this binding selects. */
  readonly documents: number
  /**
   * Fences selected for comparison. A fence that turns out not to parse is
   * selected and then reported, not compared — so this is the size of the
   * attempted set, not of the succeeded one.
   */
  readonly diagrams: number
  /**
   * Mermaid fences skipped as another diagram kind. A selector that silently
   * drops units is the failure this binding already shipped once, so the count
   * is reported rather than left implicit (bug 0209).
   */
  readonly skipped: number
}

/**
 * Count what {@link embeddedDiagramsMatchCode} would compare, so a caller can
 * tell "no drift" from "nothing looked at". A green run over zero diagrams is
 * not evidence, and this binding is otherwise unable to say which it produced
 * (bug 0209). Mirrors md-mermaid-er's stats export.
 */
export function embeddedDiagramStats(corpus: Corpus): EmbeddedDiagramStats {
  const n = nativeCounts('embeddedDiagramStats', [corpus], [], ['documents', 'diagrams', 'skipped'])
  return { documents: n('documents'), diagrams: n('diagrams'), skipped: n('skipped') }
}
