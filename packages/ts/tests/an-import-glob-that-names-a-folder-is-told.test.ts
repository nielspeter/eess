import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import {
  ArchRuleError,
  importFrom,
  modules,
  not,
  onlyHaveTypeImportsFrom,
  or,
  project,
} from '../src/index.js'
import { mustNotDependOn, typeOnlyFrom } from '../src/rules/dependencies.js'
import { layeredArchitecture } from '../src/presets/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1207: a glob of what a module imports that is a folder's own path, with no `/**`, matches no import,
 * for an import leads to a file: `notImportFrom('src/infra')` was green over every import from `src/infra`.
 * So was a scope alone, `'@acme'`, for an import names a package of one.
 */
const FILES: Record<string, string> = {
  'src/app/order.ts':
    "import { db } from '../infra/db.js'\nimport { k } from '@acme/kit'\nimport { z } from 'zed'\nexport const order = [db, k, z]\n",
  'src/app/(staff)/rota.ts': 'export const r = 1\n',
  'src/infra/db.ts': 'export const db = 1\n',
  'src/infra/sql/run.ts': 'export const run = 1\n',
  'src/zed/own.ts': 'export const own = 1\n',
  'src/events/own.ts': 'export const own = 1\n',
  'src/dist/own.ts': 'export const own = 1\n',
  'tools/gen/make.ts': 'export const make = 1\n',
  'node_modules/@acme/kit/package.json': '{ "name": "@acme/kit", "types": "index.d.ts" }',
  'node_modules/@acme/kit/index.d.ts': 'export declare const k: number\n',
  'node_modules/zed/package.json': '{ "name": "zed", "types": "index.d.ts" }',
  'node_modules/zed/index.d.ts': 'export declare const z: number\n',
}
/** The same folder in a project whose imports may be written from its own folder, and by an alias. */
const NAMED: Record<string, string> = {
  'src/infra/index.ts': "export * from './db.js'\n",
  'src/infra/db.ts': 'export const db = 1\n',
  'src/deep/db.ts': 'export const db = 1\n',
  'src/app/order.ts': 'export const order = 1\n',
  'src/env.d.ts': "declare module '@env' {\n  export const key: string\n}\n",
}

const write = (
  root: string,
  files: Record<string, string>,
  options: object,
  include: string[] = ['src'],
) => {
  const compilerOptions = { module: 'esnext', moduleResolution: 'bundler', types: [], ...options }
  const all = {
    ...files,
    'package.json': '{ "type": "module" }',
    'tsconfig.json': JSON.stringify({ compilerOptions, include }),
  }
  for (const [name, text] of Object.entries(all)) {
    mkdirSync(dirname(join(root, name)), { recursive: true })
    writeFileSync(join(root, name), text)
  }
  return project(join(root, 'tsconfig.json'))
}

let dir = ''
let p: ArchProject
/** The same project, and a module that imports what is in each folder that a glob here names. */
let imported: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1207-'))
  p = write(join(dir, 'plain'), FILES, {})
  const to = ['../../tools/gen/make.js', '../app/(staff)/rota.js', '../infra/sql/run.js']
  const all = { ...FILES, 'src/zed/all.ts': to.map((path) => `import '${path}'\n`).join('') }
  imported = write(join(dir, 'imported'), all, {})
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Rule = { violations(): ArchViolation[] }
const messages = (rule: Rule) => rule.violations().map((v) => v.message)
/** The glob that a rule's one finding, about the rule itself, says to write. */
const told = (rule: Rule): string => {
  const found = rule.violations()
  expect(found.map((v) => [v.bypassFilters, v.message])).toEqual([
    [true, expect.stringMatching(/ names a (folder|scope), and an import /)],
  ])
  const [finding] = found
  // The glob to write is in the remedy, and in the message for a host that shows that alone.
  expect(finding?.message).toContain(finding?.suggestion)
  const glob = finding?.suggestion?.match(/write ("(?:[^"\\]|\\.)*")/)?.[1]
  return String(JSON.parse(glob ?? '""'))
}
const should = () => modules(p).should()

describe('a glob that is a folder’s own path says so', () => {
  it.each([
    ['src/infra', 'src/infra/**'],
    ['src/infra/', 'src/infra/**'],
    ['./src/infra', './src/infra/**'],
    ['src/*/sql', 'src/*/sql/**'],
    ['src/{infra,app}', 'src/{infra,app}/**'],
    ['src/app/\\(staff\\)', 'src/app/\\(staff\\)/**'],
    // Not one of the project's files, and there on disk at the place the glob names.
    ['tools/gen', 'tools/gen/**'],
    // With `/**` these find nothing, so the folder's own path is what to write.
    ['/src/infra', 'src/infra/**'],
    ['src//infra', 'src/infra/**'],
    ['src/./infra', 'src/infra/**'],
  ])('%s, and what it says to write finds the import that passed', (glob, way) => {
    expect(told(should().notImportFrom(glob))).toBe(way)
    const into = modules(imported).should().notImportFrom(way)
    expect(messages(into)).toContainEqual(
      expect.stringContaining(`which matches forbidden [${way}]`),
    )
  })

  it('a `!` beside another glob, for which no glob does it and another step does', () => {
    const rule = should().onlyImportFrom('src/**/*', '@acme/**', 'zed', '!src/infra')
    const [finding, ...others] = rule.violations()
    expect(others).toEqual([])
    expect(finding?.message).toContain('Its "!" takes nothing out with "/**" either')
    expect(finding?.suggestion).toBe(
      'Take "!src/infra" out of the step, and add .andShould().notImportFrom("src/infra/**").',
    )
    expect(finding?.message).toContain(finding?.suggestion)
    const added = should().onlyImportFrom('src/**/*', '@acme/**', 'zed').andShould()
    expect(messages(added.notImportFrom('src/infra/**'))).toEqual([
      expect.stringContaining('src/infra/db.ts" which matches forbidden [src/infra/**]'),
    ])
    const withStars = should().onlyImportFrom('src/**/*', '@acme/**', 'zed', '!src/infra/**')
    expect(messages(withStars)).toEqual([])
  })

  it('names the folder as it lies in the project, and what to do', () => {
    expect(messages(should().notImportFrom('src/infra'))).toEqual([
      expect.stringContaining(
        'A glob of this rule\'s import condition names a folder, and an import leads to a file: "src/infra" matches the folder "src/infra", which exists, and no file, so it finds no import of what is in it. To name what is in it, write "src/infra/**" (as it is written in a rule file\'s string). If a package is meant, write its name.',
      ),
    ])
  })

  it('once for each glob, beside one that finds what it is for', () => {
    expect(messages(should().notImportFrom('src/infra', 'zed', 'src/zed', 'src/infra'))).toEqual([
      expect.stringContaining('"src/infra" matches the folder "src/infra"'),
      expect.stringContaining('"src/zed" matches the folder "src/zed"'),
    ])
  })

  it('in every step that passes when its glob finds nothing', () => {
    const options = { ignoreTypeImports: true }
    for (const rule of [
      should().notImportFromWithOptions(['src/infra'], options),
      should().onlyHaveTypeImportsFrom('src/infra'),
      should().satisfy(onlyHaveTypeImportsFrom('src/infra')),
      should().satisfy(mustNotDependOn('src/infra')),
      should().satisfy(typeOnlyFrom('src/infra')),
      modules(p).that().importFrom('src/infra').should().notExist(),
      modules(p)
        .that()
        .satisfy(or(importFrom('src/infra'), importFrom('zed')))
        .should()
        .notImportFrom('knex'),
      modules(p)
        .that()
        .satisfy(not(not(importFrom('src/infra'))))
        .should()
        .notExist(),
    ]) {
      expect(told(rule)).toBe('src/infra/**')
    }
    // A `!` leaves out what it names, so this one lets every import through.
    expect(told(should().onlyImportFrom('!src/infra'))).toBe('!src/infra/**')
  })
})

describe('a scope alone says so', () => {
  it.each([
    ['@acme', '@acme/**'],
    ['@acme/', '@acme/**'],
    ['@nowhere', '@nowhere/**'],
  ])('%s', (glob, way) => {
    expect(told(should().notImportFrom(glob))).toBe(way)
  })

  it('and what it says to write finds the import that passed', () => {
    expect(messages(should().notImportFrom('@acme/**'))).toEqual([
      expect.stringContaining('which matches forbidden [@acme/**]'),
    ])
  })
})

describe('nothing is said of a glob that finds an import, or may', () => {
  const found = (count: number) =>
    Array.from({ length: count }, (): unknown => expect.stringMatching(/./))
  it.each([
    ['a package, installed or not', ['fastify', 'zed', '@acme/kit', 'node:fs', '@nowhere/x'], 2],
    ['a folder with its stars', ['src/zed/**', 'src/zed/*', '**/sql/**', '@acme/*'], 1],
    ['a scope beside what finds its packages', ['@acme', '@acme/**'], 1],
    // `from 'events'`, `from 'kit/dist'`, `from '@acme/kit/infra'`: an import may have such a name.
    ['a name anywhere', ['**/events', '**/dist', '**/infra', '**/src/infra', '**/@acme'], 0],
    ['a file, there or not', ['src/infra/db.ts', 'src/infra/gone.ts'], 1],
    ['a folder that is not there', ['src/legacy', '**/legacy'], 0],
    ['a folder that another glob of the rule is for', ['src/zed', 'src/zed/**', '@no', '@no/*'], 0],
    // `src/zed` is there, and `**/zed` finds the package of that name.
    ['a name that a package has too', ['**/zed'], 1],
  ])('%s', (_, globs, count) => {
    const rule = should().notImportFrom(...globs)
    expect(messages(rule)).toEqual(found(count))
    expect(rule.violations().filter((v) => v.bypassFilters === true)).toEqual([])
  })

  it('the subpath of a package, installed, asked for or one of Node’s, that a folder has too', () => {
    const files = {
      ...FILES,
      'src/app/order.ts': 'export const order = 1\n',
      'packages/api/src/a.ts': 'export const a = 1\n',
      'packages/api/node_modules/electron/package.json': '{ "name": "electron" }',
      'packages/api/package.json': '{ "devDependencies": { "firebase": "13.0.0" } }',
      'electron/main/own.ts': 'export const own = 1\n',
      'firebase/functions/own.ts': 'export const own = 1\n',
      'stream/web/own.ts': 'export const own = 1\n',
      'zed/sub/own.ts': 'export const own = 1\n',
      'zod/sub/own.ts': 'export const own = 1\n',
    }
    const quiet = write(join(dir, 'unused'), files, {}, ['src', 'packages'])
    const globs = ['electron/main', 'firebase/functions', 'stream/web', 'zed/sub']
    expect(
      messages(
        modules(quiet)
          .should()
          .notImportFrom(...globs),
      ),
    ).toEqual([])
    expect(told(modules(quiet).should().notImportFrom('zod/sub'))).toBe('zod/sub/**')
  })

  it('a pair that says a thing twice, however it is written', () => {
    const twice = [
      should().notImportFrom('src/zed').andShould().notImportFrom('src/zed/**'),
      should().onlyHaveTypeImportsFrom('@no').andShould().notImportFrom('@no/**'),
      modules(p)
        .that()
        .satisfy(or(importFrom('@acme'), importFrom('@acme/**')))
        .should()
        .notImportFrom('knex'),
      ...layeredArchitecture(p, {
        layers: { app: 'src/app/**', infra: 'src/infra/**' },
        restrictedPackages: { 'src/app/**': ['@acme', '@acme/**'] },
        report: 'builders',
      }),
    ]
    expect(twice.flatMap(messages)).toEqual([])
  })

  it('a folder beside its own index, which may be all that is forbidden', () => {
    const files = {
      ...FILES,
      'src/infra/index.ts': "export * from './db.js'\n",
      'src/app/all.ts': "import '../infra/index.js'\n",
    }
    const barrel = modules(write(join(dir, 'barrel'), files, {})).should()
    expect(messages(barrel.notImportFrom('src/infra', 'src/infra/index.ts'))).toEqual([
      expect.stringContaining('src/infra/index.ts" which matches forbidden'),
    ])
    expect(told(barrel.notImportFrom('src/infra', 'src/infra/db.ts'))).toBe('src/infra/**')
  })

  it('a step that is red, or stricter, when its glob finds nothing', () => {
    expect(messages(should().onlyImportFrom('src/infra', '@acme/kit', 'zed'))).toEqual([
      expect.stringContaining('which does not match any of [src/infra, @acme/kit, zed]'),
    ])
    const outside = modules(p).that().notImportFrom('src/infra').should().notImportFrom('zed')
    expect(messages(outside)).toEqual([expect.stringContaining('matches forbidden [zed]')])
  })

  it('a folder that an import can be written as: from `baseUrl`, or by an alias', () => {
    // Nobody imports the folder in any of these, so the ban holds, and it would find who did.
    const alias = { '@/*': ['./src/*'], '@only': ['./src/infra/index.ts'] }
    const every = { '@*': ['./src/*'], 'src/*': ['./src/*'] }
    for (const [name, options, quiet, loud] of [
      ['base', { baseUrl: '.' }, ['src/infra'], ['src/deep', '@only']],
      ['alias', { paths: alias }, ['@only', '@env'], ['src/infra', 'src/deep', '@other']],
      ['every', { paths: every }, ['@infra', 'src/infra', 'src/deep'], []],
    ] as const) {
      const named = write(join(dir, name), NAMED, options)
      expect(
        messages(
          modules(named)
            .should()
            .notImportFrom(...quiet),
        ),
      ).toEqual([])
      for (const glob of loud) {
        expect(told(modules(named).should().notImportFrom(glob))).toBe(`${glob}/**`)
      }
    }
  })
})

describe('at the doors that end a rule', () => {
  it('check() throws', () => {
    const rule = should().notImportFrom('src/infra')
    expect(() => rule.check()).toThrow(ArchRuleError)
  })

  it('eess-ts check is red, whatever waives the rule', () => {
    const at = join(dir, 'plain')
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    writeFileSync(
      join(at, 'arch.rules.mjs'),
      `import { modules, project } from '${index}'\nexport default [modules(project('tsconfig.json')).should().notImportFrom('src/infra', '@acme').excluding(/.*/).rule({ id: 'no/infra' })]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: at,
      encoding: 'utf8',
    })
    const said = `${run.stdout}${run.stderr}`
    expect(said).toContain('write "src/infra/**"')
    expect(said).toContain('write "@acme/**"')
    expect(run.status).toBe(1)
  })
})
