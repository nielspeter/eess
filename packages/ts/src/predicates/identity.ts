import { refusedAsJavaScriptRefuses } from '../string-pattern.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { recordedPredicate } from '../core/recorded.js'
import type { SourceFile } from 'ts-morph'
import type { Predicate } from '@nielspeter/eess'

/** Types that have a name — ClassDeclaration, FunctionDeclaration, InterfaceDeclaration, etc. */
export interface Named {
  getName(): string | undefined
}

/** Types that have a source file — any ts-morph Node. */
export interface Located {
  getSourceFile(): SourceFile
}

/** Types that can be exported — ClassDeclaration, FunctionDeclaration, InterfaceDeclaration, etc. */
export interface Exportable {
  isExported(): boolean
}

// --- Name predicates ---

/**
 * Matches elements whose name matches the given pattern.
 * - RegExp: tested against the name directly
 * - string: converted to RegExp (e.g. 'Service$' becomes /Service$/)
 */
export function haveNameMatching<T extends Named>(_pattern: RegExp | string): Predicate<T> {
  refusedAsJavaScriptRefuses(_pattern)
  return recordedPredicate('haveNameMatching', '@nielspeter/eess-ts', nativePassed([_pattern]))
}

/**
 * Matches elements whose name starts with the given prefix.
 */
export function haveNameStartingWith<T extends Named>(_prefix: string): Predicate<T> {
  return recordedPredicate('haveNameStartingWith', '@nielspeter/eess-ts', nativePassed([_prefix]))
}

/**
 * Matches elements whose name ends with the given suffix.
 */
export function haveNameEndingWith<T extends Named>(_suffix: string): Predicate<T> {
  return recordedPredicate('haveNameEndingWith', '@nielspeter/eess-ts', nativePassed([_suffix]))
}

// --- File & Folder predicates ---

/**
 * Matches elements that reside in a file matching the given glob.
 * The glob reads the file by its names from the project root (bug 0339) and, for a
 * `'**\/'`-led glob, from the repository root and each root's own folder (bug 0348);
 * by its absolute path only outside those roots, or for an absolute glob. A `!` negates
 * over all the names. See "How a path glob is matched" in `docs/core-concepts.md`.
 *
 * @example
 * resideInFile('** /routes.ts')   // matches /abs/path/src/routes.ts
 * resideInFile('** /src/*.ts')    // matches any .ts file directly in src/
 */
export function resideInFile<T extends Located>(_glob: string): Predicate<T> {
  return recordedPredicate('resideInFile', '@nielspeter/eess-ts', nativePassed([_glob]))
}

/**
 * Matches elements that reside in a folder matching the given glob.
 * The glob reads the file's folder by its names, as `resideInFile` reads the file.
 *
 * @example
 * resideInFolder('** /routes/**')   // matches files anywhere under a routes/ folder
 * resideInFolder('** /src/services/**')
 */
export function resideInFolder<T extends Located>(_glob: string): Predicate<T> {
  return recordedPredicate('resideInFolder', '@nielspeter/eess-ts', nativePassed([_glob]))
}

/**
 * Matches modules whose file path matches the given glob.
 *
 * Similar to resideInFile but semantically clearer for modules —
 * "modules that have path matching" vs "elements that reside in file".
 *
 * Lives here, beside `resideInFile`/`resideInFolder`, rather than in
 * `predicates/module.ts`: it is an **identity** predicate, and identity
 * predicates are legitimately single-glob — you match one location pattern,
 * not a blacklist. The `api/no-single-glob-predicates` dogfood rule bans
 * single-glob predicates in `module.ts` precisely because a module predicate
 * like `importFrom`/`notImportFrom` must be variadic, and it carved out
 * identity predicates by name in a comment. Moving the function makes that
 * carve-out the rule's own scope instead of a comment beside it — exclusion by
 * construction (ADR-009 rule 3). No public API change: `src/index.ts`
 * re-exports it under the same name, and there is no `./predicates` subpath.
 *
 * @example
 * modules(p).that().havePathMatching('** /services/*.ts')
 */
export function havePathMatching(_glob: string): Predicate<SourceFile> {
  return recordedPredicate('havePathMatching', '@nielspeter/eess-ts', nativePassed([_glob]))
}

// --- Export predicates ---

/**
 * Matches elements that are exported from their module.
 */
export function areExported<T extends Exportable>(): Predicate<T> {
  return recordedPredicate('areExported', '@nielspeter/eess-ts', [])
}

/**
 * Matches elements that are NOT exported from their module.
 */
export function areNotExported<T extends Exportable>(): Predicate<T> {
  return recordedPredicate('areNotExported', '@nielspeter/eess-ts', [])
}
