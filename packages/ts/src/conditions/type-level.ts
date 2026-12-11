import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { InterfaceDeclaration, TypeAliasDeclaration } from 'ts-morph'
import type { TypeMatcher } from '../helpers/type-matchers.js'

// Inline the type alias to avoid conditions → predicates import cycle
type TypeDeclaration = InterfaceDeclaration | TypeAliasDeclaration

/**
 * Assert that a named property's type satisfies the given matcher.
 *
 * This is the key condition for type-level architecture rules.
 * Resolves through type aliases, Partial<>, Pick<>, etc.
 *
 * Elements without the named property are skipped (no violation).
 * Use the `haveProperty()` predicate to filter to types that have the property.
 *
 * @example
 * // sortBy must not be bare string
 * types(project)
 *   .that().haveProperty('sortBy')
 *   .should().havePropertyType('sortBy', not(isString()))
 *   .check()
 *
 * // sortBy must be a union of string literals
 * types(project)
 *   .that().haveProperty('sortBy')
 *   .should().havePropertyType('sortBy', isUnionOfLiterals())
 *   .check()
 */
export function havePropertyType(
  _propertyName: string,
  _matcher: TypeMatcher,
): Condition<TypeDeclaration> {
  return recordedCondition(
    'havePropertyType',
    '@nielspeter/eess-ts',
    nativePassed([_propertyName, _matcher]),
  )
}
