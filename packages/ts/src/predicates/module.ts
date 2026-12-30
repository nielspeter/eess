import { recordedPredicate } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { SourceFile } from 'ts-morph'
import type { Predicate } from '@nielspeter/eess'
import type { ImportOptions } from '../core/import-options.js'

/**
 * Matches modules that import from a path matching any of the given globs.
 *
 * Each import contributes the path it leads to, by the names a path glob reads, **and**,
 * when the specifier is non-relative, the specifier as written; a glob matches the
 * import if it matches any, and a `!` negates over all. So a bare package name works
 * whether or not the package is installed. See `importCandidates` for why.
 *
 * @example
 * modules(p).that().importFrom('** /infrastructure/**')
 * modules(p).that().importFrom('fastify', 'knex', 'bullmq')
 */
export function importFrom(globs: string[], options: ImportOptions): Predicate<SourceFile>
export function importFrom(...globs: string[]): Predicate<SourceFile>
export function importFrom(..._args: [string[], ImportOptions] | string[]): Predicate<SourceFile> {
  return recordedPredicate('importFrom', '@nielspeter/eess-ts', _args)
}

/**
 * Matches modules that do NOT import from any path matching the given globs.
 *
 * @example
 * modules(p).that().notImportFrom('** /legacy/**')
 * modules(p).that().notImportFrom('fastify', 'knex', 'bullmq')
 */
export function notImportFrom(globs: string[], options: ImportOptions): Predicate<SourceFile>
export function notImportFrom(...globs: string[]): Predicate<SourceFile>
export function notImportFrom(
  ..._args: [string[], ImportOptions] | string[]
): Predicate<SourceFile> {
  return recordedPredicate('predicateNotImportFrom', '@nielspeter/eess-ts', _args)
}

/**
 * Matches modules that export a symbol with the given name.
 *
 * Checks the module's exported declarations for a matching name.
 *
 * @example
 * modules(p).that().exportSymbolNamed('default')
 */
export function exportSymbolNamed(_name: string): Predicate<SourceFile> {
  return recordedPredicate('exportSymbolNamed', '@nielspeter/eess-ts', nativePassed([_name]))
}
