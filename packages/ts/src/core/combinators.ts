import type { Predicate } from '@nielspeter/eess'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import type { TypeMatcher } from './type-matcher.js'
import { combine as kernelCombine, negation } from '@nielspeter/eess/internal'

/**
 * Negates a predicate or type matcher.
 *
 * Accepts both `Predicate<T>` objects (used in `.that()` chains) and
 * `TypeMatcher` functions (used in `.should()` condition arguments).
 *
 * @example
 * // Negate a predicate:
 * functions(p).that().satisfy(not(areAsync())).should()...
 *
 * // Negate a type matcher:
 * .should().haveReturnTypeMatching(not(matching(/void/)))
 */
export function not<T>(input: Predicate<T>): Predicate<T>
export function not(input: TypeMatcher): TypeMatcher
export function not<T>(input: Predicate<T> | TypeMatcher): Predicate<T> | TypeMatcher {
  return nativeCalled('not', '@nielspeter/eess-ts', nativePassed([input]), () => {
    // Core's negation (ADR-025 clause 17, finding 5621): every negation is a tree the kernel compiles.
    return negation(input)
  })
}

/**
 * Combines predicates or type matchers with AND logic.
 *
 * All inputs must be the same kind: either all `Predicate<T>` or all
 * `TypeMatcher`. Requires at least one argument.
 *
 * @example
 * // Combine predicates:
 * functions(p).that().satisfy(and(areAsync(), areExported())).should()...
 *
 * // Combine type matchers:
 * .should().haveReturnTypeMatching(and(matching(/Promise/), not(matching(/void/))))
 */
export function and<T>(...predicates: Predicate<T>[]): Predicate<T>
export function and(...matchers: TypeMatcher[]): TypeMatcher
export function and<T>(...inputs: (Predicate<T> | TypeMatcher)[]): Predicate<T> | TypeMatcher {
  return nativeCalled('and', '@nielspeter/eess-ts', inputs, () => {
    return combine(inputs, 'all')
  })
}

/**
 * Combines predicates or type matchers with OR logic.
 *
 * All inputs must be the same kind: either all `Predicate<T>` or all
 * `TypeMatcher`. Requires at least one argument.
 *
 * @example
 * // Combine predicates:
 * functions(p).that().satisfy(or(areAsync(), areExported())).should()...
 *
 * // Combine type matchers:
 * .should().haveReturnTypeMatching(or(matching(/Promise/), matching(/Collection/)))
 */
export function or<T>(...predicates: Predicate<T>[]): Predicate<T>
export function or(...matchers: TypeMatcher[]): TypeMatcher
export function or<T>(...inputs: (Predicate<T> | TypeMatcher)[]): Predicate<T> | TypeMatcher {
  return nativeCalled('or', '@nielspeter/eess-ts', inputs, () => {
    return combine(inputs, 'any')
  })
}

/** Core's `and()`/`or()` body (ADR-025 clause 17, finding 5621), with this dialect's noun for the function kind. */
function combine<T>(
  inputs: (Predicate<T> | TypeMatcher)[],
  op: 'all' | 'any',
): Predicate<T> | TypeMatcher {
  return kernelCombine(inputs, op, 'TypeMatcher')
}
