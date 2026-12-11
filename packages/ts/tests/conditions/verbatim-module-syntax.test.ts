/**
 * `import { type X }` under `verbatimModuleSyntax` —
 * [ts-archunit plan 0087](https://github.com/nielspeter/ts-archunit/blob/main/plans/completed/0087-an-inline-type-import-still-requests-the-module.md).
 *
 * `ModuleEdge.typeOnly` used to answer two questions at once, and they are different:
 *
 * - **Are the bindings type-level?** The *coupling* question — what `dependOn`,
 *   `notImportFrom`, `notDependOn` and `respectLayerOrder` ask.
 * - **Is a module request emitted?** The *initialization* question — what a cycle is.
 *   A cycle is a deadlock in module-evaluation order; a coupling is not.
 *
 * They diverge for exactly two spellings, and only under `verbatimModuleSyntax: true`.
 * Measured through ts-morph's own emit before any of this was written:
 *
 * | form                          | `vms: false` | `vms: true`              |
 * | ----------------------------- | ------------ | ------------------------ |
 * | `import type { X } from 's'`  | erased       | erased                   |
 * | `import { type X } from 's'`  | erased       | **`import {} from 's'`** |
 * | `import { type X, y } from`   | requests     | requests                 |
 * | `export type { X } from 's'`  | erased       | erased                   |
 * | `export { type X } from 's'`  | erased       | **`export {} from 's'`** |
 * | `export { type X, y } from`   | requests     | requests                 |
 * | `export * from 's'`           | requests     | requests                 |
 * | `export type * as N from 's'` | erased       | erased                   |
 *
 * The specifiers vanish; the module request does not. So under that flag those two
 * forms are eager edges that can close a real cycle, and `beFreeOfCycles` reported
 * nothing for them until v0.49.0.
 */
import { describe, it, expect } from 'vitest'
import { Project, ts } from 'ts-morph'
import path from 'node:path'
import fs from 'node:fs'
import type { ArchProject } from '../../src/core/project.js'
import { project } from '../../src/core/project.js'
import { slices } from '../../src/builders/slice-rule-builder.js'

const FIXTURES = path.resolve(import.meta.dirname, '../fixtures')
const ON = path.join(FIXTURES, 'verbatim-module-syntax')
const OFF = path.join(FIXTURES, 'verbatim-module-syntax-off')

const cyclesIn = (p: ArchProject): string[] =>
  slices(p)
    .assignedFrom({ a: '**/src/a/**', b: '**/src/b/**' })
    .should()
    .beFreeOfCycles()
    .violations()
    .filter((v) => v.bypassFilters !== true)
    .map((v) => v.element)

/** An in-memory project with the flag in the given position. */
function inMemory(verbatim: boolean, aToB: string, bToA = "import { alpha } from '../a/index.js'") {
  const tsm = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: {
      verbatimModuleSyntax: verbatim,
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ESNext,
    },
  })
  tsm.createSourceFile(
    '/src/a/index.ts',
    `${aToB}\nexport type Alpha = { n: number }\nexport const alpha = 1\n`,
  )
  tsm.createSourceFile(
    '/src/b/index.ts',
    `${bToA}\nexport type Beta = { n: number }\nexport const beta = 1\n`,
  )
  const p: ArchProject = {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
  return p
}

describe('ON DISK: the same source, two tsconfigs (plan 0087)', () => {
  it('VACUITY: the two fixtures are byte-identical source and differ only in the flag', () => {
    // The whole design of these fixtures is that the SOURCE cannot explain the
    // difference. If they drift apart, the pair below proves nothing — so this is
    // asserted first, and without using the library at all.
    // The file list is DERIVED, not hand-maintained. It used to be
    // `['src/a/index.ts', 'src/b/index.ts']`, so a third file added to one fixture was
    // invisible to the claim it is supposed to establish.
    const listing = (root: string): string[] =>
      fs
        .readdirSync(path.join(root, 'src'), { recursive: true, encoding: 'utf-8' })
        .filter((f) => f.endsWith('.ts'))
        .sort()
    expect(listing(ON)).toEqual(listing(OFF))
    expect(listing(ON).length).toBeGreaterThan(1) // non-vacuous
    for (const rel of listing(ON)) {
      expect(fs.readFileSync(path.join(ON, 'src', rel), 'utf-8')).toBe(
        fs.readFileSync(path.join(OFF, 'src', rel), 'utf-8'),
      )
    }
    const flag = (root: string): unknown => {
      const parsed: unknown = JSON.parse(fs.readFileSync(path.join(root, 'tsconfig.json'), 'utf-8'))
      if (typeof parsed !== 'object' || parsed === null || !('compilerOptions' in parsed)) return
      const options: unknown = parsed.compilerOptions
      if (typeof options !== 'object' || options === null) return
      return 'verbatimModuleSyntax' in options ? options.verbatimModuleSyntax : undefined
    }
    expect(flag(ON)).toBe(true)
    expect(flag(OFF)).toBe(false)

    // And the flag is the ENTIRE difference, asserted rather than spot-checked. This row
    // used to read one key out of each tsconfig, so changing `module` in one fixture was
    // caught by nothing — while the row's whole claim is "identical bytes, opposite
    // verdicts, and the compiler option is the only reason".
    const optionsWithoutFlag = (root: string): unknown => {
      const parsed: unknown = JSON.parse(fs.readFileSync(path.join(root, 'tsconfig.json'), 'utf-8'))
      if (typeof parsed !== 'object' || parsed === null) return parsed
      const clone: Record<string, unknown> = { ...parsed }
      const options = clone['compilerOptions']
      if (typeof options === 'object' && options !== null) {
        const rest: Record<string, unknown> = { ...options }
        delete rest['verbatimModuleSyntax']
        clone['compilerOptions'] = rest
      }
      return clone
    }
    expect(optionsWithoutFlag(ON)).toEqual(optionsWithoutFlag(OFF))
  })

  it('VACUITY: both fixtures actually LOAD their files through project()', () => {
    // The byte-identity row above reads the files with `fs`. It never loads them, so it
    // cannot see a fixture that compiles nothing — and `cyclesIn` filters out
    // `bypassFilters` findings, which is where the library's own unsuppressable
    // "loaded 0 source files" diagnostic goes.
    //
    // **Measured:** point the `-off` fixture's `include` at `src/**/*.tsx` and all 21
    // rows in this file still pass. "The same source has NO cycle" becomes ∀ over ∅ —
    // in the file whose entire argument is "identical bytes, opposite verdicts", with
    // one of the two verdicts manufactured. The ON side was already safe only because
    // its row asserts a NON-empty result.
    //
    // Both sibling files carry this row; this one did not.
    for (const [label, root] of [
      ['ON', ON],
      ['OFF', OFF],
    ] as const) {
      const built = slices(project(path.join(root, 'tsconfig.json'))).assignedFrom({
        a: '**/src/a/**',
        b: '**/src/b/**',
      })
      const configFindings = built
        .should()
        .beFreeOfCycles()
        .violations()
        .filter((v) => v.bypassFilters === true)
      expect(configFindings.map((v) => `${label}: ${v.message}`)).toEqual([])
    }
  })

  it('the flag ON: the cycle is REPORTED — the false negative this plan fixes', () => {
    // `a` reaches `b` only through `import { type Beta }`, and `b` imports `a` by
    // value. Under this tsconfig that emits `import {} from '../b/index.js'`, so both
    // modules are evaluated and the cycle is real.
    expect(cyclesIn(project(path.join(ON, 'tsconfig.json')))).toEqual(['a -> b', 'b -> a'])

    // And it must be LOCATED. Changing only the DETAILS call's question to
    // 'type-bindings' — leaving the graph correct — is caught by nothing: the graph
    // reports the cycle, the details lookup filters the edge out as `typeOnly`, and the
    // finding lands at `unknown:0`. Bug 0055 owns that symptom; this row guards the
    // mechanism so it cannot return once 0055 is fixed.
    const located = slices(project(path.join(ON, 'tsconfig.json')))
      .assignedFrom({ a: '**/src/a/**', b: '**/src/b/**' })
      .should()
      .beFreeOfCycles()
      .rule({ id: 'test/no-cycles', because: 'cycles break module init order' })
      .violations()
      .filter((v) => v.bypassFilters !== true)
    expect(located).toHaveLength(2)
    expect(located[0]!.file).toMatch(/src\/a\/index\.ts$/)
    expect(located[0]!.line).toBeGreaterThan(0)
    expect(located[1]!.file).toMatch(/src\/b\/index\.ts$/)
    expect(located[1]!.line).toBeGreaterThan(0)
  })

  it('the flag OFF: the same source has NO cycle', () => {
    // The pairing, and the only thing that makes the row above a discrimination rather
    // than "report everything". Identical bytes, opposite verdicts, and the compiler
    // option is the entire difference.
    expect(cyclesIn(project(path.join(OFF, 'tsconfig.json')))).toEqual([])
  })

  it('the coupling question is unchanged by the flag', () => {
    // The divergence that motivated a second field rather than a changed one. Under
    // the flag, `a → b` IS an eager edge (row above) but its BINDINGS are still purely
    // type-level — so a caller asking `notDependOn` to ignore type imports must still
    // get nothing. One project, one edge, two correct and opposite answers.
    const on = project(path.join(ON, 'tsconfig.json'))
    const violations = slices(on)
      .assignedFrom({ a: '**/src/a/**', b: '**/src/b/**' })
      .should()
      .notDependOn(['b'], { ignoreTypeImports: true })
      .violations()
      .filter((v) => v.bypassFilters !== true)
    expect(violations).toEqual([])
  })
})

describe('cycles through each flag-dependent form (plan 0087)', () => {
  it('the inline-type IMPORT closes a cycle only under the flag', () => {
    const decl = "import { type Beta } from '../b/index.js'"
    expect(cyclesIn(inMemory(true, decl))).toEqual(['a -> b', 'b -> a'])
    expect(cyclesIn(inMemory(false, decl))).toEqual([])
  })

  it('the inline-type RE-EXPORT closes a cycle only under the flag', () => {
    // Measured, not assumed to match the import case: export emit rules differ from
    // import emit rules, which is why plan 0085 refused to guess and plan 0087 made it
    // Phase 3. It does match — `export { type Beta } from` emits `export {} from`.
    const decl = "export { type Beta } from '../b/index.js'"
    expect(cyclesIn(inMemory(true, decl))).toEqual(['a -> b', 'b -> a'])
    expect(cyclesIn(inMemory(false, decl))).toEqual([])
  })

  it('CONTROL: a declaration-level `import type` closes no cycle under either flag', () => {
    // The row that keeps the fix from collapsing into "count every type form". This is
    // the spelling that is genuinely, always erased.
    const decl = "import type { Beta } from '../b/index.js'"
    expect(cyclesIn(inMemory(true, decl))).toEqual([])
    expect(cyclesIn(inMemory(false, decl))).toEqual([])
  })

  it('CONTROL: a value import closes a cycle under either flag', () => {
    const decl = "import { beta } from '../b/index.js'"
    expect(cyclesIn(inMemory(true, decl))).toEqual(['a -> b', 'b -> a'])
    expect(cyclesIn(inMemory(false, decl))).toEqual(['a -> b', 'b -> a'])
  })
})
