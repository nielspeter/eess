import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ExpressionMatcher } from '../helpers/matchers.js'
import { type ModuleBodyOptions } from '../helpers/body-traversal.js'

// ─── Module body conditions ────────────────────────────────────────

/**
 * Module must contain at least one node matching the matcher.
 *
 * Default: searches the entire file. With `{ scopeToModule: true }`,
 * only searches top-level statements (skips class/function bodies).
 */
export function moduleContain(
  _matcher: ExpressionMatcher,
  _options?: ModuleBodyOptions,
): Condition<SourceFile> {
  return recordedCondition(
    'moduleContain',
    '@nielspeter/eess-ts',
    nativePassed([_matcher, _options]),
  )
}

/**
 * Module must NOT contain any node matching the matcher.
 *
 * Produces one violation per matching node found.
 * Default: searches the entire file. With `{ scopeToModule: true }`,
 * only searches top-level statements (skips class/function bodies).
 */
export function moduleNotContain(
  _matcher: ExpressionMatcher,
  _options?: ModuleBodyOptions,
): Condition<SourceFile> {
  return recordedCondition(
    'moduleNotContain',
    '@nielspeter/eess-ts',
    nativePassed([_matcher, _options]),
  )
}

/**
 * Module must use the 'good' pattern instead of the 'bad' pattern.
 *
 * Combines notContain(bad) and contain(good) into a single condition
 * with better violation messages.
 */
export function moduleUseInsteadOf(
  _bad: ExpressionMatcher,
  _good: ExpressionMatcher,
  _options?: ModuleBodyOptions,
): Condition<SourceFile> {
  return recordedCondition(
    'moduleUseInsteadOf',
    '@nielspeter/eess-ts',
    nativePassed([_bad, _good, _options]),
  )
}
