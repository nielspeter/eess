export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * Function body must contain at least one call matching the pattern.
 * Use to enforce that a layer actually delegates to its dependency.
 */
export function mustCall(_pattern: RegExp): Condition<ArchFunction> {
  return recordedCondition('mustCall', '@nielspeter/eess-ts', nativePassed([_pattern]))
}

export function classMustCall(_pattern: RegExp): Condition<ClassDeclaration> {
  return recordedCondition('classMustCall', '@nielspeter/eess-ts', nativePassed([_pattern]))
}
