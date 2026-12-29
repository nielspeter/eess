import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { Project, type Node, type SourceFile } from 'ts-morph'
import {
  classes,
  comment,
  definePredicate,
  modules,
  moduleNotContain,
  project,
} from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1151: a line comment that ends in a space or a tab was no comment of the node after it, and
 * could be missing from the walk, so a function that looks for comments was told there is none. Every
 * accessor of such nodes is `native/conformance/cases/ts-view/line-comments.json`.
 */
const TEXT =
  '// TODO at the head \nexport const a = 1\n/** its doc */\n// TODO between\t\nexport function f(): number {\n  // TODO in the body \n  return 1\n}\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1151-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/a.ts'), TEXT)
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** What a function that looks for comments finds: before which node, and the comment. */
const commentsOf = (f: SourceFile): string[] =>
  f
    .getStatements()
    .flatMap((s: Node) => [s, ...s.getDescendants()])
    .flatMap((n) => n.getLeadingCommentRanges().map((r) => `${n.getKindName()}: ${r.getText()}`))

it('a line comment that ends in a space is the comment of the node after it', () => {
  let found: string[] = []
  let nodes: string[] = []
  const look = definePredicate<SourceFile>('hold a TODO', (f) => {
    found = commentsOf(f)
    nodes = f.getDescendants().map((n) => `${n.getKindName()} ${n.getText()}`)
    return found.some((c) => c.includes('TODO'))
  })
  const p = project(join(dir, 'tsconfig.json'))
  expect(modules(p).that().satisfy(look).should().notExist().violations()).toHaveLength(1)
  const its = new Project({ useInMemoryFileSystem: true }).createSourceFile('/f.ts', TEXT)
  expect(found).toEqual(commentsOf(its))
  expect(nodes).toEqual(its.getDescendants().map((n) => `${n.getKindName()} ${n.getText()}`))
  expect(new Set(found.map((c) => c.replace(/^\w+: /, '').trim()))).toEqual(
    new Set(['// TODO at the head', '/** its doc */', '// TODO between', '// TODO in the body']),
  )
})

/**
 * What eess's own `comment()` finds. The seven places are two comments in a row, and what 0.16.0 knows
 * the second by, which is the same whichever of the two ends in a space.
 */
describe('eess’s own comment(), where a line comment ends in a space', () => {
  const PLACES: Record<string, [holder: string, text: (first: string, todo: string) => string]> = {
    'before a statement': [
      'f',
      (a, b) => `function f(a) {\n  // y${a}\n  // TODO x${b}\n  h(a)\n}\n`,
    ],
    'before a top statement': [
      'VariableStatement',
      (a, b) => `g()\n// y${a}\n// TODO x${b}\nexport const k = 1\n`,
    ],
    'before a brace': ['f', (a, b) => `function f(a) {\n  g(a) // y${a}\n  // TODO x${b}\n}\n`],
    'between statements': [
      'f',
      (a, b) => `function f(a) {\n  g(a) // y${a}\n  // TODO x${b}\n  h(a)\n}\n`,
    ],
    'at the end of a file': ['EndOfFileToken', (a, b) => `g()\n// y${a}\n// TODO x${b}\n`],
    'in an object': [
      'PropertyAssignment',
      (a, b) => `const o = {\n  a: 1, // y${a}\n  // TODO x${b}\n  b: 2\n}\n`,
    ],
    'in a class': ['K', (a, b) => `class K {\n  // y${a}\n  // TODO x${b}\n  m() {}\n}\n`],
  }
  const ENDS: [string, string][] = [
    ['', ''],
    [' ', ''],
    ['', '\t'],
    [' ', ' '],
  ]
  let own = ''
  beforeAll(() => {
    own = mkdtempSync(join(tmpdir(), 'eess-1151-own-'))
    mkdirSync(join(own, 'src'))
    Object.values(PLACES).forEach(([, text], place) => {
      ENDS.forEach((ends, i) => {
        writeFileSync(join(own, `src/p${String(place)}-${String(i)}.ts`), text(...ends))
      })
    })
    const value = (space: string) => `\n  // TODO the real size${space}\n  1\n`
    writeFileSync(join(own, 'src/size.ts'), `export class K {\n  size =${value(' ')}}\n`)
    writeFileSync(join(own, 'src/value.ts'), `export const size =${value(' ')}`)
    writeFileSync(join(own, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  })
  afterAll(() => rmSync(own, { recursive: true, force: true }))
  const p = () => project(join(own, 'tsconfig.json'))

  it('finds the comment before a property’s value and before a constant’s', () => {
    const inClass = classes(p()).that().resideInFile('**/size.ts')
    const found = inClass.should().notContain(comment(/TODO/)).violations()
    expect(found.map((v) => v.message)).toEqual(['K contains comment matching /TODO/ at line 3'])
    const inModule = modules(p()).that().resideInFile('**/value.ts')
    const scoped = inModule
      .should()
      .satisfy(moduleNotContain(comment(/TODO/), { scopeToModule: true }))
    expect(scoped.violations().map((v) => [basename(v.file), v.line])).toEqual([['value.ts', 2]])
  })

  it.each(Object.entries(PLACES).map(([name, [holder]], i) => [name, holder, i] as const))(
    'knows a finding by its node, whichever comment of two ends in a space (%s)',
    (_, holder, place) => {
      const those = modules(p())
        .that()
        .resideInFile(`**/p${String(place)}-*.ts`)
      const found = those.should().notContain(comment(/TODO/)).violations()
      expect(found.map((v) => String(v.identity).replace(/^.*\/src\/p\d-/, ''))).toEqual(
        ENDS.map((__, i) => `${String(i)}.ts::${holder}::comment matching /TODO/#1`),
      )
    },
  )
})
