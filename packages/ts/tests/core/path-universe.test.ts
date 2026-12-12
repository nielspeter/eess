/**
 * `PathUniverse` (plan 0069 R2a).
 *
 * There was no test for this module at all, and swapping the parent-dir view
 * for an all-ancestors walk left the entire suite green — the plan's own
 * headline false green, unguarded in the code that fixes it.
 */
import fs from 'node:fs'
import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { Project } from 'ts-morph'
// The package's native host glue, which each of its entry points loads first (finding 5918).
import '../../src/native-glue.js'
import { pathUniverse } from '../../src/core/path-universe.js'
// `viewsFor` is the kernel's — this dialect no longer declares a second copy,
// and ADR-011 clause 2 forbids it from forwarding one either.
import { viewsFor } from '@nielspeter/eess/internal'
import type { ArchProject } from '../../src/core/project.js'

const fixturesDir = path.resolve(import.meta.dirname, '../fixtures/nested-slices')
const tsconfigPath = path.join(fixturesDir, 'tsconfig.json')

function loadProject(): ArchProject {
  const tsMorphProject = new Project({ tsConfigFilePath: tsconfigPath })
  return {
    tsConfigPath: tsconfigPath,
    _project: tsMorphProject,
    getSourceFiles: () => tsMorphProject.getSourceFiles(),
  }
}

describe('pathUniverse', () => {
  const universe = pathUniverse(loadProject())

  it('holds every project file', () => {
    // Not merely "non-empty": silently dropping a file makes LIVE globs look
    // dead, which is the false-red direction, and every other test here
    // derives `parentDirs` from the same `filePaths` so they stay internally
    // consistent with a truncated set. Compared against a filesystem walk —
    // the same independent derivation `arch-rules.test.ts` uses.
    const onDisk = fs
      .readdirSync(path.join(fixturesDir, 'src'), { recursive: true, encoding: 'utf-8' })
      .filter((entry) => entry.endsWith('.ts'))
    expect(onDisk.length).toBeGreaterThan(0)
    expect(universe.filePaths).toHaveLength(onDisk.length)
    expect(universe.filePaths.some((f) => f.endsWith('/auth/login.ts'))).toBe(true)
    expect(universe.filePaths.some((f) => f.endsWith('/billing/invoice.ts'))).toBe(true)
  })

  it('the folder view is immediate parents, NOT all ancestors', () => {
    // The distinction is not academic. `resideInFolder` tests
    // `filePath.substring(0, lastIndexOf('/'))` — the immediate parent and
    // nothing else — so an ancestor that is no file's parent can never be
    // selected. Including it makes an unsatisfiable rule look satisfiable,
    // which is a false green, not a fail-open.
    for (const dir of universe.parentDirs) {
      expect(universe.filePaths.some((file) => file.startsWith(dir + '/'))).toBe(true)
      // and specifically: it is SOME file's immediate parent
      expect(
        universe.filePaths.some((file) => file.substring(0, file.lastIndexOf('/')) === dir),
      ).toBe(true)
    }
  })

  it('the fixture actually contains an ancestor that is no file s parent', () => {
    // Without this, the test above passes trivially on a flat layout. The
    // nested fixture has `src/features`, whose only children are directories.
    const ancestors = new Set<string>()
    for (const file of universe.filePaths) {
      const parts = file.split('/')
      for (let i = parts.length - 1; i > 1; i--) ancestors.add(parts.slice(0, i).join('/'))
    }
    const parents = new Set(universe.parentDirs)
    const ancestorsOnly = [...ancestors].filter((dir) => !parents.has(dir))
    expect(ancestorsOnly.some((dir) => dir.endsWith('/src/features'))).toBe(true)
  })

  it('every project file s parent is in the folder view', () => {
    // The property, rather than a pinned count: a pinned 430/81 is the
    // snapshot ADR-009 rule 4 bars.
    const parents = new Set(universe.parentDirs)
    for (const file of universe.filePaths) {
      expect(parents.has(file.substring(0, file.lastIndexOf('/')))).toBe(true)
    }
  })

  it('offers a tsconfig-relative view of both', () => {
    expect(universe.tsconfigRelativeFilePaths).toHaveLength(universe.filePaths.length)
    expect(universe.tsconfigRelativeFilePaths.every((p) => !p.startsWith('/'))).toBe(true)
  })

  it('offers an identity-relative view of both, named from the repository root', () => {
    const FROM_REPO_ROOT = 'packages/ts/tests/fixtures/nested-slices/src/'
    expect(universe.repoRelativeFilePaths).toHaveLength(universe.filePaths.length)
    expect(universe.repoRelativeParentDirs).toHaveLength(universe.parentDirs.length)
    // The segments BETWEEN the `.git` root and the tsconfig — the ones a monorepo glob names
    // and the tsconfig-relative view has stripped off the front. Asserting the prefix rather
    // than "not absolute" is the point: "not absolute" is satisfied by the view this one has
    // to differ from.
    expect(universe.repoRelativeFilePaths.every((p) => p.startsWith(FROM_REPO_ROOT))).toBe(true)
    expect(universe.tsconfigRelativeFilePaths.every((p) => p.startsWith(FROM_REPO_ROOT))).toBe(
      false,
    )
  })

  it('is memoized per project identity', () => {
    const p = loadProject()
    expect(pathUniverse(p)).toBe(pathUniverse(p))
  })
})

describe('viewsFor', () => {
  const universe = pathUniverse(loadProject())

  it('gives import-target, specifier and literal NO views', () => {
    // node_modules is outside the project by construction, so checking an
    // import glob against a path universe would fail every correct dependency
    // rule in existence.
    expect(viewsFor(universe, 'import-target', true)).toEqual([])
    expect(viewsFor(universe, 'specifier', true)).toEqual([])
    expect(viewsFor(universe, 'literal', true)).toEqual([])
  })

  it('gives path kinds the absolute, tsconfig-relative and identity-relative views', () => {
    // WHICH three views, not that there are three: three absolute views would
    // have counted the same, and the claim names one of each. The two relative
    // views are told apart by the root they are named from — this fixture sits
    // at `packages/ts/tests/fixtures/nested-slices` inside the repository, so
    // the identity-relative view carries those segments and the
    // tsconfig-relative one has them stripped. That difference IS bug 0348.
    const shapeOf = (view: readonly string[]): string => {
      // `[].every` is true, so without this an EMPTY view reads as 'absolute' and
      // `[[], ['rel/x']]` passes — a vacuity hole the `toHaveLength(2)` this
      // replaced could not have. ADR-008: if the inputs can be empty, assert they
      // are not.
      if (view.length === 0) return 'empty'
      if (view.every((p) => p.startsWith('/'))) return 'absolute'
      return view.every((p) => p.startsWith('packages/ts/'))
        ? 'identity-relative'
        : 'tsconfig-relative'
    }
    expect(viewsFor(universe, 'file-path', true).map(shapeOf)).toEqual([
      'absolute',
      'tsconfig-relative',
      'identity-relative',
    ])
    expect(viewsFor(universe, 'parent-dir', true).map(shapeOf)).toEqual([
      'absolute',
      'tsconfig-relative',
      'identity-relative',
    ])
  })
})
