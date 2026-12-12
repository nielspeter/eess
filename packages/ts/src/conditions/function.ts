import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'
import type { TypeMatcher } from '../helpers/type-matchers.js'

/**
 * The predicate set must be empty — no functions should match.
 *
 * If ANY functions exist after predicate filtering, each one
 * becomes a violation.
 *
 * @example
 * functions(project)
 *   .that().haveNameMatching(/^parse\w+Order$/)
 *   .should(notExist())
 *   .because('use shared parseOrder() utility instead')
 */
export function notExist(): Condition<ArchFunction> {
  return Object.freeze(recordedCondition('functionNotExist', '@nielspeter/eess-ts', []))
}

/**
 * Functions must be exported from their module.
 */
export function beExported(): Condition<ArchFunction> {
  return recordedCondition('functionBeExported', '@nielspeter/eess-ts', [])
}

/**
 * Functions must be async.
 */
export function beAsync(): Condition<ArchFunction> {
  return recordedCondition('functionBeAsync', '@nielspeter/eess-ts', [])
}

/**
 * Functions must have a name matching the given pattern.
 */
export function haveNameMatching(_pattern: RegExp): Condition<ArchFunction> {
  return recordedCondition(
    'functionHaveNameMatching',
    '@nielspeter/eess-ts',
    nativePassed([_pattern]),
  )
}

/**
 * Assert that at least one parameter of the function has a type matching
 * the given matcher.
 *
 * Passes when at least one parameter satisfies `matcher`.
 * Reports one violation per function that has no matching parameter.
 *
 * **Scope note:** This operates on the function's own parameter list only.
 * A set accessor is a function of its own, `Class.set x`, since bug 0315; the class-level
 * counterpart scans the whole class at once.
 */
export function acceptParameterOfType(_matcher: TypeMatcher): Condition<ArchFunction> {
  return recordedCondition(
    'functionAcceptParameterOfType',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Assert that NO parameter of the function has a type matching the given
 * matcher.
 *
 * Reports one violation **per parameter** whose type satisfies `matcher`,
 * with actionable messages including the parameter name and type.
 *
 * **Scope note:** This operates on the function's own parameter list only.
 * A set accessor is a function of its own, `Class.set x`, since bug 0315; the class-level
 * counterpart scans the whole class at once.
 */
export function notAcceptParameterOfType(_matcher: TypeMatcher): Condition<ArchFunction> {
  return recordedCondition(
    'functionNotAcceptParameterOfType',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Functions must have a return type that satisfies the given TypeMatcher.
 *
 * Unlike the `haveReturnType` predicate (which filters with RegExp),
 * this is a condition (assertion in `.should()`) that uses TypeMatcher
 * for composability with `isString()`, `matching()`, `not()`, `exactly()`, etc.
 *
 * @example
 * functions(project)
 *   .that().haveNameMatching(/^list/)
 *   .should().haveReturnTypeMatching(matching(/Collection/))
 *   .check()
 */
export function haveReturnTypeMatching(_matcher: TypeMatcher): Condition<ArchFunction> {
  return recordedCondition(
    'functionHaveReturnTypeMatching',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

/**
 * Functions must reside in a file matching the glob: the condition `functions().should()
 * .resideInFile(glob)` holds (finding 5941). Its words and its declared glob are its generic element
 * twin's (`conditionResideInFile` in `structural.ts`: `reside in file matching '…'`, a `file-path`
 * site), so the engine reads it by that twin's recipe.
 */
export function resideInFile(_glob: string): Condition<ArchFunction> {
  return recordedCondition('conditionResideInFile', '@nielspeter/eess-ts', nativePassed([_glob]))
}

/**
 * Functions must reside in a folder matching the glob: the condition `functions().should()
 * .resideInFolder(glob)` holds (finding 5941), read by its generic element twin's recipe
 * (`conditionResideInFolder`: `reside in folder matching '…'`, a `parent-dir` site).
 */
export function resideInFolder(_glob: string): Condition<ArchFunction> {
  return recordedCondition('conditionResideInFolder', '@nielspeter/eess-ts', nativePassed([_glob]))
}
