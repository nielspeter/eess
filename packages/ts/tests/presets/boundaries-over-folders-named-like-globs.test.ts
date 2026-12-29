import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { project, withBaseline } from '../../src/index.js'
import { strictBoundaries } from '../../src/presets/index.js'

/**
 * Bug 1143: `strictBoundaries` makes a glob of each folder it finds, and a folder may be called
 * `(staff)`, `[...rest]` or `{a,b}`. Its rules then asked for another folder, and the finding told
 * the caller to rewrite a glob the caller never wrote.
 */
const fixture = path.resolve(import.meta.dirname, '../fixtures/folder-names')
const p = project(path.join(fixture, 'tsconfig.json'))

describe('strictBoundaries over folders whose names hold glob characters (bug 1143)', () => {
  const found = strictBoundaries(p, {
    folders: 'src/app/*',
    shared: ['src/core/**'],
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

  it('says what it said of a folder whose name a glob reads as itself, so a baseline still holds', () => {
    // `[slug]` is a class to a glob, and matches its own name: such a boundary worked on 1.0.7. The
    // baseline was written by that release over these folders (its checkout's path is `/repo` here),
    // and a finding's identity holds the rule's words, the glob among them.
    const run = strictBoundaries(p, { folders: 'src/routes/*', report: 'return' })
    expect(run.map((v) => [v.ruleId, path.basename(path.dirname(v.file))])).toEqual([
      ['preset/boundaries/no-cross-boundary', '[slug]'],
    ])
    const baseline = withBaseline(path.join(fixture, 'baseline-of-1.0.7.json'))
    expect(baseline.filterNew([...run]).map((v) => v.message)).toEqual([])
  })
})
