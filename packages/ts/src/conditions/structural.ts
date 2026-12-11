import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Node } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * Elements must reside in a file matching the glob pattern.
 *
 * The glob reads the file by its names, as the `resideInFile` predicate does.
 *
 * @example
 * // Assert all matched elements are in repository files
 * .should(resideInFile('** /repositories/*.ts'))
 */
export function resideInFile<T extends Node>(_glob: string): Condition<T> {
  return recordedCondition('conditionResideInFile', '@nielspeter/eess-ts', nativePassed([_glob]))
}

/**
 * Elements must reside in a folder matching the glob pattern.
 *
 * Matches against the directory portion of the file path (everything
 * before the last path separator).
 *
 * @example
 * // Assert all matched elements are in the services folder
 * .should(resideInFolder('** /services'))
 */
export function resideInFolder<T extends Node>(_glob: string): Condition<T> {
  return recordedCondition('conditionResideInFolder', '@nielspeter/eess-ts', nativePassed([_glob]))
}

/**
 * Elements must have a name matching the regex pattern.
 *
 * @example
 * // Assert all matched elements follow the naming convention
 * .should(haveNameMatching(/Service$/))
 */
export function haveNameMatching<T extends Node>(_regex: RegExp): Condition<T> {
  return recordedCondition(
    'conditionHaveNameMatching',
    '@nielspeter/eess-ts',
    nativePassed([_regex]),
  )
}

/**
 * Elements must be exported from their module.
 *
 * Checks for the `export` keyword on the node. For variable declarations,
 * checks the parent variable statement.
 *
 * @example
 * // Assert all matched services are exported
 * .should(beExported())
 */
export function beExported<T extends Node>(): Condition<T> {
  return recordedCondition('beExported', '@nielspeter/eess-ts', [])
}

/**
 * The predicate set must be empty — no elements should match.
 *
 * This is a set-level condition, not an element-level condition.
 * If ANY elements exist after predicate filtering, each one becomes
 * a violation with the message "X should not exist".
 *
 * @example
 * // Assert no parse*Order functions exist
 * functions(project)
 *   .that(haveNameMatching(/^parse\w+Order$/))
 *   .should(notExist())
 *   .because('use shared parseOrder() utility instead')
 */
export function notExist<T extends Node>(): Condition<T> {
  return Object.freeze(recordedCondition('notExist', '@nielspeter/eess-ts', []))
}
