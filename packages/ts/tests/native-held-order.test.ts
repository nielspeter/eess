// A project the caller built by hand is sent with the order its ts-morph project made its files in,
// which TypeScript's module resolution answers in (finding 5794). The native host reads it from
// ts-morph's private `_context.compilerFactory.getSourceFilePaths()`; where a ts-morph project does
// not have it (a release that renames it), the rule is declined by name, never judged in another
// order (finding 5959).
import { describe, it, expect } from 'vitest'
import { Project } from 'ts-morph'
import { functions } from '../src/index.js'
import type { ArchProject } from '../src/core/project.js'

function held(): { tsm: Project; p: ArchProject } {
  const tsm = new Project({ useInMemoryFileSystem: true })
  tsm.createSourceFile('/src/b.ts', 'export function b() { return 1 }\n')
  tsm.createSourceFile('/src/a.ts', "import { b } from './b'\nexport function a() { return b() }\n")
  return {
    tsm,
    p: {
      tsConfigPath: '/tsconfig.json',
      _project: tsm,
      getSourceFiles: () => tsm.getSourceFiles(),
    },
  }
}

/** `tsm`'s compiler factory, where ts-morph keeps the order it made its files in. */
function factoryOf(tsm: Project): object {
  const context: unknown = Reflect.get(tsm, '_context')
  const factory: unknown =
    typeof context === 'object' && context !== null
      ? Reflect.get(context, 'compilerFactory')
      : undefined
  if (typeof factory !== 'object' || factory === null) throw new Error('no compiler factory')
  return factory
}

const rule = (p: ArchProject) => functions(p).should().notExist()

describe('a project built by hand whose file order cannot be read', () => {
  it('is judged where ts-morph has its creation order (the control)', () => {
    const { p } = held()
    expect(
      rule(p)
        .violations()
        .map((v) => v.element)
        .sort(),
    ).toEqual(['a', 'b'])
  })

  it.each([
    ['missing', undefined],
    ['not iterable', () => 42],
  ])('is declined by name where the member is %s', (_, replaced) => {
    const { tsm, p } = held()
    Object.defineProperty(factoryOf(tsm), 'getSourceFilePaths', {
      value: replaced,
      configurable: true,
      writable: true,
    })
    expect(() => rule(p).violations()).toThrow(
      /eess-native declined rule .*\(value-not-data\): a project built by hand whose ts-morph project's file creation order cannot be read/,
    )
  })
})
