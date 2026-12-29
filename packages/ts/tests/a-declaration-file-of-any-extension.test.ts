import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { collectFunctions, comment, functions, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1160: in a `.d.cts` or `.d.mts` file, and one for another kind of file (`style.d.css.ts`), an
 * exported function and a class's methods have no body and no `declare`, as in a `.d.ts` file.
 * `functions()` held none of them. What is expected is 0.16.0's.
 */
const NAMES = ['a.d.ts', 'a.d.cts', 'a.d.mts', 'a.d.css.ts']
const TEXT = `/** TODO one */
export function f(a: string): number
export function over(a: string): void
export function over(a: number): void
declare function g(): void
export class K {
  constructor(a: string)
  // TODO two
  m(a: string): number
}
`

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1160-'))
  mkdirSync(join(dir, 'src'))
  for (const name of [...NAMES, 'plain.ts']) writeFileSync(join(dir, 'src', name), TEXT)
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

it('a file that is no declaration file holds only what is declared so', () => {
  const plain = functions(project(join(dir, 'tsconfig.json')))
    .that()
    .resideInFile('**/plain.ts')
  expect(plain.subjects().map((f) => f.getName())).toEqual(['g'])
})

describe.each(NAMES)('in %s', (name) => {
  const p = () => project(join(dir, 'tsconfig.json'))
  const held = () => functions(p()).that().resideInFile(`**/${name}`)

  it('collectFunctions() finds them in a file it is handed', () => {
    const file = p()
      .getSourceFiles()
      .find((f) => f.getBaseName() === name)
    const found = file === undefined ? [] : collectFunctions(file)
    expect(found.map((f) => f.getName())).toEqual(['f', 'over', 'over', 'g', 'K.m'])
  })

  it('functions() holds each function and method, and finds what is forbidden in them', () => {
    expect(
      held()
        .subjects()
        .map((f) => f.getName()),
    ).toEqual(['f', 'over', 'over', 'g', 'K.m'])
    const found = held().should().notContain(comment(/TODO/)).violations()
    expect(found.map((v) => v.message)).toEqual([
      'f contains comment matching /TODO/ at line 1',
      'K.m contains comment matching /TODO/ at line 8',
    ])
  })
})
