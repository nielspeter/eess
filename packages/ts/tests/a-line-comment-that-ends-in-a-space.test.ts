import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project, type Node, type SourceFile } from 'ts-morph'
import { definePredicate, modules, project } from '../src/index.js'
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
