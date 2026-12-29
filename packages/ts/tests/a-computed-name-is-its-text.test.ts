import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { call, classes, functions, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1161: a member's computed name is its text from `[` to `]`, with the spaces and the comments in it,
 * in what a rule selects by, in a finding's message and in the identity a baseline knows it by. Each was
 * told from the expression alone, so the first four members of `K` had the fifth one's name. The expected
 * names are 0.16.0's.
 */
const TEXT = `const X = Symbol('x')
export class K {
  [/* why */ X]() { return eval('1') }
  [ X ]: () => number = () => eval('2')
  get [X /* after */]() { return eval('3') }
  static [ // a line
    X]() { return eval('4') }
  [X]() { return eval('5') }
}
export const o = {
  [/* a [ b */ X]() { return eval('6') },
}
export abstract class Overloaded {
  [X](a: string): void;
  [ X ](a: number): void;
  [/* it */ X](a: unknown): void { void a }
}
`
const MEMBERS = ['[/* why */ X]', '[ X ]', '[X /* after */]', '[ // a line\n    X]', '[X]']

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1161-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/a.ts'), TEXT)
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())
const p = () => project(join(dir, 'tsconfig.json'))

it('a rule selects a function by the text of its computed name, and its overloads are one', () => {
  const held = functions(p())
    .subjects()
    .map((f) => f.getName())
  expect(held).toEqual([
    'K.[/* why */ X]',
    'K.[ // a line\n    X]',
    'K.[X]',
    'K.get [X /* after */]',
    'K.[ X ]',
    'Overloaded.[/* it */ X]',
  ])
  const chosen = functions(p()).that().haveNameMatching(/why/).subjects()
  expect(chosen.map((f) => f.getName())).toEqual(['K.[/* why */ X]'])
})

it.each([
  ['functions()', () => functions(p()).that().haveNameMatching(/^K\./), MEMBERS],
  ['classes()', () => classes(p()).that().haveNameMatching(/^K$/), MEMBERS],
  ['modules()', () => modules(p()), [...MEMBERS, '[/* a [ b */ X]']],
])('a finding of %s is known by that text', (_, those, names) => {
  const found = those().should().notContain(call('eval')).violations()
  const holders = found.map((v) => String(v.identity).replace(/^.*\/src\/a\.ts::(K\.)?/, ''))
  expect(holders.sort()).toEqual(names.map((name) => `${name}::call to 'eval'#1`).sort())
})
