import { recordedTypeMatcher } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { TypeMatcher } from '../core/type-matcher.js'

export type { TypeMatcher }

/**
 * Matches bare `string` type.
 * Does NOT match string literal types like `'foo'` or unions of string literals.
 *
 * @example
 * isString()  // matches `string`, not `'a' | 'b'`
 */
export function isString(): TypeMatcher {
  return recordedTypeMatcher('isString', '@nielspeter/eess-ts', [])
}

/**
 * Matches bare `number` type.
 * Does NOT match number literal types like `42` or unions of number literals.
 */
export function isNumber(): TypeMatcher {
  return recordedTypeMatcher('isNumber', '@nielspeter/eess-ts', [])
}

/**
 * Matches bare `boolean` type.
 */
export function isBoolean(): TypeMatcher {
  return recordedTypeMatcher('isBoolean', '@nielspeter/eess-ts', [])
}

/**
 * Matches a union of string literals OR number literals.
 * Requires at least 2 union members (a single literal is not a "union of literals").
 *
 * Handles: `'a' | 'b'`, `1 | 2 | 3`, NOT `string`, NOT `'a' | string`.
 *
 * @example
 * isUnionOfLiterals()  // matches `'asc' | 'desc'`, not `string`
 */
export function isUnionOfLiterals(): TypeMatcher {
  return recordedTypeMatcher('isUnionOfLiterals', '@nielspeter/eess-ts', [])
}

/**
 * Matches a specific string literal type (e.g., `'created_at'`).
 * If no value is provided, matches ANY string literal type.
 *
 * @example
 * isStringLiteral()            // matches any string literal
 * isStringLiteral('created_at') // matches only 'created_at'
 */
export function isStringLiteral(_value?: string): TypeMatcher {
  return recordedTypeMatcher('isStringLiteral', '@nielspeter/eess-ts', nativePassed([_value]))
}

/**
 * Matches an array type where the element type satisfies the inner matcher.
 *
 * @example
 * arrayOf(isString())  // matches `string[]`
 * arrayOf(isUnionOfLiterals())  // matches `('a' | 'b')[]`
 */
export function arrayOf(_elementMatcher: TypeMatcher): TypeMatcher {
  return recordedTypeMatcher('arrayOf', '@nielspeter/eess-ts', nativePassed([_elementMatcher]))
}

/**
 * Matches when the type's text representation matches the given regex.
 * Escape hatch for types not covered by semantic matchers.
 *
 * Operates on the result of `type.getText()` which returns the type
 * as TypeScript would display it.
 *
 * @example
 * matching(/^Record</)  // matches Record<string, unknown>, etc.
 * matching(/Promise/)   // matches Promise<T> types
 */
export function matching(_regex: RegExp): TypeMatcher {
  return recordedTypeMatcher('matching', '@nielspeter/eess-ts', nativePassed([_regex]))
}

/**
 * Matches when the type text is exactly the given string.
 * Useful for matching specific type references.
 *
 * @example
 * exactly('SortColumn')  // matches the SortColumn type alias
 */
export function exactly(_typeText: string): TypeMatcher {
  return recordedTypeMatcher('exactly', '@nielspeter/eess-ts', nativePassed([_typeText]))
}
