import { refusedAsJavaScriptRefuses } from '../string-pattern.js'
import { notJudgedByTheEngine } from '../core/native-hooks.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeSteps } from '@nielspeter/eess/internal'
import type { SourceFile } from 'ts-morph'
import { RuleBuilder } from '../core/rule-builder.js'
import type { ArchProject } from '../core/project.js'
import type { ImportOptions } from '../core/import-options.js'
import type { ExpectMissingOptions } from '../core/expect-missing.js'
import type { ExpressionMatcher } from '../helpers/matchers.js'
import type { ModuleBodyOptions } from '../helpers/body-traversal.js'
import {
  resideInFile as resideInFileCondition,
  resideInFolder as resideInFolderCondition,
  notExist,
} from '../conditions/structural.js'
import {
  resideInFile as resideInFilePredicate,
  resideInFolder as resideInFolderPredicate,
  havePathMatching as havePathMatchingPredicate,
} from '../predicates/identity.js'
import {
  importFrom as importFromPredicate,
  notImportFrom as notImportFromPredicate,
  exportSymbolNamed as exportSymbolNamedPredicate,
} from '../predicates/module.js'
import {
  notImportFrom as notImportFromCondition,
  onlyImportFrom as onlyImportFromCondition,
  notHaveAliasedImports as notHaveAliasedImportsCondition,
  onlyHaveTypeImportsFrom as onlyHaveTypeImportsFromCondition,
} from '../conditions/dependency.js'
import {
  moduleContain,
  moduleNotContain,
  moduleUseInsteadOf,
} from '../conditions/body-analysis-module.js'
import {
  notHaveDefaultExport as notHaveDefaultExportCondition,
  haveDefaultExport as haveDefaultExportCondition,
  haveMaxExports as haveMaxExportsCondition,
} from '../conditions/exports.js'
import {
  onlyBeImportedVia as onlyBeImportedViaCondition,
  beImported as beImportedCondition,
  haveNoUnusedExports as haveNoUnusedExportsCondition,
} from '../conditions/reverse-dependency.js'

/**
 * Rule builder for module-level (SourceFile) architecture rules.
 *
 * Each .ts file in the project is treated as a module. Predicates filter
 * which modules to check, conditions assert constraints on their imports.
 *
 * @example
 * modules(project)
 *   .that().resideInFolder('** /domain/** ')
 *   .should().onlyImportFrom('** /domain/** ', '** /shared/** ')
 *   .because('domain must not depend on infrastructure')
 *   .check()
 */
export class ModuleRuleBuilder extends RuleBuilder<SourceFile> {
  protected getElements(): SourceFile[] {
    return notJudgedByTheEngine('ModuleRuleBuilder.getElements()')
  }

  // --- Identity predicates (from predicates/identity.ts) ---

  /**
   * Filter modules whose file name matches the given regex.
   * The regex is tested against the base file name (e.g., "user-service.ts").
   */
  haveNameMatching(pattern: RegExp | string): this {
    refusedAsJavaScriptRefuses(pattern)
    const regex = typeof pattern === 'string' ? new RegExp(pattern) : pattern
    return this.addPredicate({
      description: `have name matching ${String(regex)}`,
      test: (sf) => regex.test(sf.getBaseName()),
    })
  }

  /**
   * After `.that()`: filter modules that reside in a file matching the given glob.
   * After `.should()`: assert modules reside in a file matching the given glob.
   * Matched against the file's names from its roots, as the `resideInFile` predicate is.
   */
  resideInFile(glob: string): this {
    return this.dualUse(
      resideInFileCondition<SourceFile>(glob),
      resideInFilePredicate<SourceFile>(glob),
    )
  }

  /**
   * After `.that()`: filter modules that reside in a folder matching the given glob.
   * After `.should()`: assert modules reside in a folder matching the given glob.
   * Matched against the folder's names from its roots, as the `resideInFolder` predicate is.
   */
  resideInFolder(glob: string): this {
    return this.dualUse(
      resideInFolderCondition<SourceFile>(glob),
      resideInFolderPredicate<SourceFile>(glob),
    )
  }

  // --- Module-specific predicates (from predicates/module.ts) ---

  /**
   * Filter modules that import from a path matching any of the given globs.
   * Pass `{ ignoreTypeImports: true }` to exclude type-only imports.
   */
  importFrom(...globs: string[]): this {
    return this.addPredicate(importFromPredicate(...globs))
  }

  /**
   * Filter modules that import from a path matching any of the given globs,
   * with options to control type-import handling.
   */
  importFromWithOptions(globs: string[], options: ImportOptions): this {
    return this.addPredicate(importFromPredicate(globs, options))
  }

  /**
   * After `.that()`: filter modules that do NOT import from matching globs.
   * After `.should()`: assert that no import resolves to a matching glob.
   */
  notImportFrom(...globs: string[]): this {
    return this.dualUse(notImportFromCondition(...globs), notImportFromPredicate(...globs))
  }

  /**
   * After `.that()`: filter modules that do NOT import from matching globs.
   * After `.should()`: assert that no import resolves to a matching glob.
   * With options to control type-import handling.
   */
  notImportFromWithOptions(globs: string[], options: ImportOptions): this {
    return this.dualUse(
      notImportFromCondition(globs, options),
      notImportFromPredicate(globs, options),
    )
  }

  /**
   * Filter modules that export a symbol with the given name.
   */
  exportSymbolNamed(name: string): this {
    return this.addPredicate(exportSymbolNamedPredicate(name))
  }

  /**
   * Filter modules whose file path matches the given glob.
   */
  havePathMatching(glob: string): this {
    return this.addPredicate(havePathMatchingPredicate(glob))
  }

  // --- Dependency conditions (from conditions/dependency.ts) ---

  /**
   * Every import must resolve to a path matching at least one of the globs.
   * Pass `{ ignoreTypeImports: true }` to exclude type-only imports.
   */
  onlyImportFrom(...globs: string[]): this {
    return this.addCondition(onlyImportFromCondition(...globs))
  }

  /**
   * Every import must resolve to a path matching at least one of the globs,
   * with options to control type-import handling.
   */
  onlyImportFromWithOptions(globs: string[], options: ImportOptions): this {
    return this.addCondition(onlyImportFromCondition(globs, options))
  }

  /**
   * No import may use an aliased specifier (`import { x as y }`).
   */
  notHaveAliasedImports(): this {
    return this.addCondition(notHaveAliasedImportsCondition())
  }

  /**
   * Imports from matching paths must use `import type`.
   */
  onlyHaveTypeImportsFrom(...globs: string[]): this {
    return this.addCondition(onlyHaveTypeImportsFromCondition(...globs))
  }

  /**
   * The filtered module set must be empty.
   */
  notExist(): this {
    return this.addCondition(notExist<SourceFile>())
  }

  // --- Body analysis conditions (plan 0041 phase 2) ---

  /**
   * Assert that the module contains at least one match for the matcher.
   * Default: searches the entire file including class/function bodies.
   * With `{ scopeToModule: true }`: only searches top-level module-scope code.
   */
  contain(matcher: ExpressionMatcher, options?: ModuleBodyOptions): this {
    return this.addCondition(moduleContain(matcher, options))
  }

  /**
   * Assert that the module does NOT contain any match for the matcher.
   * Default: searches the entire file including class/function bodies.
   * With `{ scopeToModule: true }`: only searches top-level module-scope code.
   */
  notContain(matcher: ExpressionMatcher, options?: ModuleBodyOptions): this {
    return this.addCondition(moduleNotContain(matcher, options))
  }

  /**
   * Assert: module must NOT contain 'bad' AND must contain 'good'.
   */
  useInsteadOf(bad: ExpressionMatcher, good: ExpressionMatcher, options?: ModuleBodyOptions): this {
    return this.addCondition(moduleUseInsteadOf(bad, good, options))
  }

  // --- Export conditions (plan 0041 phase 3) ---

  /**
   * Assert that matched modules do NOT have a default export.
   */
  notHaveDefaultExport(): this {
    return this.addCondition(notHaveDefaultExportCondition())
  }

  /**
   * Assert that matched modules have a default export.
   */
  haveDefaultExport(): this {
    return this.addCondition(haveDefaultExportCondition())
  }

  /**
   * Assert that matched modules have at most `max` named exports.
   * Default exports are not counted.
   */
  haveMaxExports(max: number): this {
    return this.addCondition(haveMaxExportsCondition(max))
  }

  // --- Reverse dependency conditions (plan 0041 phase 4) ---

  /**
   * Assert that every file importing this module matches at least one glob.
   * Enforces barrel/facade patterns. Modules with zero importers pass vacuously.
   */
  onlyBeImportedVia(...globs: string[]): this {
    return this.addCondition(onlyBeImportedViaCondition(...globs))
  }

  /**
   * Assert that at least one other module in the project imports this module.
   * Detects dead/orphaned files. Use `.excluding()` to skip entry points.
   */
  beImported(): this {
    return this.addCondition(beImportedCondition())
  }

  /**
   * Assert that every named export is referenced by at least one other file.
   * Detects unused exports. More expensive than file-level checks — scope
   * with `.that().resideInFolder()` to limit the search space.
   */
  haveNoUnusedExports(): this {
    return this.addCondition(haveNoUnusedExportsCondition())
  }

  // --- What is forbidden and is not there (plan 1248) ---

  /**
   * Declare that what the rule forbids is not there: not yet, or no longer. Each argument is a glob of
   * `notImportFrom()` or `onlyHaveTypeImportsFrom()`, by its exact text. The name of a package is refused: a ban on one
   * is never held to be dead.
   *
   * It turns nothing off: an import of it is found, declared or not. The declaration itself fails the rule, and
   * nothing lowers that:
   *
   * - where the rule names no such glob;
   * - where it has expired: a file that the project reads meets the glob, or an import does, or the glob names a folder
   *   that is there and nothing in it (`src/inf*`);
   * - where a name one slip away is there, for the glob may be misspelt: `src/infar/**` beside `src/infra`. If the
   *   glob is right as it is, `not` says so.
   *
   * @example
   * modules(p).should().notImportFrom('src/legacy/**').expectMissing('src/legacy/**').check()
   * @example
   * modules(p).should().notImportFrom('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' }).check()
   */
  expectMissing(text: string, options: ExpectMissingOptions): this
  expectMissing(...texts: string[]): this
  /** Declares missing what the rule names: one text or more, or one with `{ not }`. */
  expectMissing(...declared: [string, ExpectMissingOptions] | string[]): this {
    // The engine reads the step off the plan, and says what is wrong with it.
    void declared
    return this.copy()
  }
}
nativeSteps(ModuleRuleBuilder)

/**
 * Entry point: create a module-level rule builder.
 *
 * @param p - The loaded ArchProject
 * @returns A ModuleRuleBuilder operating on all source files in the project
 *
 * @example
 * modules(project)
 *   .that().resideInFolder('** /services/** ')
 *   .should().onlyImportFrom('** /services/** ', '** /shared/** ')
 *   .check()
 */
export function modules(p: ArchProject): ModuleRuleBuilder {
  return nativeCalled('modules', '@nielspeter/eess-ts', nativePassed([p]), () => {
    return new ModuleRuleBuilder(p)
  })
}
