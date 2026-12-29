import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { dependOn, modules, not, onlyHaveTypeImportsFrom, project } from '../src/index.js'
import { importFrom, resideInFolder } from '../src/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1181: a glob written as the import is, `./legacy*`, is matched against the path that import leads to,
 * and matches none: `notImportFrom('./legacy*')` was green over every `import './legacy-api.js'`. It matches
 * as it did, and a rule that passes for that reason alone says so, with the glob to write.
 */
const FILES: Record<string, string> = {
  'src/ui/page.ts':
    "import { a } from './legacy-api.js'\nimport { b } from '../db/client.js'\nimport './page.css'\nimport { w } from './widgets/index.js'\nexport const page = [a, b, w]\n",
  'src/ui/list.ts': "import { a } from './legacy-api.js'\nexport const list = a\n",
  'src/ui/legacy-api.ts': 'export const a = 1\n',
  'src/ui/widgets/index.ts': 'export const w = 1\n',
  'src/ui/page.css': '',
  'src/db/client.ts': 'export const b = 1\n',
  'src/db/types.ts': "import type { page } from '../ui/page.js'\nexport type Page = typeof page\n",
  'src/app/(staff)/rota.ts': "import { s } from './shift.js'\nexport const r = s\n",
  'src/app/(staff)/shift.ts': 'export const s = 1\n',
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1181-'))
  const compilerOptions = { module: 'nodenext', moduleResolution: 'nodenext', types: [] }
  const files = {
    ...FILES,
    'package.json': '{ "type": "module" }',
    'tsconfig.json': JSON.stringify({ compilerOptions, include: ['src'] }),
  }
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Rule = { violations(): ArchViolation[] }
const messages = (rule: Rule) => rule.violations().map((v) => v.message)
/** The globs that a rule's one finding, about the rule itself, says to write. */
const told = (rule: Rule): string[] => {
  const found = rule.violations()
  expect(found.map((v) => v.message)).toEqual([
    expect.stringMatching(/ passes over the import it is written for: /),
  ])
  const [finding] = found
  // The glob to write is in the remedy, and in the message for a host that shows that alone.
  expect(finding?.message).toContain(finding?.suggestion)
  const globs = finding?.suggestion?.match(/"(?:[^"\\]|\\.)*"/g) ?? []
  return globs.slice(1).map((glob) => String(JSON.parse(glob)))
}
const should = () => modules(p).should()

describe('a rule that passes because its glob is not matched by the text says so', () => {
  it.each([
    ['./legacy*', ['**/legacy*', 'src/ui/legacy*']],
    ['./legacy-api.js', ['**/legacy-api.ts', 'src/ui/legacy-api.ts']],
    ['../db/**', ['**/db/**', 'src/db/**']],
    ['../db/*.js', ['**/db/*.ts', 'src/db/*.ts']],
    ['./widgets/**', ['**/widgets/**', 'src/ui/widgets/**']],
    ['./../db/client*', ['**/db/client*', 'src/db/client*']],
    // One with no name in it stands for the folder of the module, and `**/*` would be every import.
    ['./*.js', ['src/ui/*.ts']],
    ['./*', ['src/ui/*']],
    ['./s*', ['**/s*', 'src/app/\\(staff\\)/s*']],
  ])('%s', (glob, write) => {
    expect(told(should().notImportFrom(glob))).toEqual(write)
    // And each of them finds what was passed over.
    for (const other of write) {
      expect(messages(should().notImportFrom(other))).toContainEqual(
        expect.stringContaining(`which matches forbidden [${other}]`),
      )
    }
  })

  it('names the import, where it leads, and how many are passed over', () => {
    const [finding] = should().notImportFrom('./legacy*').violations()
    expect(finding?.message).toContain(
      'src/ui/list.ts:1 imports "./legacy-api.js", which leads to "src/ui/legacy-api.ts", and "./legacy*" is matched against that path and not against the text (2 imports are passed over so)',
    )
  })

  it('once for each glob, and no comment and no baseline takes it away', () => {
    const rule = should().notImportFrom('./legacy*', '../db/**', '**/nowhere/**')
    expect(messages(rule)).toHaveLength(2)
    expect(rule.violations().every((v) => v.bypassFilters === true)).toBe(true)
  })

  it('in every step that reads what a module imports', () => {
    const write = ['**/legacy*', 'src/ui/legacy*']
    expect(told(should().satisfy(onlyHaveTypeImportsFrom('./legacy*')))).toEqual(write)
    expect(told(modules(p).that().importFrom('./legacy*').should().notExist())).toEqual(write)
    expect(
      told(
        modules(p)
          .that()
          .satisfy(not(importFrom('!./legacy*')))
          .should()
          .notExist(),
      ),
    ).toHaveLength(2)
    // A `!` leaves out what it is written for: these pass over it as well.
    expect(told(should().onlyImportFrom('!./legacy*'))).toEqual(['!**/legacy*', '!src/ui/legacy*'])
  })
})

describe('nothing is said of a rule whose answer is the same by the text', () => {
  it('where the glob finds the import by its text, or there is none', () => {
    expect(messages(should().notImportFrom('./page.css'))).toEqual([
      expect.stringContaining('imports "./page.css" which matches forbidden'),
    ])
    expect(messages(should().notImportFrom('./gone*'))).toEqual([])
    expect(messages(should().notImportFrom('../../db/**'))).toEqual([])
  })

  it('where another glob of the rule answers for the import', () => {
    expect(messages(should().notImportFrom('./legacy*', '**/legacy*'))).toEqual([
      expect.stringContaining('which matches forbidden'),
      expect.stringContaining('which matches forbidden'),
    ])
    expect(messages(should().onlyImportFrom('./legacy*', '**/src/**'))).toEqual([])
    const ui = modules(p).that().resideInFile('**/ui/page.ts')
    expect(messages(ui.should().satisfy(dependOn('./legacy*', '**/db/**')))).toEqual([])
  })

  it('where the module is not one the rule is about', () => {
    const db = modules(p).that().resideInFolder('**/db/**')
    expect(messages(db.should().notImportFrom('./legacy*'))).toEqual([])
    const both = modules(p)
      .that()
      .satisfy(resideInFolder('**/db/**'))
      .and()
      .satisfy(importFrom('./legacy*'))
    expect(messages(both.should().notExist())).toEqual([])
  })

  it('where the step ignores the import, being of a type', () => {
    const db = () => modules(p).that().resideInFolder('**/db/**')
    expect(told(db().should().notImportFrom('../ui/*'))).toHaveLength(2)
    const ignored = db().should().notImportFromWithOptions(['../ui/*'], { ignoreTypeImports: true })
    expect(messages(ignored)).toEqual([])
    expect(messages(db().should().satisfy(onlyHaveTypeImportsFrom('../ui/*')))).toEqual([])
  })
})

it('a rule that reports the import already has the glob to write in that finding', () => {
  const list = () => modules(p).that().resideInFile('**/list.ts')
  const suggested = [
    expect.stringContaining('write "**/legacy*", or "src/ui/legacy*" for that folder alone'),
  ]
  const only = list().should().onlyImportFrom('./legacy*').violations()
  expect(only.map((v) => v.message)).toEqual([
    expect.stringContaining('which does not match any of [./legacy*]'),
  ])
  expect(only.map((v) => v.suggestion)).toEqual(suggested)
  const depends = list().should().satisfy(dependOn('./legacy*')).violations()
  expect(depends.map((v) => v.suggestion)).toEqual(suggested)
})

it('an import of a folder, of a name with no extension and of another package has a glob to write', () => {
  const at = join(dir, 'repository')
  const files = {
    '.git/HEAD': '',
    'packages/shared/src/clock.ts': 'export const c = 1\n',
    'packages/app/src/widgets/index.ts': 'export const w = 1\n',
    'packages/app/src/legacy.ts': 'export const l = 1\n',
    'packages/app/src/user.service.ts': 'export const u = 1\n',
    'packages/app/config.ts': 'export const o = 1\n',
    'packages/app/src/given.d.ts': 'export declare const g: number\n',
    'packages/app/src/main.ts':
      "import { c } from '../../shared/src/clock'\nimport { w } from './widgets'\nimport { l } from './legacy'\nimport { u } from './user.service.js'\nimport { g } from './given.js'\nimport { o } from '../config'\nexport const m = [c, w, l, u, g, o]\n",
    'packages/app/tsconfig.json': JSON.stringify({
      compilerOptions: { module: 'esnext', moduleResolution: 'bundler', types: [] },
      include: ['src'],
    }),
  }
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(at, name)), { recursive: true })
    writeFileSync(join(at, name), text)
  }
  const main = modules(project(join(at, 'packages/app/tsconfig.json')))
    .that()
    .resideInFile('**/main.ts')
  for (const [glob, write] of [
    ['../../shared/**', ['**/shared/**', '**/packages/shared/**']],
    ['./widgets', ['**/widgets/index.ts', 'src/widgets/index.ts']],
    ['./wid*', ['**/wid*/index.ts', 'src/wid*/index.ts']],
    ['./legacy', ['**/legacy.ts', 'src/legacy.ts']],
    ['./*.service.js', ['src/*.service.ts']],
    ['./user.service.js', ['**/user.service.ts', 'src/user.service.ts']],
    ['./given.js', ['**/given.d.ts', 'src/given.d.ts']],
    // `**` alone would be every package as well.
    ['../*', ['**/app/*']],
    ['../**', ['**/app/**']],
  ] as const) {
    expect(told(main.should().notImportFrom(glob))).toEqual(write)
  }
})
