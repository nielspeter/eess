import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type SourceFile } from 'ts-morph'
import { definePredicate, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1152: the doc comment of a statement that opens with a parenthesis (a cast in JavaScript, a
 * licence before `(function () { … })()`) is the parenthesis's in TypeScript's tree, and was the
 * statement's here, or both's. Every accessor of such nodes is
 * `native/conformance/cases/ts-view/parenthesis-comments.json`.
 */
const FILES: Record<string, string> = {
  'cast.js':
    'export function f(node) {\n  /** @type {Element} */\n  (node).title = "a"\n  return node\n}\n',
  'licence.js': '/**\n * A licence.\n */\n(function () {\n  return 1\n})()\n',
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1152-'))
  mkdirSync(join(dir, 'src'))
  for (const [name, text] of Object.entries(FILES)) writeFileSync(join(dir, 'src', name), text)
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

it.each(Object.keys(FILES))(
  'the doc comment is the parenthesis’s, not the statement’s (%s)',
  (name) => {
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
    expect(seen).toEqual(nodesOf(tsm.createSourceFile('/f.js', FILES[name] ?? '')))
    const holds = seen.filter((n) => n.startsWith('JSDoc in ')).map((n) => n.split(':')[0])
    expect(new Set(holds)).toEqual(new Set(['JSDoc in ParenthesizedExpression']))
  },
)
