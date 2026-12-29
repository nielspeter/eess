import { afterAll, afterEach, beforeAll, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Project } from 'ts-morph'
import { call, functions, modules, project, type ArchProject } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1163: a file the parser gave up on was judged as an empty one, so `✓ … 0 failing` stood over code no
 * rule had looked into. Its project is refused now, as one with a file that cannot be opened is (bug
 * 0910): each such file by its line, and how to have the rules judged without it.
 */
const BROKEN: Record<string, string> = {
  'a function with no body': 'export const a = function f(): void;',
  'a name that is missing': 'const = 1',
  'a value that is missing': 'const a = ;',
  'an open parenthesis': 'function g( { return 1 }',
  'an open string': "const s = 'unclosed",
  'a half-written line': 'export const b = 1 +',
  'a brace too many': '}',
  'an open type': 'type T = {',
}

let dir = ''
const write = (name: string, files: Record<string, string>, config: object = {}): string => {
  mkdirSync(join(dir, name, 'src/broken'), { recursive: true })
  for (const [file, text] of Object.entries(files)) writeFileSync(join(dir, name, file), text)
  const tsconfig = join(dir, name, 'tsconfig.json')
  writeFileSync(tsconfig, JSON.stringify({ include: ['src'], ...config }))
  return tsconfig
}
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1163-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** What a rule over `p` says: its refusal, or how many findings it has. */
const said = (p: ArchProject): string => {
  try {
    return String(modules(p).should().notContain(call('eval')).violations().length)
  } catch (error) {
    return error instanceof Error ? error.message : String(error)
  }
}

it.each(Object.entries(BROKEN))('a project that holds %s is refused, by the line', (name, line) => {
  const p = project(write(name, { 'src/a.ts': `eval('1')\n${line}\n` }))
  const refusal = said(p)
  expect(refusal).toContain('source-file-not-read')
  expect(refusal).toMatch(/\/src\/a\.ts:[123]: \S/)
  expect(refusal).toContain('No rule was judged')
  expect(() => functions(p).subjects()).toThrow('source-file-not-read')
})

it('names each such file at once, the first ten by name', () => {
  const files: Record<string, string> = { 'src/a.ts': '' }
  for (let i = 0; i < 12; i++) files[`src/broken/b${String(i)}.ts`] = 'const = 1\n'
  const refusal = said(project(write('twelve', files)))
  expect(refusal).toContain('12 source files')
  expect(refusal.match(/\/broken\/b\d+\.ts:1: /g)).toHaveLength(10)
  expect(refusal).toContain('and 2 more')
})

it('is judged with the file left out as the refusal says, and refused where an import brings it back', () => {
  const broken = { 'src/broken/b.ts': 'const = 1\n', 'src/a.ts': "eval('1')\n" }
  const out = { exclude: ['src/broken'] }
  expect(said(project(write('left out', broken, out)))).toBe('1')
  const brought = { ...broken, 'src/a.ts': "import './broken/b'\neval('1')\n" }
  expect(said(project(write('brought back', brought, out)))).toContain('/broken/b.ts:1: ')
})

it('a stylesheet an import leads to refuses nothing', () => {
  const files = {
    'src/a.css': '.a { color: red }\n',
    'src/a.ts': "import css from './a.css?raw'\neval(css)\n",
  }
  const options = { compilerOptions: { module: 'esnext', moduleResolution: 'bundler' } }
  expect(said(project(write('stylesheet', files, options)))).toBe('1')
})

it('a ts-morph project the caller made is refused too, by its own way out', () => {
  const made = new Project({ useInMemoryFileSystem: true })
  made.createSourceFile('/a.ts', "eval('1')\nconst = 1\n")
  const p: ArchProject = {
    tsConfigPath: '/tsconfig.json',
    _project: made,
    getSourceFiles: () => made.getSourceFiles(),
  }
  expect(said(p)).toMatch(/\/a\.ts:2: .*removeSourceFile/s)
})
