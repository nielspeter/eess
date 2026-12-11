import { recordedPredicate } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { type InterfaceDeclaration, type TypeAliasDeclaration } from 'ts-morph'
import type { Predicate } from '@nielspeter/eess'
import type { TypeMatcher } from '../helpers/type-matchers.js'

/**
 * Union type representing both interface and type alias declarations.
 * Used as the element type for TypeRuleBuilder.
 */
export type TypeDeclaration = InterfaceDeclaration | TypeAliasDeclaration

/**
 * Matches only InterfaceDeclaration elements.
 *
 * @example
 * types(project).that().areInterfaces()  // only interfaces, not type aliases
 */
export function areInterfaces(): Predicate<TypeDeclaration> {
  return recordedPredicate('areInterfaces', '@nielspeter/eess-ts', [])
}

/**
 * Matches only TypeAliasDeclaration elements.
 *
 * @example
 * types(project).that().areTypeAliases()  // only type aliases, not interfaces
 */
export function areTypeAliases(): Predicate<TypeDeclaration> {
  return recordedPredicate('areTypeAliases', '@nielspeter/eess-ts', [])
}

/**
 * Matches types that have a property with the given name.
 * Works for both interfaces (direct properties) and type aliases
 * (resolved type properties).
 *
 * @example
 * types(project).that().haveProperty('sortBy')
 */
export function haveProperty(_name: string): Predicate<TypeDeclaration> {
  return recordedPredicate('haveProperty', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Matches types that have a property whose type satisfies the given matcher.
 * Resolves through type aliases, Partial<>, Pick<>, etc.
 *
 * @example
 * types(project).that().havePropertyOfType('sortBy', isString())
 */
export function havePropertyOfType(
  _name: string,
  _matcher: TypeMatcher,
): Predicate<TypeDeclaration> {
  return recordedPredicate(
    'havePropertyOfType',
    '@nielspeter/eess-ts',
    nativePassed([_name, _matcher]),
  )
}

/**
 * Matches interfaces that extend the given type name, directly or through another interface
 * (bug 0295, ADR-017) — at each level as written, or through an aliased import or a namespace
 * member.
 * For type aliases, checks if the type text references the name.
 *
 * @example
 * types(project).that().extendType('BaseConfig')
 */
export function extendType(_name: string): Predicate<TypeDeclaration> {
  return recordedPredicate('extendType', '@nielspeter/eess-ts', nativePassed([_name]))
}

// --- Internal helpers ---
