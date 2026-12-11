import { describe, it, expect } from 'vitest'
import type { GlobSite } from '@nielspeter/eess'
import type { PathUniverse } from '@nielspeter/eess'
import { isDeadSite } from '../../src/core/glob-evaluator.js'

const universe: PathUniverse = {
  filePaths: ['/root/src/domain/user.ts'],
  parentDirs: ['/root/src/domain'],
  tsconfigRelativeFilePaths: ['src/domain/user.ts'],
  tsconfigRelativeParentDirs: ['src/domain'],
  repoRelativeFilePaths: ['apps/api/src/domain/user.ts'],
  repoRelativeParentDirs: ['apps/api/src/domain'],
}

function site(glob: string, extra: Partial<GlobSite> = {}): GlobSite {
  return { glob, kind: 'file-path', position: 'selector', origin: 'test', ...extra }
}

describe('isDeadSite', () => {
  it('a negative site is never dead — not(unsatisfiable) selects everything', () => {
    expect(isDeadSite(site('**/ghost/**', { polarity: 'negative' }), universe)).toBe(false)
  })

  it('a kind with no views (import-target/specifier/literal) is never dead', () => {
    expect(isDeadSite(site('anything', { kind: 'specifier' }), universe)).toBe(false)
  })

  it('a syntactically faulted glob is dead regardless of the universe', () => {
    expect(isDeadSite(site('src/domain/**'), universe)).toBe(true)
  })

  it('an anchored glob matching nothing in either view is dead', () => {
    expect(isDeadSite(site('**/ghost/**'), universe)).toBe(true)
  })

  it('an anchored glob matching the absolute view is alive', () => {
    expect(isDeadSite(site('**/user.ts'), universe)).toBe(false)
  })

  it('a glob matching only the tsconfig-relative view is alive — the union, not just the absolute view', () => {
    expect(isDeadSite(site('src/domain/**', { base: 'tsconfig-relative' }), universe)).toBe(false)
  })
})
