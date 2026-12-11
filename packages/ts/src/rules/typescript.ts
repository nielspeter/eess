export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import type { ClassDeclaration, SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * Class properties must not be typed as `any`.
 *
 * Detects both explicit `any` and untyped properties that resolve to `any`.
 * Use `unknown` with type narrowing instead.
 *
 * Uses custom `evaluate()` — inspects type resolution via `getType().getText()`,
 * not AST nodes. Not expressible via the `ExpressionMatcher` pattern used by
 * the other rules in this file.
 *
 * @example
 * classes(p).that().resideInFolder('** /src/** ')
 *   .should().satisfy(noAnyProperties())
 *   .because('any bypasses the type checker')
 *   .check()
 */
export function noAnyProperties(): Condition<ClassDeclaration> {
  return recordedCondition('noAnyProperties', '@nielspeter/eess-ts/rules/typescript', [])
}

// ─── Class variants ──────────────────────────────────────────────

/**
 * Class bodies must not contain `as` type assertions.
 * Allows `as const` (narrows types, doesn't widen).
 * Scans all the code the class runs, as `notContain()` on the class builder defines it.
 *
 * @example
 * classes(p).that().haveNameEndingWith('Service')
 *   .should().satisfy(noTypeAssertions())
 *   .check()
 */
export function noTypeAssertions(): Condition<ClassDeclaration> {
  return recordedCondition('noTypeAssertions', '@nielspeter/eess-ts/rules/typescript', [])
}

/**
 * Class bodies must not contain non-null assertions (`!`).
 * Handle null/undefined explicitly instead of asserting it away.
 * Scans all the code the class runs, as `notContain()` on the class builder defines it.
 *
 * @example
 * classes(p).that().resideInFolder('** /domain/** ')
 *   .should().satisfy(noNonNullAssertions())
 *   .check()
 */
export function noNonNullAssertions(): Condition<ClassDeclaration> {
  return recordedCondition('noNonNullAssertions', '@nielspeter/eess-ts/rules/typescript', [])
}

// ─── Function variants ───────────────────────────────────────────

/**
 * Function bodies must not contain `as` type assertions (allows `as const`).
 * Use type guards or explicit type annotations instead.
 *
 * @example
 * functions(p).that().resideInFolder('** /src/** ')
 *   .should().satisfy(functionNoTypeAssertions())
 *   .check()
 */
export function functionNoTypeAssertions(): Condition<ArchFunction> {
  return recordedCondition('functionNoTypeAssertions', '@nielspeter/eess-ts/rules/typescript', [])
}

/**
 * Function bodies must not contain non-null assertions (`!`).
 * Handle null/undefined explicitly instead of asserting it away.
 */
export function functionNoNonNullAssertions(): Condition<ArchFunction> {
  return recordedCondition(
    'functionNoNonNullAssertions',
    '@nielspeter/eess-ts/rules/typescript',
    [],
  )
}

// ─── Module variants ─────────────────────────────────────────────

/**
 * Source file must not contain any `as` type assertions (allows `as const`).
 * Broader than the function/class variants — catches top-level code,
 * class methods, functions, arrow functions, and any other expressions.
 *
 * @example
 * modules(p).that().resideInFolder('** /src/** ')
 *   .should().satisfy(moduleNoTypeAssertions())
 *   .check()
 */
export function moduleNoTypeAssertions(): Condition<SourceFile> {
  return recordedCondition('moduleNoTypeAssertions', '@nielspeter/eess-ts/rules/typescript', [])
}

/**
 * Source file must not contain any `!` non-null assertions.
 */
export function moduleNoNonNullAssertions(): Condition<SourceFile> {
  return recordedCondition('moduleNoNonNullAssertions', '@nielspeter/eess-ts/rules/typescript', [])
}
