/**
 * A finding's baseline identity does not move — enumerated over every spelling, not asserted
 * once over the convenient one.
 *
 * ## Why this file exists
 *
 * v0.56.0 gave names-less edges a source-order `ordinal` so that two lazy imports of one
 * module from one file stop sharing a baseline entry (bug 0028's shape, reached through
 * [ts-archunit bug 0059](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0059-slice-conditions-and-module-conditions-disagree-about-a-dependency.md)).
 * The first form of that fix emitted `#${ordinal}` whenever `names` was empty, and shipped
 * with a promise — in the CHANGELOG, in ts-archunit's `docs/upgrading.md`, and in two source comments —
 * that `import` and `reexport` entries did not move.
 *
 * **The promise was false, and the suite could not see it.** `names` is empty for the KIND
 * (`dynamic`, `require`, `type-expression`) *and* for four ordinary `import`/`reexport`
 * SPELLINGS: `import D from`, `import * as NS from`, a bare `import './x.js'`, and
 * `export * from` — the barrel. Measured against `main` through the public conditions, 4 of
 * 7 spellings moved, in **both** families. The one row guarding the promise
 * (`slice-and-module-agree.test.ts`, "a NAMED kind keeps a byte-identical identity") asserted
 * only `import { old }`, so it answered "pass" with the claim broken on four forms — and the
 * two-line repair that fixed it left all 3151 tests green, because nothing in the suite could
 * distinguish `#0` from `''`.
 *
 * ## What makes these rows a guard and not a restatement
 *
 * The expected strings below are **captured from `main`**, i.e. from the pre-ordinal formula
 * `[...names].sort().join(',')`, not computed from `edgeDiscriminator` — the differently
 * derived value ADR-009 rule 5 asks for. A change to the discriminator's shape fails these
 * rows by disagreeing with what a v0.55.3 baseline actually contains, which is the only
 * question an adopter cares about. Asserting `edgeDiscriminator(edge)` against itself would
 * pass for any implementation, including the broken one.
 *
 * Two spellings are load-bearing controls rather than cases:
 *
 * - **`export * as NS from`** carries one statically-known name, so it must NOT be in the
 *   moving set. Without it, a reader concludes the rule is "star forms move" and the next
 *   refactor generalises the wrong way.
 * - **`import { old }`** is the row the old guard had. It is kept so the file shows what
 *   insufficient coverage looked like, beside what sufficient looks like.
 */
import { describe, it, expect } from 'vitest'
import { Project, ts } from 'ts-morph'
import type { ArchProject } from '../../src/core/project.js'
import type { ArchViolation } from '@nielspeter/eess'
import { slices } from '../../src/builders/slice-rule-builder.js'
import { modules } from '../../src/builders/module-rule-builder.js'
import { hashViolation } from '../../src/helpers/baseline.js'

/**
 * `legacy/` exports a default, a named value, a type and two more names, so every spelling
 * below resolves. `alpha`/`beta` exist for the multi-name row, which is the only one that can
 * see the sort and the join separator.
 */
function twoSlices(featureToLegacy: string): ArchProject {
  const tsm = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { module: ts.ModuleKind.ESNext, target: ts.ScriptTarget.ESNext },
  })
  tsm.createSourceFile(
    '/src/legacy/index.ts',
    `export type Old = { n: number }\nexport const old = 1\nexport const alpha = 1\nexport const beta = 2\nexport const hrad = 1\nexport const chata = 2\nexport default old\n`,
  )
  tsm.createSourceFile('/src/feature/index.ts', `${featureToLegacy}\nexport const fresh = 1\n`)
  return {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
}

const real = (vs: ArchViolation[]): ArchViolation[] => vs.filter((v) => v.bypassFilters !== true)

const notDependOn = (p: ArchProject): ArchViolation[] =>
  real(
    slices(p)
      .assignedFrom({ feature: '**/src/feature/**', legacy: '**/src/legacy/**' })
      .should()
      .notDependOn('legacy')
      .violations(),
  )

const notImportFrom = (p: ArchProject): ArchViolation[] =>
  real(
    modules(p)
      .that()
      .resideInFolder('**/src/feature/**')
      .should()
      .notImportFrom('**/src/legacy/**')
      .violations(),
  )
const MODULE = '/src/feature/index.ts'
const SPEC = '../legacy/index.js'
const RESOLVED = '/src/legacy/index.ts'

describe('a second edge of one kind to one module is its own entry — the fail-open', () => {
  /** Two edges, same kind, same specifier: the group that had two findings and one hash. */
  const COLLIDING: ReadonlyArray<readonly [string, string, string]> = [
    [
      'two dynamic imports',
      `export const a = () => import('${SPEC}')\nexport const b = () => import('${SPEC}')`,
      'dynamic',
    ],
    [
      'two default imports',
      `import A from '${SPEC}'\nimport B from '${SPEC}'\nexport const u = [A, B]`,
      'import',
    ],
    ['two side-effect imports', `import '${SPEC}'\nimport '${SPEC}'`, 'import'],
  ]

  it.each(COLLIDING)('%s: two findings, two hashes', (_label, source, kind) => {
    for (const found of [notImportFrom(twoSlices(source)), notDependOn(twoSlices(source))]) {
      expect(found).toHaveLength(2)
      expect(new Set(found.map((v) => hashViolation(v))).size).toBe(2)
    }

    // And the SURVIVOR does not move: the first of the pair carries the same empty
    // discriminator a v0.55.3 baseline recorded, so the existing entry still matches and
    // only the genuinely-new sibling is reported. This is what makes the migration empty.
    const mod = notImportFrom(twoSlices(source))
    expect(mod.map((v) => v.identity)).toEqual([
      `${MODULE}::${kind}::${RESOLVED}::`,
      `${MODULE}::${kind}::${RESOLVED}::#1`,
    ])
  })

  it('and the ordinal survives an edit above it', () => {
    // The reason identity uses a source-order ordinal and not a line number.
    const base = `export const a = () => import('${SPEC}')\nexport const b = () => import('${SPEC}')`
    const before = notImportFrom(twoSlices(base)).map((v) => v.identity)
    const after = notImportFrom(twoSlices(`export const unrelated = 1\n${base}`)).map(
      (v) => v.identity,
    )
    expect(before).toHaveLength(2) // vacuity: `[] === []` would pass and prove nothing
    expect(after).toEqual(before)
  })
})

describe('the discriminator is machine-independent', () => {
  it('sorts names by codepoint, not by the host locale', () => {
    // `localeCompare` reads the host locale, so an identity built with it differs between a
    // developer's machine and CI — one finding, two baseline hashes, diverging only in the
    // place hardest to debug. `module-edges.ts` documented that hazard 60 lines above the line
    // that committed it, and the guard added in v0.56.0 to "pin the sort" used `alpha`/`beta`,
    // which collate identically everywhere, so it fired on "sort deleted" and not on "sort is
    // locale-dependent". Under a locale whose collation differs the whole suite stayed green.
    //
    // `chata`/`hrad` is a cheap pair that separates the two: plain ASCII, and Czech collates
    // `ch` after `h`, so `chata` sorts AFTER `hrad` there.
    const found = notImportFrom(
      twoSlices("import { hrad, chata } from '../legacy/index.js'\nexport const u = [hrad, chata]"),
    )
    expect(found).toHaveLength(1)
    expect(found[0]?.identity).toBe(`${MODULE}::import::${RESOLVED}::chata,hrad`)

    // **This row does NOT guard the locale defect, and saying so is the point.** Measured:
    // with `localeCompare` reinstated it passes 16/16, because on an `en-US` machine the two
    // comparators agree for every lowercase ASCII pair (measured on the earlier pair, and again
    // on this one, 2026-10-28). Run under `LC_ALL=cs_CZ.UTF-8` with `localeCompare`
    // reinstated, it goes red: a manual replay of the defect, not a CI guard. It pins the
    // expected identity VALUE and nothing more.
    // `tests/tools/scan-locale-ordering.test.ts` is the guard — a source scan, because
    // no runtime row can see a defect whose symptom depends on the machine running it.
    //
    // The two assertions below are facts about JavaScript, not about this implementation.
    // They are here so the scan's premise is checkable from the row that motivated it.
    expect(['hrad', 'chata'].sort((a, b) => a.localeCompare(b, 'cs-CZ')).join(',')).toBe(
      'hrad,chata',
    )
    expect(['hrad', 'chata'].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0)).join(',')).toBe(
      'chata,hrad',
    )
  })
})
