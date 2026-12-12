import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { ArchConfigError } from '@nielspeter/eess'
import type { SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * Module must NOT have a default export.
 *
 * @example
 * modules(p).that().resideInFolder('** /src/** ')
 *   .should().notHaveDefaultExport()
 *   .check()
 */
export function notHaveDefaultExport(): Condition<SourceFile> {
  return recordedCondition('notHaveDefaultExport', '@nielspeter/eess-ts', [])
}

/**
 * Module must have a default export.
 *
 * @example
 * modules(p).that().resideInFolder('** /pages/** ')
 *   .should().haveDefaultExport()
 *   .check()
 */
export function haveDefaultExport(): Condition<SourceFile> {
  return recordedCondition('haveDefaultExport', '@nielspeter/eess-ts', [])
}

/**
 * Module must have at most `max` named exports.
 *
 * Counts distinct export names (not declarations — a re-export counts as one).
 * Default exports are not counted.
 *
 * @example
 * modules(p).that().resideInFolder('** /domain/** ')
 *   .should().haveMaxExports(1)
 *   .check()
 */
export function haveMaxExports(_max: number): Condition<SourceFile> {
  if (!Number.isInteger(_max) || _max < 0)
    throw new ArchConfigError(
      'haveMaxExports',
      `haveMaxExports: max must be a non-negative integer, got ${String(_max)}`,
    )
  return recordedCondition('haveMaxExports', '@nielspeter/eess-ts', nativePassed([_max]))
}
