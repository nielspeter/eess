import { called as nativeCalled, kernelFormatted, passed as nativePassed } from './native-seam.js'
import type { ArchViolation } from './violation.js'
import { hasEvidence } from './collect-result.js'
import type { EdgeCoverage } from './edge-coverage.js'

/**
 * Format violations as a JSON string.
 *
 * Useful for CI pipelines, custom dashboards, or piping to other tools.
 *
 * @example
 * const violations = collectViolations(rule1, rule2)
 * console.log(formatViolationsJson(violations))
 */
/**
 * The `check --format json` document, as a type.
 *
 * Exported because it is a **contract**, and an unexported contract is one a
 * consumer can only discover by breaking. Without it a TypeScript consumer gets
 * a runtime failure where they could have had a red build — and our own tests
 * had to hand-roll the shape and cast through `unknown`, which is the kind of
 * ADR-005 exemption that should not be needed against our own output.
 *
 * Changing these types is changing the agent contract. Treat a field removal or
 * a narrowed union as breaking.
 */
export interface ArchJsonViolation {
  readonly rule: string
  readonly ruleId: string | null
  readonly severity: 'error' | 'warn'
  readonly element: string
  /**
   * The source file, or `null` when the finding has no location.
   *
   * For `kind: 'configuration'` this is the **rule file** that declared the
   * rule — not the code under test — because the CLI attributes findings to
   * their origin before rendering. It is `null` only for findings produced
   * after that step. Never use it to detect a configuration finding; use `kind`.
   */
  readonly file: string | null
  /** `null` when there is no location; `1` on an attributed file means the file, not a position. */
  readonly line: number | null
  /**
   * What kind of finding this is, and therefore what to do about it.
   *
   * `'violation'` — the code is wrong. `'configuration'` — the **rule**
   * enforces nothing, so editing the code cannot clear it.
   *
   * A consumer should treat an **unrecognised** value as `'violation'`: that
   * keeps widening this union non-breaking, and configuration findings today
   * already span four distinct remedies (a rule that matched nothing, a rule
   * file that could not be evaluated, rules after a failure that never ran, and
   * a stale baseline) which may earn their own names later.
   */
  readonly kind: 'violation' | 'configuration'
  readonly message: string
  readonly because: string | null
  readonly suggestion: string | null
  readonly docs: string | null
  readonly codeFrame: string | null
  readonly measured: number | null
  /**
   * Other files this one finding concerns, or `null` when it concerns only its
   * own (bug 0239).
   *
   * A finding about a RELATIONSHIP — two duplicate bodies, a cluster of them —
   * is reported at one file and is about several. A consumer that filters by
   * `file` alone will hide it from whoever edited any of the others, which is
   * the bug this field exists to stop being reproduced downstream. If you
   * filter, read this too.
   */
  readonly relatedFiles: readonly string[] | null
}

/** One finding removed by an inline `// eess-exclude` comment. */
export interface ArchJsonSuppression {
  readonly ruleId: string
  readonly file: string
}

/** An allowlist rule that had subjects but tested no edges. */
export interface ArchJsonUntestedAllowlist {
  readonly rule: string
  readonly subjects: number
  readonly edges: number
}

/** The whole document emitted by `check --format json`. */
export interface ArchJsonReport {
  readonly summary: {
    readonly total: number
    readonly errors: number
    readonly warnings: number
    readonly reason: string | null
    /** Units examined — `null` when the caller supplied no evidence. */
    readonly examined: number | null
  }
  readonly untestedAllowlists: readonly ArchJsonUntestedAllowlist[]
  readonly commentSuppressed: readonly ArchJsonSuppression[]
  readonly violations: readonly ArchJsonViolation[]
}

export function formatViolationsJson(
  violations: ArchViolation[],
  reason?: string,
  /**
   * Allowlist rules that tested no edges (bug 0015).
   *
   * **Passed in, not read from module state.** The first cut called
   * `untestedRules()` here, which made a documented pure formatter impure: a
   * per-rule JSON document in a vitest suite named rules from every earlier
   * rule in the process, because nothing resets between them. Same input,
   * different output depending on history.
   */
  untested?: readonly EdgeCoverage[],
): string {
  const given = nativePassed([violations, reason, untested])
  if (untested === undefined) untested = []
  return nativeCalled('formatViolationsJson', '@nielspeter/eess', given, () => {
    // The native kernel's formatter (finding 5201): the evidence carried as data, which `JSON.stringify`
    // drops from an array; the comment suppressions are the run's, which the native kernel holds.
    const list = hasEvidence(violations)
      ? { violations: [...violations], evidence: { examined: violations.examined } }
      : violations
    return kernelFormatted('formatViolationsJson', list, [reason ?? null, untested])
  })
}
