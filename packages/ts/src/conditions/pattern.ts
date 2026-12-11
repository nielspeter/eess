import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { ArchPattern } from '../helpers/pattern.js'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * Condition: functions must return a type matching the pattern's returnShape.
 *
 * For each property in `pattern.returnShape`:
 * 1. The return type must have a property with that name.
 * 2. The property's type must satisfy the constraint.
 *
 * @example
 * ```ts
 * functions(p)
 *   .that().resideInFolder('src/routes/**')
 *   .should().followPattern(paginatedCollection)
 *   .check()
 * ```
 */
export function followPattern(_pattern: ArchPattern): Condition<ArchFunction> {
  return recordedCondition('followPattern', '@nielspeter/eess-ts', nativePassed([_pattern]))
}
