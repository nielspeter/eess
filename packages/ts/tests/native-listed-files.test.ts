// A rule file that lists its project's files and reads only their paths
// (`p.getSourceFiles().map((f) => f.getFilePath())`) asks the engine for no file's view: the views of
// a list's files are asked when the caller first reads more of one of them than its path (finding
// 6149: a second adopter's explain run spent most of its native overhead on views it never read).
// Once asked, each file of the list is its `SourceFile` as before: its view, or, in a project with a
// file the engine sends no view of (finding 4923), ts-morph's own, every file of it (bug 1144: a view
// beside ts-morph's node made one file two objects); and, as ts-morph's, the very object its nodes'
// `getSourceFile()` and a second `getSourceFiles()` hand.
import { describe, it, expect, afterEach, beforeAll, afterAll, vi } from 'vitest'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'
import { isNativeView, Views } from '../src/native-view.js'
import { SourceFile } from 'ts-morph'

// A directive in a namespace inside a function: a form the engine's walk does not rebuild, so the
// engine sends no view of the file (as in `native-unbuilt-view.test.ts`).
const UNBUILT = 'export function outer() { namespace N { "use strict"; y; z } h(1) }\n'
const READ = 'export function outer() { h(1) }\n'
const BUILT = 'import { outer } from "./n"\nexport function f() { outer() }\nexport const g = 1\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-listed-files-'))
  for (const [name, n] of [
    ['read', READ],
    ['unread', UNBUILT],
  ] as const) {
    mkdirSync(join(dir, name, 'src'), { recursive: true })
    writeFileSync(join(dir, name, 'src/a.ts'), BUILT)
    writeFileSync(join(dir, name, 'src/n.ts'), n)
    writeFileSync(
      join(dir, name, 'tsconfig.json'),
      JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
    )
  }
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => {
  resetProjectCache()
  vi.restoreAllMocks()
})

/** The file of `files` at `name`. */
const at = (files: SourceFile[], name: string): SourceFile => {
  const f = files.find((x) => x.getFilePath().endsWith(name))
  if (f === undefined) throw new Error(`no ${name} in the list`)
  return f
}

describe("a project's files, listed outside any rule (finding 6149)", () => {
  for (const name of ['read', 'unread'] as const) {
    it(`reading only their paths asks for no view, in a project eess reads ${name === 'read' ? 'whole' : 'but for one file'}`, () => {
      const fetched = vi.spyOn(Views.prototype, 'fetchPaths')
      const files = project(join(dir, name, 'tsconfig.json')).getSourceFiles()
      const paths = files.map((f) => f.getFilePath())
      expect(paths.map((p) => p.slice(join(dir, name).length))).toEqual(['/src/a.ts', '/src/n.ts'])
      expect(files.map((f) => f.getBaseName())).toEqual(['a.ts', 'n.ts'])
      expect(fetched).not.toHaveBeenCalled()
    })
  }

  it('reading more asks for the views, and each file is its SourceFile', () => {
    const fetched = vi.spyOn(Views.prototype, 'fetchPaths')
    const { a, n } = readMore('read')
    expect(fetched).toHaveBeenCalled()
    for (const f of [a, n]) expect(isNativeView(f)).toBe(true)
  })

  it("a file eess builds no view of has every file be ts-morph's own SourceFile, and no view is asked", () => {
    const fetched = vi.spyOn(Views.prototype, 'fetchPaths')
    const { a, n } = readMore('unread')
    expect(fetched).not.toHaveBeenCalled()
    for (const f of [a, n]) expect(f).toBeInstanceOf(SourceFile)
    for (const f of [a, n]) expect(isNativeView(f)).toBe(false)
  })
})

/** The two files of a project's list, read past their paths: what holds of them whichever tree they are of. */
function readMore(name: 'read' | 'unread'): { a: SourceFile; n: SourceFile } {
  const p = project(join(dir, name, 'tsconfig.json'))
  const files = p.getSourceFiles()
  const a = at(files, '/src/a.ts')
  const n = at(files, '/src/n.ts')
  expect(a.getStatements().map((s) => s.getKindName())).toEqual([
    'ImportDeclaration',
    'FunctionDeclaration',
    'VariableStatement',
  ])
  expect(n.getKindName()).toBe('SourceFile')
  expect(n.getStatements().map((s) => s.getKindName())).toEqual(['FunctionDeclaration'])
  // The list's own objects, as ts-morph hands them: from a node, and from the list again.
  expect(a.getStatements()[1]?.getSourceFile()).toBe(a)
  const again = p.getSourceFiles()
  expect(at(again, '/src/a.ts')).toBe(a)
  expect(at(again, '/src/n.ts')).toBe(n)
  return { a, n }
}
