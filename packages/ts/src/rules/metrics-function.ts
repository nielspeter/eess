import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ArchFunction } from '../models/arch-function.js'
import type { Condition } from '@nielspeter/eess'

/**
 * Function must not exceed the given cyclomatic complexity.
 *
 * Uses fn.getBody() which returns the body Node for all function
 * kinds (declarations, arrow functions, methods).
 *
 * @example
 * ```ts
 * import { maxFunctionComplexity } from '@nielspeter/eess-ts/rules/metrics'
 *
 * functions(p).that().resideInFolder('src/**')
 *   .should().satisfy(maxFunctionComplexity(15))
 *   .check()
 * ```
 */
export function maxFunctionComplexity(_threshold: number): Condition<ArchFunction> {
  return recordedCondition(
    'maxFunctionComplexity',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * Function must not exceed the given number of CODE lines — comments and blank
 * lines are not counted (bug 0170).
 *
 * @example
 * ```ts
 * import { maxFunctionLines } from '@nielspeter/eess-ts/rules/metrics'
 *
 * functions(p).should().satisfy(maxFunctionLines(40)).warn()
 * ```
 */
export function maxFunctionLines(_threshold: number): Condition<ArchFunction> {
  return recordedCondition(
    'maxFunctionLines',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * Function must not have more than the given number of parameters.
 *
 * Uses fn.getParameters() from the ArchFunction interface.
 *
 * @example
 * ```ts
 * import { maxFunctionParameters } from '@nielspeter/eess-ts/rules/metrics'
 *
 * functions(p).that().areExported()
 *   .should().satisfy(maxFunctionParameters(4))
 *   .check()
 * ```
 */
export function maxFunctionParameters(_threshold: number): Condition<ArchFunction> {
  return recordedCondition(
    'maxFunctionParameters',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}
