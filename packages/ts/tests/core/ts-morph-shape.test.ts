import { describe, it, expect } from 'vitest'
import * as tsMorph from 'ts-morph'
import * as tsMorph27 from 'ts-morph-27'
import * as tsMorph28 from 'ts-morph-28'
import { readFileSync } from 'node:fs'
import { CLASSES, KINDS, NODE, OBJECTS, PROPERTIES, PROTOS } from '../../src/ts-morph-shape.js'
import { shapeOf } from '../../scripts/ts-morph-shape.mjs'

/**
 * Bug 0725: the native view reads which members ts-morph's node of each kind has from
 * `src/ts-morph-shape.ts`, not from ts-morph, which eess-ts no longer loads. The file is ts-morph's
 * own answer, read by `scripts/ts-morph-shape.mjs` from the ts-morph eess-ts is tested with; this
 * reads ts-morph again and fails while they differ (regenerate it with that script). It reads the
 * two majors of the peer range as well as the installed one, every node class of each (bug 0743).
 */
describe("the view's ts-morph shape is ts-morph's own (bug 0725)", () => {
  it('the shape file is the one ts-morph gives', () => {
    const file = {
      protos: PROTOS,
      kinds: KINDS,
      classes: CLASSES,
      node: NODE,
      objects: OBJECTS,
      properties: PROPERTIES,
    }
    for (const [name, read] of Object.entries({ tsMorph, tsMorph27, tsMorph28 }))
      expect([name, file]).toEqual([name, shapeOf(read)])
  })

  it('the shape file names the ts-morph it was read from', () => {
    // The file names the ts-morph the lockfile pins for eess-ts's tests; the shape above is the one the
    // installed ts-morph gives, which CI also runs as 28 (bug 0734: their shapes are equal).
    const lock: unknown = JSON.parse(
      readFileSync(new URL('../../../../package-lock.json', import.meta.url), 'utf8'),
    )
    const pinned: unknown = Reflect.get(
      Object(Reflect.get(Object(lock), 'packages')),
      'node_modules/ts-morph',
    )
    const version = String(Reflect.get(Object(pinned), 'version'))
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
