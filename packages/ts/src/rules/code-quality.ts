export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * All public methods must have JSDoc comments.
 *
 * Methods with no explicit scope or scope 'public' are checked.
 * Private and protected methods are skipped.
 *
 * @example
 * import { requireJsDocOnPublicMethods } from '@nielspeter/eess-ts/rules/code-quality'
 *
 * classes(p).that().areExported()
 *   .should().satisfy(requireJsDocOnPublicMethods())
 *   .because('public API must be documented')
 *   .check()
 */
export function requireJsDocOnPublicMethods(): Condition<ClassDeclaration> {
  return recordedCondition(
    'requireJsDocOnPublicMethods',
    '@nielspeter/eess-ts/rules/code-quality',
    [],
  )
}

/**
 * Classes must not have public non-static mutable fields.
 *
 * Static readonly fields (constants) are allowed.
 * Use private fields with getters/setters instead.
 *
 * @example
 * ```typescript
 * import { noPublicFields } from '@nielspeter/eess-ts/rules/code-quality'
 *
 * classes(p).that().resideInFolder('src/domain/')
 *   .should().satisfy(noPublicFields())
 *   .because('encapsulate state behind methods')
 *   .check()
 * ```
 */
export function noPublicFields(): Condition<ClassDeclaration> {
  return recordedCondition('noPublicFields', '@nielspeter/eess-ts/rules/code-quality', [])
}

/**
 * No member code of a class may contain magic numbers: method, constructor and accessor bodies,
 * parameter defaults, property initializers and static blocks (bug 0306). Decorators, computed member
 * names and `extends` are not read: a number in `@Max(150)` or `@Column({ precision: 12 })` is named by the
 * decorator that takes it, and reading them would report every validation and ORM field.
 *
 * Numbers 0, 1, -1, 2, 10, 100 are allowed by default.
 * Configure with options.allowed to customize.
 *
 * A number that is the whole value of one of the class's own properties or its members' parameter
 * defaults, a default inside a destructured parameter included, is named by it, and is not reported
 * — read through a sign, parentheses, `as`, `<T>`,
 * `satisfies` and `!`, so `static readonly LIMIT = 5000 as const` is named too.
 *
 * A finding names the member the number sits in — `Class.method`, `Class.constructor`,
 * `Class.static` for a static block — so a number in a method keeps the message it always had.
 *
 * @example
 * import { noMagicNumbers } from '@nielspeter/eess-ts/rules/code-quality'
 *
 * classes(p).that().haveNameEndingWith('Service')
 *   .should().satisfy(noMagicNumbers())
 *   .because('extract constants for readability')
 *   .warn()
 *
 * // Custom allowed list
 * classes(p).should().satisfy(noMagicNumbers({ allowed: [0, 1, -1, 200, 404] })).warn()
 */
export function noMagicNumbers(_options?: { allowed?: number[] }): Condition<ClassDeclaration> {
  return recordedCondition(
    'noMagicNumbers',
    '@nielspeter/eess-ts/rules/code-quality',
    nativePassed([_options]),
  )
}
