import type { ArchViolation } from './violation.js'
import { nativeApplied } from './native-seam.js' // prettier-ignore: one line (finding 4631)

/** Outcome of an `applyFixes` run. */
interface ApplyResult {
  /**
   * Number of distinct edits applied (or, in dry-run, that would apply). Identical fixes are one
   * edit (bug 0564): a copy of an applied edit is counted neither here nor in `skipped`, since
   * that edit cures its finding too.
   */
  readonly applied: number
  /** Number of fixes skipped because they overlapped another fix that differs from them. */
  readonly skipped: number
  /** Absolute paths of the files edited (or that would be edited). */
  readonly files: readonly string[]
  /** One-line descriptions of the applied fixes, in file/offset order. */
  readonly descriptions: readonly string[]
}

/**
 * Apply the deterministic fixes carried by `violations` (plan 0066).
 *
 * Fixes are grouped by file and applied end-to-start so earlier offsets stay
 * valid. Identical fixes (one span, one replacement, from rules that found one
 * defect) are one edit, applied once (bug 0564). Overlapping fixes that differ
 * are **all skipped** — a fix is only ever applied when it is unambiguous, so a
 * collision is reported, never guessed.
 * With `write: false` (dry-run) nothing is written; the result still reports
 * what would change.
 */
export function applyFixes(
  violations: readonly ArchViolation[],
  opts: { write: boolean },
): ApplyResult {
  // The native kernel applies (finding 4631).
  return nativeApplied(violations, opts)
}
