import type { Predicate } from './predicate.js'
import { called as nativeCalled, passed as nativePassed } from './native-seam.js'
import { combineGlobs, negateGlobs } from './glob-site.js'
import {
  combinedTest,
  kleene,
  matcherOf,
  negatedTest,
  negatedTwoValued,
  negatedUndecided,
} from './undecided.js'

/**
 * A function that tests a value against a condition.
 *
 * Dialect-independent generalization of a matcher. The TS dialect's
 * `TypeMatcher = (type: Type) => boolean` is structurally a `Matcher<Type>`, so
 * it composes with `not`/`and`/`or` without the kernel knowing about ts-morph.
 */
export type Matcher<V> = (value: V) => boolean

/**
 * Negates a predicate or matcher.
 *
 * Accepts both `Predicate<T>` objects (used in `.that()` chains) and
 * `Matcher<V>` functions (e.g. type matchers used in `.should()` arguments).
 *
 * @example
 * // Negate a predicate:
 * functions(p).that(not(areAsync())).should()...
 *
 * // Negate a type matcher:
 * .should().haveReturnTypeMatching(not(matching(/void/)))
 */
export function not<T>(input: Predicate<T>): Predicate<T>
export function not<V>(input: Matcher<V>): Matcher<V>
export function not<T, V>(input: Predicate<T> | Matcher<V>): Predicate<T> | Matcher<V> {
  return nativeCalled('not', '@nielspeter/eess', nativePassed([input]), () => {
    return negation(input)
  })
}

/**
 * The body of `not()`, which eess-ts's `not()` shares (ADR-025 clause 17): every negation is a
 * tree the kernel compiles.
 */
export function negation<T, V>(input: Predicate<T> | Matcher<V>): Predicate<T> | Matcher<V> {
  if (typeof input === 'function') {
    return matcherOf([input])
  }
  return {
    description: `not (${input.description})`,
    test: negatedTwoValued(input),
    // Negation-normal-form push-down: `op` inverts as well as `polarity`.
    // `not(unsatisfiable)` selects everything, so a negated site is
    // over-selection rather than vacuity and can never be a fault — but a
    // `not` nested inside the subtree flips it back, which is why this cannot
    // just flip polarity. See `negateGlobs`.
    globs: input.globs && negateGlobs(input.globs),
    // ADR-021: unknown stays unknown under negation, and `test` above throws on it as the input's does.
    ...(input.undecided && {
      undecided: negatedUndecided(input),
      test: negatedTest(input),
    }),
  }
}

/**
 * Every input to `and()`/`or()` must be the same kind.
 *
 * `eess-ts` carried a byte-identical copy — `no-copy-paste` reported it at
 * 100%, with only the noun in the message differing — so the noun is now the
 * parameter and the check has one owner.
 *
 * A `TypeError` and not a filtered result: mixing an object predicate with a
 * matcher function silently drops one kind (the implementations below filter
 * by `typeof`), so a rule composed that way would narrow by half of what its
 * author wrote and pass on the rest. Refusing at composition time is the only
 * point where the mistake is still visible.
 */
function assertHomogeneous<T, V>(
  inputs: (Predicate<T> | Matcher<V>)[],
  matcherNoun = 'Matcher',
): void {
  if (inputs.length === 0) return
  const firstIsFunction = typeof inputs[0] === 'function'
  if (inputs.some((i) => (typeof i === 'function') !== firstIsFunction)) {
    throw new TypeError(`Cannot mix Predicate objects and ${matcherNoun} functions in and()/or()`)
  }
}

/**
 * Combines predicates or matchers with AND logic.
 *
 * All inputs must be the same kind: either all `Predicate<T>` or all
 * `Matcher<V>`. Requires at least one argument.
 *
 * @example
 * // Combine predicates:
 * functions(p).that(and(areAsync(), areExported())).should()...
 *
 * // Combine type matchers:
 * .should().haveReturnTypeMatching(and(matching(/Promise/), not(matching(/void/))))
 */
export function and<T>(...predicates: Predicate<T>[]): Predicate<T>
export function and<V>(...matchers: Matcher<V>[]): Matcher<V>
export function and<T, V>(...inputs: (Predicate<T> | Matcher<V>)[]): Predicate<T> | Matcher<V> {
  return nativeCalled('and', '@nielspeter/eess', inputs, () => {
    return combine(inputs, 'all')
  })
}

/**
 * Combines predicates or matchers with OR logic.
 *
 * All inputs must be the same kind: either all `Predicate<T>` or all
 * `Matcher<V>`. Requires at least one argument.
 *
 * @example
 * // Combine predicates:
 * functions(p).that(or(areAsync(), areExported())).should()...
 *
 * // Combine type matchers:
 * .should().haveReturnTypeMatching(or(matching(/Promise/), matching(/Collection/)))
 */
export function or<T>(...predicates: Predicate<T>[]): Predicate<T>
export function or<V>(...matchers: Matcher<V>[]): Matcher<V>
export function or<T, V>(...inputs: (Predicate<T> | Matcher<V>)[]): Predicate<T> | Matcher<V> {
  return nativeCalled('or', '@nielspeter/eess', inputs, () => {
    return combine(inputs, 'any')
  })
}

/**
 * The body `and()` and `or()` share, with the quantifier as its one parameter.
 *
 * They were the same fifteen lines twice — `no-copy-paste` reported them at
 * 98%, across both packages — but the reason to share them is that **three
 * choices have to agree and nothing was making them**:
 *
 * | `op`    | quantifier | joined with | glob node |
 * | ------- | ---------- | ----------- | --------- |
 * | `'all'` | `every`    | `' and '`   | `'all'`   |
 * | `'any'` | `some`     | `' or '`    | `'any'`   |
 *
 * A conjunction selects nothing as soon as ONE input does; a disjunction only
 * when EVERY input does. Pairing `some` with a `'all'` glob node — one edit
 * away, in two files, when they were written out separately — reports a live
 * selector as dead, which is a configuration finding against a rule that is
 * fine. Deriving all three from `op` is what makes that unreachable.
 *
 * Inputs that declare no globs become retained opaque children rather than
 * being dropped: dropping them is what would red `or(deadGlob, byName)`.
 *
 * eess-ts's `and()` and `or()` share it, with their noun for the function kind (ADR-025 clause 17).
 */
export function combine<T, V>(
  inputs: (Predicate<T> | Matcher<V>)[],
  op: 'all' | 'any',
  matcherNoun = 'Matcher',
): Predicate<T> | Matcher<V> {
  assertHomogeneous(inputs, matcherNoun)
  // The kernel judges every combination (`every` for `'all'`, `some` for `'any'`, finding 5587).
  if (typeof inputs[0] === 'function') {
    return matcherOf(
      inputs.filter((input): input is Matcher<V> => typeof input === 'function'),
      op,
    )
  }
  const predicates = inputs.filter((input): input is Predicate<T> => typeof input !== 'function')
  return {
    description: predicates.map((p) => p.description).join(op === 'all' ? ' and ' : ' or '),
    // Replaced by `kleene`'s `test` below when an input can be undecided: the spread comes after.
    test: combinedTest(predicates, op),
    // ADR-021: an input that can be undecided puts the pair on the one truth table, which overrides
    // the two-valued `test` above; inputs that cannot keep it, and pay nothing.
    ...(predicates.some((p) => p.undecided) && kleene(predicates, op)),
    globs: combineGlobs(
      op,
      predicates.map((p) => p.globs),
    ),
  }
}
