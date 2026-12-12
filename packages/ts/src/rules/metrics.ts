export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * No callable member of the class — a method, constructor or accessor, or a property whose
 * value is a function — may exceed the given cyclomatic complexity (bug 0306).
 *
 * @example
 * ```ts
 * import { maxCyclomaticComplexity } from '@nielspeter/eess-ts/rules/metrics'
 *
 * classes(p).should().satisfy(maxCyclomaticComplexity(15)).check()
 * ```
 */
export function maxCyclomaticComplexity(_threshold: number): Condition<ClassDeclaration> {
  return recordedCondition(
    'maxCyclomaticComplexity',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * No class may exceed the given number of CODE lines — comments and blank
 * lines are not counted (bug 0170).
 *
 * @example
 * ```ts
 * import { maxClassLines } from '@nielspeter/eess-ts/rules/metrics'
 *
 * classes(p).should().satisfy(maxClassLines(300)).warn()
 * ```
 */
export function maxClassLines(_threshold: number): Condition<ClassDeclaration> {
  return recordedCondition(
    'maxClassLines',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * No callable member of the class — a method, constructor or accessor, or a property whose
 * value is a function — may exceed the given number of lines (bug 0306).
 *
 * @example
 * ```ts
 * import { maxMethodLines } from '@nielspeter/eess-ts/rules/metrics'
 *
 * classes(p).should().satisfy(maxMethodLines(50)).warn()
 * ```
 */
export function maxMethodLines(_threshold: number): Condition<ClassDeclaration> {
  return recordedCondition(
    'maxMethodLines',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * No class may have more than the given number of methods.
 *
 * Counts methods only (not constructors/getters/setters).
 *
 * @example
 * ```ts
 * import { maxMethods } from '@nielspeter/eess-ts/rules/metrics'
 *
 * classes(p).should().satisfy(maxMethods(15)).warn()
 * ```
 */
export function maxMethods(_threshold: number): Condition<ClassDeclaration> {
  return recordedCondition(
    'maxMethods',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

/**
 * No callable member of the class — a method, constructor or accessor, or a property whose
 * value is a function — may have more than the given number of parameters (bug 0306).
 *
 * @example
 * ```ts
 * import { maxParameters } from '@nielspeter/eess-ts/rules/metrics'
 *
 * classes(p).should().satisfy(maxParameters(4))
 *   .because('use an options object for >4 parameters')
 *   .check()
 * ```
 */
export function maxParameters(_threshold: number): Condition<ClassDeclaration> {
  return recordedCondition(
    'maxParameters',
    '@nielspeter/eess-ts/rules/metrics',
    nativePassed([_threshold]),
  )
}

// Re-export function-level metric conditions from the same sub-path
export {
  maxFunctionComplexity,
  maxFunctionLines,
  maxFunctionParameters,
} from './metrics-function.js'
