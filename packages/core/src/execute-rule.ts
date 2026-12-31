import type { ArchViolation } from './violation.js'
import { type CollectResult, collectResult } from './collect-result.js'
import type { CheckOptions } from './check-options.js'
import type { RuleMetadata } from './rule-metadata.js'
import { ArchRuleError } from './errors.js'
import { reportViolations } from './report.js'
import { nativeFiltered, nativeExecuted } from './native-seam.js' // prettier-ignore: one line (finding 4285)

/**
 * Context for executing a rule's terminal methods.
 * Shared across all builder types (RuleBuilder, SliceRuleBuilder,
 * SchemaRuleBuilder, ResolverRuleBuilder, PairFinalBuilder, SmellBuilder).
 */
export interface ExecuteRuleContext {
  reason?: string
  /**
   * This rule's own sentence, deferred (bug 0258).
   *
   * A thunk rather than a string because `filterContext()` runs on every
   * terminal call and this is only read when an id-less rule turns out to have
   * an exclusion comment it cannot honour — the same shape `facts()` already
   * uses for `describeRule` a few lines above it.
   */
  describe?: () => string
  metadata?: RuleMetadata
  exclusions?: (string | RegExp)[]
  /** The places of the exclusions `silent()` declares, with a reason, to match nothing in some runs. */
  silentIndices?: Set<number>
  /** The places of those it was given no reason for, which declare nothing. */
  unstatedIndices?: Set<number> | undefined
  /** Bug 0233: the rule declared `.expectAllExcluded()`. */
  expectAllExcluded?: boolean
  /** The rule declared `.expectEmpty()`: what is said of an exclusion that matches nothing says so. */
  expectEmpty?: boolean
}

/**
 * Stamp rule metadata onto violations and apply the rule's exclusions.
 *
 * Extracted to eliminate terminal-method duplication across builders. Baseline
 * and diff filtering are NOT done here — `executeCheck`/`executeWarn` apply
 * those after calling this — and neither is the terminal action.
 *
 * **Mutates the violations it is given** and returns a filtered array of the
 * same objects. Every in-repo producer builds fresh violations per call, so this
 * is safe today; a caller that hands one array to two rules would see the first
 * rule's metadata stick. Stated because this is exported API.
 */
export function applyFilters(
  violations: ArchViolation[],
  ctx: ExecuteRuleContext,
): ArchViolation[] {
  // ADR-025 clause 1 (finding 4285): a native receipt is filtered by the native kernel.
  return nativeFiltered(violations, ctx)
}

/**
 * Execute the terminal "check" action: apply options, format, throw on violations.
 */
export function executeCheck(
  violations: CollectResult,
  ctx: ExecuteRuleContext,
  options?: CheckOptions,
): void {
  // ADR-025 clause 1 (finding 4285): the native kernel filters, narrows, reports and decides; this
  // throws where it always has, so a failing test's stack is eess's own.
  const filtered = nativeExecuted('check', violations, ctx, options)
  if (filtered.length > 0) {
    const evidence = {
      examined: violations.examined,
      sourceEmpty: violations.sourceEmpty,
      declaredEmpty: violations.declaredEmpty,
      deadGlob: violations.deadGlob,
      undecided: violations.undecided,
      declaredMissing: violations.declaredMissing,
    }
    reportViolations(collectResult(filtered, evidence), {
      format: options?.format,
      reason: ctx.reason,
    })
    throw new ArchRuleError(filtered, ctx.reason)
  }
}

/**
 * Execute the terminal "warn" action: apply options, format, log to stderr.
 */
export function executeWarn(
  violations: ArchViolation[],
  ctx: ExecuteRuleContext,
  options?: CheckOptions,
): void {
  // ADR-025 clause 1 (finding 4285): the native kernel filters, narrows, reports and decides; this
  // throws what it escalates.
  const escalated = nativeExecuted('warn', violations, ctx, options)
  if (escalated.length > 0) {
    throw new ArchRuleError(escalated, ctx.reason)
  }
}
