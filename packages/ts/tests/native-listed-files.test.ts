// A rule file that lists its project's files and reads only their paths
// (`p.getSourceFiles().map((f) => f.getFilePath())`) asks the engine for no file's view: the views of
// a list's files are asked when the caller first reads more of one of them than its path (finding
// 6149: a second adopter's explain run spent most of its native overhead on views it never read).
// Once asked, each file of the list is its `SourceFile` as before: a view where the engine sends one,
// ts-morph's own where it sends none (finding 4923), and, as ts-morph's, the very object its nodes'
// `getSourceFile()` and a second `getSourceFiles()` hand.
import { describe, it, expect, afterEach, beforeAll, afterAll, vi } from 'vitest'
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'
import { Views } from '../src/native-view.js'
import type { SourceFile } from 'ts-morph'
import { sentDuring } from './support/sent-to-engine.js'

// A directive in a namespace inside a function: a form the engine's walk does not rebuild, so the
// engine sends no view of the file (as in `native-unbuilt-view.test.ts`).
const UNBUILT = 'export function outer() { namespace N { "use strict"; y; z } h(1) }\n'
const BUILT = 'import { outer } from "./n"\nexport function f() { outer() }\nexport const g = 1\n'

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-listed-files-'))
  mkdirSync(join(dir, 'src'))
  writeFileSync(join(dir, 'src/a.ts'), BUILT)
  writeFileSync(join(dir, 'src/n.ts'), UNBUILT)
  writeFileSync(
    join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
  )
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
  it('reading only their paths asks for no view', () => {
    const fetched = vi.spyOn(Views.prototype, 'fetchPaths')
    const files = project(join(dir, 'tsconfig.json')).getSourceFiles()
    const paths = files.map((f) => f.getFilePath())
    expect(paths.map((p) => p.slice(dir.length))).toEqual(['/src/a.ts', '/src/n.ts'])
    expect(files.map((f) => f.getBaseName())).toEqual(['a.ts', 'n.ts'])
    expect(fetched).not.toHaveBeenCalled()
  })

  it('reading more asks for the views, and each file is its SourceFile, viewed or not', () => {
    const fetched = vi.spyOn(Views.prototype, 'fetchPaths')
    const p = project(join(dir, 'tsconfig.json'))
    const files = p.getSourceFiles()
    const a = at(files, '/src/a.ts')
    const n = at(files, '/src/n.ts')
    expect(a.getStatements().map((s) => s.getKindName())).toEqual([
      'ImportDeclaration',
      'FunctionDeclaration',
      'VariableStatement',
    ])
    expect(fetched).toHaveBeenCalled()
    expect(n.getKindName()).toBe('SourceFile')
    expect(n.getStatements().map((s) => s.getKindName())).toEqual(['FunctionDeclaration'])
    // The list's own objects, as ts-morph hands them: from a node, and from the list again.
    expect(a.getStatements()[1]?.getSourceFile()).toBe(a)
    const again = p.getSourceFiles()
    expect(at(again, '/src/a.ts')).toBe(a)
    expect(at(again, '/src/n.ts')).toBe(n)
  })
})

describe("a project's files are listed once, as ts-morph read a project once (bug 0705)", () => {
  /** The requests of `run` that ask for a project's files. */
  const listings = (run: () => void): number =>
    sentDuring(run).filter((r) => r.includes('"projectFiles"')).length

  it('a second getSourceFiles() of one project asks the engine for no listing', () => {
    const p = project(join(dir, 'tsconfig.json'))
    expect(listings(() => p.getSourceFiles())).toBe(1)
    expect(listings(() => p.getSourceFiles())).toBe(0)
  })

  it('a file added after project() is listed after resetProjectCache(), not before', () => {
    const added = join(dir, 'src/added.ts')
    const p = project(join(dir, 'tsconfig.json'))
    const before = p.getSourceFiles().length
    writeFileSync(added, 'export const added = 1\n')
    try {
      expect(p.getSourceFiles()).toHaveLength(before)
      resetProjectCache()
      expect(project(join(dir, 'tsconfig.json')).getSourceFiles()).toHaveLength(before + 1)
    } finally {
      rmSync(added)
    }
  })
})
