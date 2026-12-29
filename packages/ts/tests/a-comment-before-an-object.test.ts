import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type SourceFile } from 'ts-morph'
import { definePredicate, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1153: which nodes TypeScript gives a doc comment on the line before them. An object literal, a
 * `default:` and the one parameter of `x => 1` have none, and had one here; the body of a function, a
 * block, has one, and had none. Every accessor of such nodes is
 * `native/conformance/cases/ts-view/comments-before-nodes.json`.
 */
const DOC = '/** @type {const} */'
const FILES: Record<string, [text: string, holds: string[]]> = {
  'object.js': [`export const target = (\n  ${DOC}\n  { auto: 'auto' }\n)\n`, []],
  'default.js': [`switch (a) {\n  case 1:\n    b()\n  ${DOC}\n  default:\n}\n`, []],
  'parameter.js': [`export const all = a.map(\n  ${DOC}\n  x => x.b)\n`, ['ArrowFunction']],
  'body.js': [`export const own = () =>\n  ${DOC}\n  { return 1 }\n`, ['Block']],
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1153-'))
  mkdirSync(join(dir, 'src'))
  for (const [name, [text]] of Object.entries(FILES)) writeFileSync(join(dir, 'src', name), text)
  const compilerOptions = { allowJs: true, module: 'esnext', moduleResolution: 'bundler' }
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions, include: ['src'] }))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** Each node a function finds, and what holds it. */
const nodesOf = (f: SourceFile): string[] =>
  f
    .getDescendants()
    .map((n) => `${n.getKindName()} in ${String(n.getParent()?.getKindName())}: ${n.getText()}`)

it.each(Object.entries(FILES))(
  'a doc comment is in the nodes TypeScript has it in, and no other (%s)',
  (name, [text, holds]) => {
    let seen: string[] = []
    const look = definePredicate<SourceFile>('be looked at', (f) => {
      seen = nodesOf(f)
      return true
    })
    const one = modules(project(join(dir, 'tsconfig.json')))
      .that()
      .resideInFile(`**/${name}`)
    one.and().satisfy(look).should().notImportFrom('**/nowhere/**').violations()
    const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions: { allowJs: true } })
    expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.js', text)))
    const holders = seen.flatMap((n) => /^JSDoc in (\w+):/.exec(n)?.[1] ?? [])
    expect(holders).toEqual(holds)
  },
)
