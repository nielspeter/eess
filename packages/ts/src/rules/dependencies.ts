export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import type { SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

/**
 * Module must only import from allowed paths.
 *
 * Convenience wrapper around the onlyImportFrom condition.
 *
 * @example
 * modules(p).that().resideInFolder('** /domain/** ')
 *   .should().satisfy(onlyDependOn('** /domain/** ', '** /shared/** '))
 *   .check()
 */
export function onlyDependOn(..._globs: string[]): Condition<SourceFile> {
  return recordedCondition('onlyDependOn', '@nielspeter/eess-ts/rules/dependencies', _globs)
}

/**
 * Module must not import from forbidden paths.
 *
 * @example
 * modules(p).that().resideInFolder('** /domain/** ')
 *   .should().satisfy(mustNotDependOn('** /infrastructure/** '))
 *   .check()
 */
export function mustNotDependOn(..._globs: string[]): Condition<SourceFile> {
  return recordedCondition('mustNotDependOn', '@nielspeter/eess-ts/rules/dependencies', _globs)
}

/**
 * Imports from specific paths must be type-only.
 *
 * @example
 * modules(p).that().resideInFolder('** /services/** ')
 *   .should().satisfy(typeOnlyFrom('** /domain/** '))
 *   .check()
 */
export function typeOnlyFrom(..._globs: string[]): Condition<SourceFile> {
  return recordedCondition('typeOnlyFrom', '@nielspeter/eess-ts/rules/dependencies', _globs)
}
