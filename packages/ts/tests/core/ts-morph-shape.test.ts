import { describe, it, expect } from 'vitest'
import * as tsMorph from 'ts-morph'
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { KINDS, NODE, PROTOS } from '../../src/ts-morph-shape.js'
import { shapeOf } from '../../scripts/ts-morph-shape.mjs'

/**
 * Bug 0725: the native view reads which members ts-morph's node of each kind has from
 * `src/ts-morph-shape.ts`, not from ts-morph, which eess-ts no longer loads. The file is ts-morph's
 * own answer, read by `scripts/ts-morph-shape.mjs` from the ts-morph eess-ts is tested with; this
 * reads ts-morph again and fails while they differ (regenerate it with that script).
 */
describe("the view's ts-morph shape is ts-morph's own (bug 0725)", () => {
  it('the shape file is the one ts-morph gives', () => {
    const live: unknown = shapeOf(tsMorph)
    expect({ protos: PROTOS, kinds: KINDS, node: NODE }).toEqual(live)
    const manifest: unknown = createRequire(import.meta.url)('ts-morph/package.json')
    const version =
      typeof manifest === 'object' && manifest !== null && 'version' in manifest
        ? String(manifest.version)
        : ''
    const file = readFileSync(new URL('../../src/ts-morph-shape.ts', import.meta.url), 'utf8')
    expect(file.split('\n')[0]).toContain(`from ts-morph ${version} `)
  })

  it('the shape names every kind and member the view asks of it', () => {
    expect(Object.keys(KINDS).length).toBeGreaterThan(300)
    const classDeclaration = (KINDS['ClassDeclaration'] ?? '')
      .split(' ')
      .flatMap((i) => (PROTOS[Number(i)] ?? '').split(' '))
    expect(classDeclaration).toContain('getProperties')
    expect(classDeclaration).not.toContain('getStatements')
  })
})
