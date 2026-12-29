// A type a rule's own function asks for is one object however it came by it, as ts-morph's was
// before 1.0 (bug 1146): `getType()` of two variables of one class, a base type, an array's element
// and a union's member are compared with `===` and kept in a `Set`. What is pinned is what
// eess-ts 0.16.0 answered, also where it answered two objects.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'
import { SyntaxKind, type SourceFile, type Type } from 'ts-morph'
import { definePredicate } from '@nielspeter/eess'
import { classes, modules } from '../src/index.js'
import { project, resetProjectCache } from '../src/core/project.js'

const TEXT = `export class Base {}
export class K extends Base { p = 1 }
export const k = new K()
export const l: K = k
export const ks: K[] = [k], more: K[] = [l]
export const u: K | undefined = k
export const s = 'a' as string, t = 'b' as string
export const x = 'x' as const, y = 'x' as const
export const o: { a: number } = { a: 1 }, q: { a: number } = { a: 1 }
export type Alias = K | number
export const a1: Alias = 1, a2: Alias = 2
export function f(p: K): K { return p }
export const g = <T extends K>(v: T, w: T): T => v
`

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-one-type-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/a.ts'), TEXT)
  writeFileSync(
    join(dir, 'src/b.ts'),
    "import { K } from './a'\nexport const other = new K()\nexport const n = 1 as number\n",
  )
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({
      compilerOptions: { strict: true, module: 'esnext', moduleResolution: 'bundler' },
      include: ['src'],
    }),
  )
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** The type of the variable `name` of `f`. */
const typeOf = (f: SourceFile, name: string): Type | undefined =>
  f
    .getVariableDeclarations()
    .find((d) => d.getName() === name)
    ?.getType()

/** Two roads to a type, and whether eess-ts 0.16.0 answered one object. */
const ROADS: Record<string, [one: boolean, (f: SourceFile) => (Type | undefined)[]]> = {
  'two variables of one class': [true, (f) => [typeOf(f, 'k'), typeOf(f, 'l')]],
  "the class's own type": [true, (f) => [f.getClass('K')?.getType(), typeOf(f, 'k')]],
  'a return type': [true, (f) => [f.getFunctions()[0]?.getReturnType(), typeOf(f, 'k')]],
  "a parameter's": [
    true,
    (f) => [f.getFunctions()[0]?.getParameters()[0]?.getType(), typeOf(f, 'k')],
  ],
  'a base type': [
    true,
    (f) => [typeOf(f, 'k')?.getBaseTypes()[0], f.getClass('K')?.getBaseTypes()[0]],
  ],
  "an array's element": [true, (f) => [typeOf(f, 'ks')?.getArrayElementType(), typeOf(f, 'k')]],
  'two arrays of one class': [true, (f) => [typeOf(f, 'ks'), typeOf(f, 'more')]],
  'a type argument': [true, (f) => [typeOf(f, 'ks')?.getTypeArguments()[0], typeOf(f, 'k')]],
  "a union's member": [
    true,
    (f) => [
      typeOf(f, 'u')
        ?.getUnionTypes()
        .find((t) => t.isClass()),
      typeOf(f, 'k'),
    ],
  ],
  'a union without its undefined': [
    true,
    (f) => [typeOf(f, 'u')?.getNonNullableType(), typeOf(f, 'k')],
  ],
  'two strings': [true, (f) => [typeOf(f, 's'), typeOf(f, 't')]],
  'two literals of one text': [true, (f) => [typeOf(f, 'x'), typeOf(f, 'y')]],
  'two variables of one alias': [true, (f) => [typeOf(f, 'a1'), typeOf(f, 'a2')]],
  'a type parameter': [
    true,
    (f) => {
      const given = f.getDescendantsOfKind(SyntaxKind.ArrowFunction)[0]?.getParameters() ?? []
      return [given[0]?.getType(), given[1]?.getType()]
    },
  ],
  // Two in TypeScript itself: compare what they are (`getText()`), not that they are one.
  'two object types written alike': [false, (f) => [typeOf(f, 'o'), typeOf(f, 'q')]],
}

describe('a type is one object', () => {
  it.each(Object.entries(ROADS))('by %s, in one call', (_, [one, roads]) => {
    let asked: (Type | undefined)[] = []
    const look = definePredicate<SourceFile>('be looked at', (f) => {
      asked = roads(f)
      return true
    })
    const p = project(join(dir, 'tsconfig.json'))
    modules(p)
      .that()
      .resideInFile('**/a.ts')
      .and()
      .satisfy(look)
      .should()
      .notImportFrom('**/nowhere/**')
      .violations()
    const [a, b] = asked
    expect({ found: [a, b].map((t) => t?.getText() !== undefined), one: a === b }).toEqual({
      found: [true, true],
      one,
    })
  })

  it('across two files, two functions, two rules and what is read outside a rule', () => {
    const p = project(join(dir, 'tsconfig.json'))
    const kept = new Set<Type>()
    const collect = definePredicate<SourceFile>('be collected', (f) => {
      const type = typeOf(f, 'k')
      if (type !== undefined) kept.add(type)
      return true
    })
    const known = definePredicate<SourceFile>('declare one of a collected type', (f) =>
      f.getVariableDeclarations().some((d) => kept.has(d.getType())),
    )
    const lines = (vs: readonly { file: string }[]) => vs.map((v) => v.file.slice(dir.length))
    const both = modules(p).that().satisfy(collect).and().satisfy(known).should().notExist()
    expect(lines(both.violations())).toEqual(['/src/a.ts', '/src/b.ts'])
    const later = modules(p).that().satisfy(known).should().notExist()
    expect(lines(later.violations())).toEqual(['/src/a.ts', '/src/b.ts'])
    const K = classes(p)
      .subjects()
      .find((c) => c.getName() === 'K')
    expect(K && kept.has(K.getType())).toBe(true)
    const listed = p.getSourceFiles().find((f) => f.getBaseName() === 'a.ts')
    expect(listed && kept.has(typeOf(listed, 'l') ?? listed.getType())).toBe(true)
  })
})
