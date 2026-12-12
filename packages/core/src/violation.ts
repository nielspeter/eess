import { kernelText } from './native-seam.js'

/**
 * A single architecture rule violation.
 *
 * Represents one element that failed to satisfy a condition.
 */
/**
 * A deterministic, unique text edit that repairs a violation (plan 0066). Emitted
 * by a condition ONLY when the fix is provably unambiguous (e.g. a broken link
 * whose target resolves to exactly one file); ambiguous or judgment cases carry
 * no fix and are reported instead. `applyFixes` writes these.
 */
export interface ArchFix {
  /** Absolute path of the file to edit. */
  file: string
  /** 0-based character offset of the start of the span to replace. */
  start: number
  /** 0-based character offset of the end of the span (exclusive). */
  end: number
  /** Replacement text for `[start, end)`. */
  replacement: string
  /** One-line human description, e.g. 'rewrite link → work/plans/completed/0009.md'. */
  describe: string
}

export interface ArchViolation {
  /** Human-readable rule description (from the fluent chain) */
  rule: string
  /** Unique rule identifier from .rule({ id }) */
  ruleId?: string
  /** Element identifier, e.g. "OrderService.getTotal()" or "parseConfig" */
  element: string
  /** Absolute file path where the violation occurs */
  file: string
  /** Line number where the violating element starts */
  line: number
  /**
   * Other files this one finding concerns, when it concerns more than one.
   *
   * A finding carries a single `file`, which is where it is REPORTED. Some
   * findings are about a relationship — two bodies that duplicate each other,
   * a cluster of them — and for those, one path cannot say what the finding is
   * about. Anything that filters by file must see the rest, or it hides the
   * finding from the very person who caused it.
   *
   * Bug 0239 is the measured case: a duplicate-body finding anchors on whichever
   * member the source walk reached first, so a developer who pasted a body into
   * a second file ran `--changed` and was told nothing — the finding sat on the
   * file they had not touched, and which file that was came down to how the OS
   * enumerated a directory.
   *
   * Optional, and additive. A single-file finding omits it and every existing
   * producer keeps compiling; a consumer that ignores it behaves exactly as
   * before. `file` remains where the finding is reported, so messages, editors
   * and baselines are unaffected.
   */
  relatedFiles?: readonly string[]
  /** Human-readable description of what went wrong */
  message: string
  /**
   * Stable identity for baseline matching, when the rendered message is not a
   * safe identifier.
   *
   * By default a violation is identified by `rule::element::message`, which is
   * right as long as the message says only what is wrong. It breaks when the
   * message also encodes *circumstances*:
   *
   * - a derived population — `"3 of 5 files … use X"` becomes `"4 of 6"` when
   *   an unrelated sibling is added, and every accepted finding in that folder
   *   changes identity;
   * - an ordering — a pairwise detector that reports `A → B` reports `B → A`
   *   when the file walk runs in a different order, which is a property of the
   *   filesystem, not of the code;
   * - a coordinate — `"at line 12"` moves when anything above it is edited.
   *
   * Set this to a canonical form and identity survives all three. It replaces
   * both `element` and `message` in the hash, so it must be unique per finding
   * within a rule: two distinct violations sharing one identity are one
   * violation to the baseline, and accepting either accepts both. Absolute
   * paths inside it are fine — they are normalised away with the rest
   * (`src/core/identity-root.ts`).
   *
   * The rendered output is unaffected; this is identity only.
   */
  identity?: string

  /**
   * The measurement this finding reports, for a metric condition — bug 0012.
   *
   * The baseline stores it and compares rather than equates, so improving a
   * metric stays green while regressing past the accepted value fails. Absent
   * on every non-metric finding, where equality of identity is the right test.
   */
  measured?: number
  /**
   * What {@link measured} counts — `code-lines`, `methods`, `complexity`.
   *
   * The baseline persists it and refuses to compare a stored measurement
   * against a current one carrying a different unit
   * ([bug 0171](../../../work/bugs/fixed/0171-a-metric-unit-change-silently-loosens-every-baselined-ratchet.md)).
   * Without it, changing what a metric COUNTS silently moved every baselined
   * ceiling: `linesOfCode` went from span lines to code lines, entries kept
   * matching on identity, and a class could then grow to roughly three times
   * its accepted size while the build stayed green.
   *
   * Absent on findings from a producer that predates this, which the baseline
   * treats as "unit unknown" — comparable only for the metrics whose meaning
   * has never changed.
   */
  measuredUnit?: string
  /** Optional rationale provided via .because() */
  because?: string
  /** Source code snippet around the violation line */
  codeFrame?: string
  /** Actionable suggestion for fixing the violation (e.g. "Replace parseInt() with this.extractCount()") */
  suggestion?: string
  /** Link to documentation — ADR, wiki, style guide */
  docs?: string
  /** A deterministic, unique text edit that repairs this violation (plan 0066). */
  fix?: ArchFix
  /** Severity of this violation. Absent means 'error' (the default). */
  severity?: 'error' | 'warn'
  /**
   * When true, this is a meta-finding about rule *configuration* (e.g. an empty
   * selector or empty discovery), not about a source file. It has no changed
   * file to attribute to, so the diff-aware and baseline filters must NOT drop
   * it — otherwise the guard silently re-greens under the standard CI mode
   * (ADR-008; plan 0067).
   */
  bypassFilters?: boolean
}

/**
 * Unicode codepoint order — the only comparator admissible anywhere a baseline identity, an
 * `element`, or a reported location is derived from a sort.
 *
 * `String.prototype.localeCompare` without an explicit locale reads the **host** locale from
 * `LANG`/`LC_ALL`, so a value sorted with it differs between a developer's machine and CI.
 * Measured on plain ASCII: `['hrad','chata']` sorts to `chata,hrad` under `en-US` and to
 * `hrad,chata` under `cs-CZ`, because Czech collates `ch` after `h`. One
 * finding, two baseline hashes, diverging only in the place hardest to debug.
 *
 * The codebase already knew: `module-edges.ts` wrote *"`localeCompare` is ICU/locale sensitive
 * — exactly the machine-dependent ordering `conditions/slice.ts` goes out of its way to
 * eliminate, because a value that differs per machine gives one finding two identities"* — 60
 * lines above a `localeCompare` in the identity discriminator, while `conditions/slice.ts`
 * eliminated its own machine-dependence *using `localeCompare`*. Four sites in all.
 *
 * `tests/tools/scan-locale-ordering.test.ts` is what keeps that from recurring: a runtime row
 * cannot catch it, because on an `en-US` machine both comparators agree — a guard written for
 * this defect passed 16/16 with the defect reinstated.
 */
export function byCodepoint(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/**
 * The subject `hashViolation` keys a baseline entry on: `identity`, or `element::message`.
 *
 * **Exported and consumed by `hashViolation`/`hashSubject`** rather than duplicated. An earlier
 * draft kept a private copy here on the reasoning that `core/` must not depend on `helpers/` —
 * true, but backwards: `helpers/baseline.ts` already imports from `core/`, which is the
 * permitted direction, and `core/identity-root.ts` records the same move for the same reason.
 * A copy plus a test asserting the copies agree is strictly worse than one definition: the
 * test can only compare the formulas over fixtures it happens to build, and the first draft's
 * fixture shared every field, so it agreed under any formula.
 */
export function subjectOf(violation: ArchViolation): string {
  // The native kernel's (finding 5209).
  return kernelText('subjectOf', [violation])
}
