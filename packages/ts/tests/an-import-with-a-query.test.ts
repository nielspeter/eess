import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { functions, isString, modules, project } from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1168: `./a.css?raw` led to `a.css`, where `./a.css` leads to no file, so a stylesheet was a source of
 * the project. An import with a query leads where the same import without it does: to a worker, which is
 * code that runs, and to no stylesheet. And it is found by its text as well as by its path.
 */
/** Each import, with the mark a bundler reads and TypeScript does not. */
const IMPORTS = [
  ['./worker.js', '?worker'],
  ['./no-extension', '?worker'],
  ['../src/part.js', '#one'],
  ['@/by-path.js', '?raw&inline'],
  ['library', '?x'],
  ['typed', '?x#y'],
  ['./C#/named.js', '?x'],
  ['./a.css', '?raw'],
  ['./t.txt', '?raw'],
  ['./d.json', '?raw'],
  ['./icons.svg', '#home'],
  ['./LICENSE', '?raw'],
  ['#internal/internal.js', '?x'],
] as const
/** The module of all of them, of a type, a star and one imported when it is asked for. */
const uses = (marked: boolean) =>
  [
    ...IMPORTS.map(([name, mark], i) => `import x${String(i)} from '${name}${marked ? mark : ''}'`),
    `import type { Z } from './type.js${marked ? '?x' : ''}'`,
    `export * from './star.js${marked ? '?x' : ''}'`,
    `export const all: Z = [${IMPORTS.map((_, i) => `x${String(i)}`).join(', ')}]`,
    `export const later = import('./later.js${marked ? '?x' : ''}')`,
  ].join('\n')
const SOURCES = ['by-path', 'later', 'named', 'part', 'star', 'type', 'uses', 'worker']
const CODE = 'export default 1\nexport type Z = unknown\nexport function one() {\n  return 1\n}\n'
const FILES: Record<string, string> = {
  ...Object.fromEntries(
    ['by-path', 'internal', 'later', 'no-extension', 'part', 'star', 'type', 'worker'].map(
      (name) => [`src/${name}.ts`, CODE],
    ),
  ),
  // A folder with the mark in its name, and a file named as what stands before it.
  'src/C#/named.ts': CODE,
  'src/C.ts': CODE,
  ...Object.fromEntries(['a.css', 't.txt', 'icons.svg', 'LICENSE'].map((n) => [`src/${n}`, CODE])),
  'src/d.json': '{ "a": 1 }',
  'node_modules/library/package.json': '{ "name": "library", "types": "index.d.ts" }',
  'node_modules/library/index.d.ts': CODE,
  'node_modules/@types/typed/package.json': '{ "name": "@types/typed", "types": "index.d.ts" }',
  'node_modules/@types/typed/index.d.ts': CODE,
  'package.json':
    '{ "name": "app", "type": "module", "imports": { "#internal/*.js": "./src/*.ts" } }',
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1168-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

/** The files the findings of `rule` stand in. */
const filesOf = (rule: { violations(): { file: string }[] }) =>
  rule
    .violations()
    .map((v) => basename(v.file))
    .sort()

describe.each([
  ['bundler', 'esnext'],
  ['node16', 'node16'],
  ['node10', 'esnext'],
  ['classic', 'esnext'],
])('under moduleResolution %s', (moduleResolution, module) => {
  /** The project whose imports hold the marks, or hold none. */
  const imported = (marked: boolean) => {
    const at = join(dir, moduleResolution, marked ? 'marked' : 'plain')
    const compilerOptions = {
      module,
      moduleResolution,
      noEmit: true,
      target: 'esnext',
      baseUrl: '.',
      paths: { '@/*': ['./src/*'] },
    }
    const config = JSON.stringify({ compilerOptions, files: ['src/uses.ts'] })
    const files = { ...FILES, 'src/uses.ts': uses(marked), 'tsconfig.json': config }
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(at, name)), { recursive: true })
      writeFileSync(join(at, name), text)
    }
    return project(join(at, 'tsconfig.json'))
  }

  it('an import with a query takes in the files the same import takes in without it', () => {
    const files = (marked: boolean) =>
      filesOf(modules(imported(marked)).should().resideInFile('**/nowhere/**'))
    const marked = files(true)
    expect(marked).toEqual(files(false))
    expect(marked).toEqual(expect.arrayContaining(SOURCES.map((name) => `${name}.ts`)))
    for (const none of ['a.css', 't.txt', 'icons.svg', 'LICENSE', 'C.ts']) {
      expect(marked).not.toContain(none)
    }
  })

  it('it is found by its path, and by its text', () => {
    const found = (glob: string) =>
      filesOf(
        modules(imported(true)).that().resideInFile('**/uses.ts').should().notImportFrom(glob),
      )
    expect(found('**/src/worker.ts')).toEqual(['uses.ts'])
    expect(found('./worker.js?worker')).toEqual(['uses.ts'])
    expect(found('**/src/C#/named.ts')).toEqual(['uses.ts'])
    expect(found('./a.css?raw')).toEqual(['uses.ts'])
    // A stylesheet is no source, and has a path all the same (bug 1189).
    expect(found('**/src/a.css')).toEqual(['uses.ts'])
    // A fragment as a query (`../src/part.js#one`).
    expect(found('../src/part*')).toEqual(['uses.ts'])
    expect(found('../src/part.js#one')).toEqual(['uses.ts'])
    expect(found('**/src/part.ts')).toEqual(['uses.ts'])
    expect(found('./icons.svg#home')).toEqual(['uses.ts'])
  })

  it("a package's own import, `#internal/x`, is found by its name with a mark and without", () => {
    const found = (marked: boolean, glob: string) =>
      filesOf(
        modules(imported(marked)).that().resideInFile('**/uses.ts').should().notImportFrom(glob),
      )
    for (const marked of [true, false]) {
      expect(found(marked, '#internal/*')).toEqual(['uses.ts'])
      // `imports` of package.json is read by these two alone.
      const read = moduleResolution === 'bundler' || moduleResolution === 'node16'
      expect(found(marked, '**/src/internal.ts')).toEqual(read ? ['uses.ts'] : [])
    }
  })

  it('a rule on types that meets a file TypeScript does not follow says how to take it in', () => {
    const rule = functions(imported(true)).should().haveReturnTypeMatching(isString())
    // TypeScript's program holds no `worker.ts`: `files` names `uses.ts` alone.
    expect(() => rule.violations()).toThrow(
      /src\/[a-z-]+\.ts:\d+\): the file is not in the program of .*tsconfig\.json: TypeScript follows no import that leads to it, .* Name the file in the `files` or `include` of its tsconfig/,
    )
  })
})
