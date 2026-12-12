import { recordedPredicate } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { ClassDeclaration } from 'ts-morph'
import type { Predicate } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * Predicate: class has a method (or constructor/getter/setter) with
 * cyclomatic complexity above threshold.
 */
export function haveCyclomaticComplexity(_opts: {
  greaterThan: number
}): Predicate<ClassDeclaration> {
  return recordedPredicate('haveCyclomaticComplexity', '@nielspeter/eess-ts', nativePassed([_opts]))
}

/**
 * Predicate: function has cyclomatic complexity above threshold.
 * Uses ArchFunction.getBody() — works for all function kinds.
 */
export function haveComplexity(_opts: { greaterThan: number }): Predicate<ArchFunction> {
  return recordedPredicate('haveComplexity', '@nielspeter/eess-ts', nativePassed([_opts]))
}

/**
 * Predicate: class has more than N lines of code — comments and blank lines
 * excluded (bug 0170).
 */
export function haveMoreLinesThan(_threshold: number): Predicate<ClassDeclaration> {
  return recordedPredicate('haveMoreLinesThan', '@nielspeter/eess-ts', nativePassed([_threshold]))
}

/**
 * Predicate: function has more than N lines of code — comments and blank lines
 * excluded (bug 0170).
 */
export function haveMoreFunctionLinesThan(_threshold: number): Predicate<ArchFunction> {
  return recordedPredicate(
    'haveMoreFunctionLinesThan',
    '@nielspeter/eess-ts',
    nativePassed([_threshold]),
  )
}

/**
 * Predicate: class has more than N methods.
 */
export function haveMoreMethodsThan(_threshold: number): Predicate<ClassDeclaration> {
  return recordedPredicate('haveMoreMethodsThan', '@nielspeter/eess-ts', nativePassed([_threshold]))
}
