import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ExpressionMatcher } from '../helpers/matchers.js'

// ─── Class body conditions ──────────────────────────────────────────

/**
 * Class body must contain at least one node matching the matcher.
 *
 * Violation if nothing in the class's member code contains a match: method, constructor and
 * accessor bodies, parameter defaults, property initializers and static blocks. Not decorators,
 * computed names or `extends` — wiring cannot satisfy a must-contain rule (bug 0307).
 */
export function classContain(_matcher: ExpressionMatcher): Condition<ClassDeclaration> {
  return recordedCondition('classContain', '@nielspeter/eess-ts', nativePassed([_matcher]))
}

/**
 * Class body must NOT contain any node matching the matcher.
 *
 * Violation for EACH matching node found in any code the class runs: its member code, and every
 * decorator expression, computed member name and the `extends` expression (bug 0307).
 * Reports the specific line where the violation occurs.
 */
export function classNotContain(_matcher: ExpressionMatcher): Condition<ClassDeclaration> {
  return recordedCondition('classNotContain', '@nielspeter/eess-ts', nativePassed([_matcher]))
}

/**
 * Class body must use the 'good' pattern instead of the 'bad' pattern.
 *
 * Combines notContain(bad) and contain(good) into a single condition
 * with better violation messages.
 *
 * Two types of violations:
 * 1. Class contains the 'bad' pattern — "use X instead of Y at line N"
 * 2. Class does not contain the 'good' pattern — "expected X but not found"
 */
export function classUseInsteadOf(
  _bad: ExpressionMatcher,
  _good: ExpressionMatcher,
): Condition<ClassDeclaration> {
  return recordedCondition('classUseInsteadOf', '@nielspeter/eess-ts', nativePassed([_bad, _good]))
}

/**
 * Class must not have an empty body (zero members).
 *
 * A class with only comments is still considered empty.
 */
export function classNotHaveEmptyBody(): Condition<ClassDeclaration> {
  return recordedCondition('classNotHaveEmptyBody', '@nielspeter/eess-ts', [])
}
