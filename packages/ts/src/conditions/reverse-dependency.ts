import { recordedCondition } from '../core/recorded.js'
import { type SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

// ─── Conditions ──────────────────────────────────────────────────

/**
 * Every file that imports this module must match at least one of the globs.
 *
 * Enforces barrel/facade patterns: internal modules should only be
 * imported through their public API (e.g., index.ts).
 *
 * Modules with zero importers pass vacuously. Chain `.andShould().beImported()`
 * if you also want to catch orphaned files.
 *
 * **Every kind of reference counts here**: `import`, `export … from`, `import()`,
 * `type X = import('…').Y`, and **`require()`** — both `require('s')` in a `.js`
 * file and `import x = require('s')`. Only a computed specifier
 * (`import('./' + name)`) is invisible, because there is no specifier to
 * resolve, along with a `declare module './rel.js'` augmentation.
 *
 * That is wider than the *forward* dependency conditions, which exclude
 * `require` — deliberately, and see `indexEdges` for why the same exclusion
 * would be wrong here.
 */
export function onlyBeImportedVia(..._globs: string[]): Condition<SourceFile> {
  return recordedCondition('onlyBeImportedVia', '@nielspeter/eess-ts', _globs)
}

/**
 * Module must be imported by at least one other file in the project.
 *
 * Detects dead/orphaned modules that nobody references.
 * Use `.excluding('main.ts')` to skip an entry point the project has.
 *
 * **A module referenced by any kind of edge is not dead**, including
 * `export … from`, `import()`, a type-only reference, and `require()` in either
 * spelling. Since v0.28.0 that means **fewer** false orphans than before — if
 * you carry `.excluding()` entries for modules only reachable via `require()` or
 * a re-export, they are no longer needed, and fail the rule until they are taken out.
 *
 * Two shapes are still invisible and will be falsely reported: a computed
 * specifier (`import('./' + name)`), and a module referenced only from a
 * `declare module './rel.js'` augmentation.
 */
export function beImported(): Condition<SourceFile> {
  return recordedCondition('beImported', '@nielspeter/eess-ts', [])
}

export function haveNoUnusedExports(): Condition<SourceFile> {
  return recordedCondition('haveNoUnusedExports', '@nielspeter/eess-ts', [])
}
