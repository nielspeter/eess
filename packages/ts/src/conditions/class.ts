import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { TypeMatcher } from '../helpers/type-matchers.js'

/**
 * Assert that classes extend the named base class, directly or through intermediate classes
 * (bug 0295, ADR-017) — at each level written as its name, or through an aliased import, a
 * namespace member or a mixin call.
 */
export function shouldExtend(_className: string): Condition<ClassDeclaration> {
  return recordedCondition('shouldExtend', '@nielspeter/eess-ts', nativePassed([_className]))
}

/**
 * Assert that classes implement the named interface — in their own `implements` clause, an
 * ancestor class's, or through an interface that extends it (bug 0295, ADR-017) — at each level
 * as written, or through an aliased import.
 */
export function shouldImplement(_interfaceName: string): Condition<ClassDeclaration> {
  return recordedCondition('shouldImplement', '@nielspeter/eess-ts', nativePassed([_interfaceName]))
}

/**
 * Assert that classes have a method with the given name.
 */
export function shouldHaveMethodNamed(_name: string): Condition<ClassDeclaration> {
  return recordedCondition('shouldHaveMethodNamed', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Assert that classes do NOT have any methods matching the regex.
 */
export function shouldNotHaveMethodMatching(_regex: RegExp): Condition<ClassDeclaration> {
  return recordedCondition(
    'shouldNotHaveMethodMatching',
    '@nielspeter/eess-ts',
    nativePassed([_regex]),
  )
}

/**
 * Assert that at least one parameter across the class's constructors,
 * methods, and set accessors has a type matching the given matcher.
 *
 * Passes when at least one parameter satisfies `matcher`.
 * Reports one violation per class that has no matching parameter.
 *
 * **Scope note:** This scans constructors, methods, AND set accessors.
 * The function-level counterpart (`functions(p).should().acceptParameterOfType(...)`)
 * reads a set accessor as its own function, `Class.set x` (bug 0315).
 */
export function acceptParameterOfType(_matcher: TypeMatcher): Condition<ClassDeclaration> {
  return recordedCondition(
    'classAcceptParameterOfType',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}

export function notAcceptParameterOfType(_matcher: TypeMatcher): Condition<ClassDeclaration> {
  return recordedCondition(
    'classNotAcceptParameterOfType',
    '@nielspeter/eess-ts',
    nativePassed([_matcher]),
  )
}
