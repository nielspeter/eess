import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { ExpressionMatcher } from '../helpers/matchers.js'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * Function body must contain at least one node matching the matcher.
 */
export function functionContain(_matcher: ExpressionMatcher): Condition<ArchFunction> {
  return recordedCondition('functionContain', '@nielspeter/eess-ts', nativePassed([_matcher]))
}

/**
 * Function body must NOT contain any node matching the matcher.
 */
export function functionNotContain(_matcher: ExpressionMatcher): Condition<ArchFunction> {
  return recordedCondition('functionNotContain', '@nielspeter/eess-ts', nativePassed([_matcher]))
}

/**
 * Function body must use the 'good' pattern instead of the 'bad' pattern.
 */
export function functionUseInsteadOf(
  _bad: ExpressionMatcher,
  _good: ExpressionMatcher,
): Condition<ArchFunction> {
  return recordedCondition(
    'functionUseInsteadOf',
    '@nielspeter/eess-ts',
    nativePassed([_bad, _good]),
  )
}

/**
 * Function must not have an empty body (zero statements).
 *
 * Expression-bodied arrows (`() => expr`) always pass — they have no block body.
 * A function with only comments is still considered empty (comments are not statements).
 */
export function functionNotHaveEmptyBody(): Condition<ArchFunction> {
  return recordedCondition('functionNotHaveEmptyBody', '@nielspeter/eess-ts', [])
}
