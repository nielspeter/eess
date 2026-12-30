import { recordedCondition } from '../core/recorded.js'
import type { SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

export type { ImportOptions } from '../core/import-options.js'
import type { ImportOptions } from '../core/import-options.js'

/**
 * Every import in the module must match at least one of the globs — against the
 * path it leads to or, for a non-relative specifier, the specifier as written.
 * A stylesheet or an image has a path too: `./a.css` leads to `src/ui/a.css`.
 * Imports that match no glob produce violations.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('** /domain/** ')
 *   .should().onlyImportFrom('** /domain/** ', '** /shared/** ')
 *   .check()
 */
export function onlyImportFrom(globs: string[], options: ImportOptions): Condition<SourceFile>
export function onlyImportFrom(...globs: string[]): Condition<SourceFile>
export function onlyImportFrom(
  ..._args: [string[], ImportOptions] | string[]
): Condition<SourceFile> {
  return recordedCondition('onlyImportFrom', '@nielspeter/eess-ts', _args)
}

/**
 * No import in the module may match any of the globs — against the path it
 * leads to or, for a non-relative specifier, the specifier as written. A
 * stylesheet or an image has a path too: `'**\/*.css'` finds `./a.css`.
 * Imports that match a glob produce violations.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('** /features/** ')
 *   .should().notImportFrom('** /legacy/** ')
 *   .check()
 */
export function notImportFrom(globs: string[], options: ImportOptions): Condition<SourceFile>
export function notImportFrom(...globs: string[]): Condition<SourceFile>
export function notImportFrom(
  ..._args: [string[], ImportOptions] | string[]
): Condition<SourceFile> {
  return recordedCondition('conditionNotImportFrom', '@nielspeter/eess-ts', _args)
}

/**
 * Module must import from at least one path matching a glob.
 * Completes the import-condition family: onlyImportFrom (all),
 * notImportFrom (none), dependOn (at least one).
 *
 * **Sees every kind of module edge**, not just static imports: `import`,
 * `export … from`, `import()` and `type X = import('…').Y`. (CJS `require` is
 * classified and deliberately not enforced — see `DEPENDENCY_KINDS`.)
 *
 * **What counts as a dependency differs per kind, and the asymmetry is
 * deliberate.** This is the only condition in the library where it does:
 *
 * | edge                              | satisfies `dependOn`?              |
 * | --------------------------------- | ---------------------------------- |
 * | `import { x } from '…'`           | yes                                |
 * | `import type { X } from '…'`      | **yes** — unchanged; opt out with `{ ignoreTypeImports: true }` |
 * | `export { x } from '…'`           | yes                                |
 * | `export type { X } from '…'`      | **no** — erased, so nothing loads  |
 * | `await import('…')`               | yes                                |
 * | `type X = import('…').Y`          | **no** — erased                    |
 *
 * For `kind === 'import'` the behaviour is exactly what it was before v0.28.0:
 * an `import type` of the target satisfies the rule, and `{ ignoreTypeImports:
 * true }` is the shipped opt-in that makes it fail. Requiring runtime there
 * would be a green→red change to a contract that already has an opt-out.
 *
 * For the other kinds it requires **runtime**, because the alternative creates a
 * new false green: `export type { SecurityConfig } from './security.js'` would
 * satisfy `dependOn('**\/security/**')` while the server installs nothing — and
 * on the baseline side that reads as "the violation was fixed".
 *
 * **This is a red→green reversal from v0.27.0.** Before v0.28.0 a runtime
 * re-export or dynamic import left this condition *unsatisfied*, so rules that
 * failed may now pass. That is the fix, not a regression: the dependency was
 * always there and the condition could not see it.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('** /services/** ')
 *   .should().satisfy(dependOn('** /logging/** '))
 *   .check()
 */
export function dependOn(globs: string[], options: ImportOptions): Condition<SourceFile>
export function dependOn(...globs: string[]): Condition<SourceFile>
export function dependOn(..._args: [string[], ImportOptions] | string[]): Condition<SourceFile> {
  return recordedCondition('dependOn', '@nielspeter/eess-ts', _args)
}

/**
 * No import in the module may use an aliased named specifier (`import { x as y }`).
 * Each aliased specifier produces a violation.
 * Does not flag namespace imports (`import * as Foo`) — only named specifier aliases.
 *
 * To scope the check to specific import sources, filter with
 * `.that().importFrom(...)` predicates.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('** /src/** ')
 *   .should().notHaveAliasedImports()
 *   .because('aliases hide API design problems')
 *   .check()
 */
export function notHaveAliasedImports(): Condition<SourceFile> {
  return recordedCondition('notHaveAliasedImports', '@nielspeter/eess-ts', [])
}

/**
 * Imports from paths matching the given globs must use `import type`, not `import`.
 * Non-matching imports are ignored. Matching imports that are not type-only produce violations.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('** /api/** ')
 *   .should().onlyHaveTypeImportsFrom('** /domain/entities/** ')
 *   .check()
 */
export function onlyHaveTypeImportsFrom(..._globs: string[]): Condition<SourceFile> {
  return recordedCondition('onlyHaveTypeImportsFrom', '@nielspeter/eess-ts', _globs)
}
