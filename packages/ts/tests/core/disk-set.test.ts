import { describe, it, expect } from 'vitest'
import path from 'node:path'
import { project } from '../../src/core/project.js'
import { diskSet } from '../../src/core/disk-set.js'

const fixturesDir = path.resolve(import.meta.dirname, '../fixtures/cross-layer')
const tsconfigPath = path.join(fixturesDir, 'tsconfig.json')

describe('diskSet', () => {
  it('classifies a glob matching TypeScript files as holds-typescript', () => {
    const set = diskSet(project(tsconfigPath))
    expect(set.classify('**/tests/fixtures/cross-layer/src/routes/**')).toBe('holds-typescript')
  })

  it('classifies a glob matching only non-TypeScript content as no-typescript', () => {
    const set = diskSet(project(tsconfigPath))
    expect(set.classify('**/tests/fixtures/cross-layer/tsconfig.json')).toBe('no-typescript')
  })

  it('classifies a glob matching nothing on disk as absent', () => {
    const set = diskSet(project(tsconfigPath))
    expect(set.classify('**/tests/fixtures/cross-layer/definitely-does-not-exist/**')).toBe(
      'absent',
    )
  })

  it('memoizes per project — a second call returns the same closure', () => {
    const p = project(tsconfigPath)
    expect(diskSet(p)).toBe(diskSet(p))
  })
})
