export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * Class name must match a regex pattern.
 *
 * This is the condition version of the `haveNameMatching` predicate.
 * Use when you want to assert naming, not filter by it.
 *
 * @example
 * classes(p).that().resideInFolder('** /controllers/** ')
 *   .should().satisfy(mustMatchName(/Controller$/))
 *   .check()
 */
export function mustMatchName(_pattern: RegExp): Condition<ClassDeclaration> {
  return recordedCondition(
    'mustMatchName',
    '@nielspeter/eess-ts/rules/naming',
    nativePassed([_pattern]),
  )
}

/**
 * Class must not have a specific suffix (anti-pattern detection).
 *
 * @example
 * classes(p).that().resideInFolder('** /domain/** ')
 *   .should().satisfy(mustNotEndWith('Entity'))
 *   .check()
 */
export function mustNotEndWith(_suffix: string): Condition<ClassDeclaration> {
  return recordedCondition(
    'mustNotEndWith',
    '@nielspeter/eess-ts/rules/naming',
    nativePassed([_suffix]),
  )
}
