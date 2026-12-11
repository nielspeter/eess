import path from 'node:path'
import { describe, it, expect } from 'vitest'
import { workspace, modules } from '../../src/index.js'
import { rootFromTsConfigPath } from '../../src/core/project-relative.js'

const fixture = path.resolve(import.meta.dirname, '../fixtures/workspace-roots')
const alpha = path.join(fixture, 'packages/alpha/tsconfig.json')
const beta = path.join(fixture, 'packages/beta/tsconfig.json')

/**
 * A workspace has no single root — bug 0035.
 *
 * `workspace([a, b])` sets `ArchProject.tsConfigPath` to the **alphabetically
 * first** config, so resolving "the project root" from it meant *that one
 * package*: measured, `'src/api/**'` matched `packages/alpha` and not
 * `packages/beta`, and renaming a package — or adding one called `aaa` —
 * silently changed which one it meant.
 *
 * That is the machine-dependent shape [ts-archunit bug 0011](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0011-dogfood-rules-select-nothing.md)
 * already cost this project once: a rule scoped by a name nobody chose
 * deliberately. Each file now resolves against **the root that contains it**.
 */
describe('a relative glob resolves per package in a workspace (bug 0035)', () => {
  const p = workspace([alpha, beta])

  it('the fixture really is a workspace, and tsConfigPath really is just one of them', () => {
    // Both halves matter: without two packages the test proves nothing, and if
    // `tsConfigPath` ever became something else the bug would be gone for a
    // different reason than the fix.
    expect(p.getSourceFiles()).toHaveLength(2)
    expect(p.tsConfigPath).toBe(alpha)
  })

  it('the path predicates do the same', () => {
    // v0.35.0 shipped this behaviour for the predicates first, via ts-morph's
    // `configFilePath` — which is also the primary. Same bug, same fix.
    // Both PACKAGES, which is the bug: with one workspace root the relative
    // glob resolved against a single package and found one of the two.
    expect(
      modules(p)
        .that()
        .resideInFolder('src/api/**')
        .subjects()
        .map((m) => m.getFilePath().split('/').slice(-4).join('/')),
    ).toEqual(['alpha/src/api/handler.ts', 'beta/src/api/handler.ts'])
  })

  it('agrees with the anchored spelling here, because every package matches', () => {
    // In a workspace the two spellings coincide for a folder every package has.
    // They diverge only when one package lacks it — which is the next test.
    expect(
      modules(p)
        .that()
        .resideInFolder('**/src/api/**')
        .subjects()
        .map((m) => m.getFilePath().split('/').slice(-4).join('/')),
    ).toEqual(['alpha/src/api/handler.ts', 'beta/src/api/handler.ts'])
  })

  it('a tsconfig at the filesystem root gives "/" — not "", which meant two things', () => {
    // W4: `''` was read as "the root is /" by one derivation and "no root
    // known" by another, so the rule discovered its file while diagnose() called
    // the glob dead. Reachable in a container that mounts the repo at /.
    expect(rootFromTsConfigPath('/tsconfig.json')).toBe('/')
    expect(rootFromTsConfigPath('')).toBeUndefined()
  })
})
