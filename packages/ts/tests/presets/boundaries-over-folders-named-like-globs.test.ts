import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { project } from '../../src/index.js'
import { strictBoundaries } from '../../src/presets/index.js'

/**
 * Bug 1143: `strictBoundaries` makes a glob of each folder it finds, and a folder may be called
 * `(staff)`, `[...rest]` or `{a,b}`. Its rules then asked for another folder, and the finding told
 * the caller to rewrite a glob the caller never wrote.
 */
const p = project(path.resolve(import.meta.dirname, '../fixtures/folder-names/tsconfig.json'))

describe('strictBoundaries over folders whose names hold glob characters (bug 1143)', () => {
  const found = strictBoundaries(p, {
    folders: 'src/app/*',
    shared: ['src/core/**'],
    isolateTests: true,
    report: 'return',
  })

  it('makes no finding about a glob the preset wrote', () => {
    expect(found.filter((v) => v.bypassFilters === true).map((v) => v.message)).toEqual([])
  })

  it('finds the import from one boundary into another', () => {
    expect(found.map((v) => [v.ruleId, path.basename(v.file)])).toContainEqual([
      'preset/boundaries/no-cross-boundary',
      'page.ts',
    ])
  })
})
