// A project the caller built by hand (a held project) has its population frozen by the native host
// without eess-ts's own collection (finding 4862): the engine names each element's node, and the
// host asks the caller's ts-morph project for it and keeps it, where eess-ts's element cache keeps
// its wrappers. No builder's `getElements()` runs, and a node the caller's project has forgotten
// since still throws ts-morph's own error when a later rule reads that population (finding 4780).
import { describe, it, expect, afterEach } from 'vitest'
import { Project } from 'ts-morph'
import { calls, classes, functions, jsxElements, modules, types } from '../src/index.js'
import { call } from '../src/helpers/matchers.js'
import { resetProjectCache } from '../src/core/project.js'
import type { ArchProject } from '../src/core/project.js'

const restores: (() => void)[] = []
afterEach(() => {
  for (const restore of restores.splice(0)) restore()
  resetProjectCache()
})

function protoOf(value: object): object | null {
  const next: unknown = Object.getPrototypeOf(value)
  return typeof next === 'object' && next !== null ? next : null
}

/** Counts every call of `getElements()` on the classes `builders` are made by, until the test ends. */
function countCollections(builders: object[]): { count: number } {
  const counted = { count: 0 }
  const owners = new Set<object>()
  for (const builder of builders) {
    let owner = protoOf(builder)
    while (owner !== null && !Object.prototype.hasOwnProperty.call(owner, 'getElements'))
      owner = protoOf(owner)
    if (owner === null) throw new Error('no prototype owns getElements')
    owners.add(owner)
  }
  for (const owner of owners) {
    const descriptor = Object.getOwnPropertyDescriptor(owner, 'getElements')
    if (descriptor === undefined) throw new Error('no descriptor')
    const original: unknown = descriptor.value
    if (typeof original !== 'function') throw new Error('not a function')
    const spy = function (this: unknown, ...args: unknown[]): unknown {
      counted.count += 1
      return Reflect.apply(original, this, args)
    }
    Object.defineProperty(owner, 'getElements', { ...descriptor, value: spy })
    restores.push(() => Object.defineProperty(owner, 'getElements', descriptor))
  }
  return counted
}

function held(files: Record<string, string>): { tsm: Project; p: ArchProject } {
  const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions: { jsx: 4 } })
  for (const [path, text] of Object.entries(files)) tsm.createSourceFile(path, text)
  return {
    tsm,
    p: {
      tsConfigPath: '/tsconfig.json',
      _project: tsm,
      getSourceFiles: () => tsm.getSourceFiles(),
    },
  }
}

describe("a held project's frozen population", () => {
  it("is kept without eess-ts's own collection, for each of the six builders eess-ts caches", () => {
    const { p } = held({
      '/src/a.ts':
        'export function f() { g() }\nexport class C { m() { return 1 } }\nexport interface I { x: number }\n',
      '/src/b.tsx': 'export const v = () => <div/>\n',
    })
    const made = [calls(p), classes(p), functions(p), jsxElements(p), modules(p), types(p)]
    const collections = countCollections(made)
    // Each population frozen by a first rule, then read by a second and by `subjects()`.
    const found = [
      calls(p).should().notExist().violations().length,
      classes(p).should().notExist().violations().length,
      functions(p).should().notExist().violations().length,
      jsxElements(p).should().notExist().violations().length,
      modules(p).should().notExist().violations().length,
      types(p).should().notExist().violations().length,
    ]
    const again = [calls(p), classes(p), functions(p), jsxElements(p), modules(p), types(p)].map(
      (b) => b.should().notExist().violations().length,
    )
    const subjects = [
      calls(p).subjects(),
      classes(p).subjects(),
      functions(p).subjects(),
      modules(p).subjects(),
      types(p).subjects(),
    ].map((s) => s.length)
    // Not vacuous: every population holds elements, and the rules read them.
    expect(found).toEqual([1, 1, 3, 1, 2, 1])
    expect(again).toEqual(found)
    expect(subjects).toEqual([1, 1, 3, 2, 1])
    expect(collections.count).toBe(0)
  })

  it("names a class and a type in a file the engine's walk does not rebuild by their spans (finding 4910)", () => {
    // A directive in a namespace inside a function: a form the engine's walk does not rebuild
    // (finding 4940 made it rebuild the namespace itself).
    const { p } = held({
      '/src/n.ts':
        'export function outer() { namespace N { "use strict"; y; z } h() }\n' +
        '/** doc */\n@dec() export class K { m() {} }\nexport type T = { a: 1 };\ninterface I {}\n',
    })
    const collections = countCollections([classes(p), types(p)])
    const found = [classes(p), types(p)].map((b) => b.should().notExist().violations().length)
    const again = [classes(p), types(p)].map((b) => b.should().notExist().violations().length)
    expect(found).toEqual([1, 2])
    expect(again).toEqual(found)
    expect(collections.count).toBe(0)
  })

  it("throws ts-morph's own error for a node the caller's project forgot since, collecting nothing", () => {
    const { tsm, p } = held({ '/src/a.ts': 'export function f() { eval("x") }' })
    const collections = countCollections([functions(p)])
    const run = (): number => functions(p).should().notContain(call('eval')).violations().length
    tsm.forgetNodesCreatedInBlock(() => {
      expect(run()).toBe(1)
    })
    expect(() => run()).toThrow(/removed or forgotten/)
    resetProjectCache()
    expect(run()).toBe(1)
    expect(collections.count).toBe(0)
  })
})
