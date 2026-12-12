import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { ArchConfigError } from '@nielspeter/eess'
import type { Condition } from '@nielspeter/eess'
import type { ExpressionMatcher } from '../helpers/matchers.js'
import type { ArchCall } from '../models/arch-call.js'

/**
 * The filtered call set must be empty --- no calls should match the predicates.
 */
export function notExist(): Condition<ArchCall> {
  return Object.freeze(recordedCondition('callNotExist', '@nielspeter/eess-ts', []))
}

/**
 * Assert that at least one callback argument contains a match.
 *
 * Searches every callback the call passes — as `extractCallbacks` reads them (bug 0324) — for a node matching the
 * given ExpressionMatcher.
 */
export function haveCallbackContaining(_matcher: ExpressionMatcher): Condition<ArchCall> {
  return recordedCondition(
    'callHaveCallbackContaining',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Assert that NO callback argument contains a match.
 *
 * Produces one violation per matching node found in any callback — see `extractCallbacks` (bug 0324) for
 * which arguments hold one.
 */
export function notHaveCallbackContaining(_matcher: ExpressionMatcher): Condition<ArchCall> {
  return recordedCondition(
    'callNotHaveCallbackContaining',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Assert that at least one object literal argument has ALL named properties.
 *
 * Scans all arguments of each call for ObjectLiteralExpression nodes.
 * Passes if at least one object literal argument contains every
 * specified property name.
 *
 * @throws {Error} if called with zero property names
 */
export function haveArgumentWithProperty(..._names: string[]): Condition<ArchCall> {
  if (_names.length === 0)
    throw new ArchConfigError(
      'haveArgumentWithProperty',
      'haveArgumentWithProperty requires at least one property name',
    )
  return recordedCondition('haveArgumentWithProperty', '@nielspeter/eess-ts', _names)
}

/**
 * Assert that NO object literal argument has ANY of the named properties.
 *
 * Scans all arguments of each call for ObjectLiteralExpression nodes.
 * Reports one violation per forbidden property found in any argument.
 *
 * @throws {Error} if called with zero property names
 */
export function notHaveArgumentWithProperty(..._names: string[]): Condition<ArchCall> {
  if (_names.length === 0)
    throw new ArchConfigError(
      'notHaveArgumentWithProperty',
      'notHaveArgumentWithProperty requires at least one property name',
    )
  return recordedCondition('notHaveArgumentWithProperty', '@nielspeter/eess-ts', _names)
}

/**
 * Assert that at least one argument subtree contains a match.
 *
 * Searches ALL arguments of each call recursively using `findMatchesInCode`,
 * which tests each argument itself too (bug 0323).
 * This is a superset of `haveCallbackContaining` — it searches the entire
 * subtree of every argument (object literals, callbacks, nested expressions),
 * not just function-like arguments. Use `haveCallbackContaining` when you
 * only want to search callback bodies.
 */
export function haveArgumentContaining(_matcher: ExpressionMatcher): Condition<ArchCall> {
  return recordedCondition(
    'callHaveArgumentContaining',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Assert that NO argument subtree contains a match.
 *
 * Searches ALL arguments of each call recursively using `findMatchesInCode`,
 * which tests each argument itself too (bug 0323).
 * Produces one violation per matching node found in any argument.
 *
 * This is a superset of `notHaveCallbackContaining` — it searches the entire
 * subtree of every argument (object literals, callbacks, nested expressions),
 * not just function-like arguments. Use `notHaveCallbackContaining` when you
 * only want to search callback bodies.
 */
export function notHaveArgumentContaining(_matcher: ExpressionMatcher): Condition<ArchCall> {
  return recordedCondition(
    'callNotHaveArgumentContaining',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}
