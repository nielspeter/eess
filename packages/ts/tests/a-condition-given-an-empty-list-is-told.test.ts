import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import {
  ArchRuleError,
  checkAll,
  defineCondition,
  dependOn,
  diagnose,
  modules,
  project,
  slices,
} from '../src/index.js'
import { layeredArchitecture, strictBoundaries } from '../src/presets/index.js'
import { mustNotDependOn, typeOnlyFrom } from '../src/rules/dependencies.js'
import { schemaFromSDL } from '../src/graphql/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'
import type { SourceFile } from 'ts-morph'

/**
 * Bug 1271: a condition that forbids what a list names is given an empty one, so it can never fail. Nobody writes that by hand:
 * a list that is spread into the call, and has become empty, does.
 */
const FILES: Record<string, string> = {
  'src/app/order.ts': "import { db } from '../infra/db.js'\nexport const order = db\n",
  'src/infra/db.ts': 'export const db = 1\n',
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
}
const LAYERS = { app: 'src/app/**', infra: 'src/infra/**' }

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1271-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

interface Judged {
  violations(): ArchViolation[]
}
/** What a rule finds of itself, which nothing waives, and what of the code. */
const judged = (rule: Judged) => {
  const found = rule.violations()
  const messages = (own: boolean) =>
    found.filter((v) => (v.bypassFilters === true) === own).map((v) => v.message)
  return { own: messages(true), code: messages(false) }
}

/** The list as a rule file has it: read from somewhere, and empty since. */
const none: string[] = []
const options = { ignoreTypeImports: true }
const files = () => modules(p).should()
const folders = () => slices(p).matching('src/*/').should()
const layers = () => slices(p).assignedFrom(LAYERS).should()

const SDL = 'type Query { a(x: Int): Int } type User { id: ID }'
const types = () => schemaFromSDL(SDL).typesNamed('User').should()
const queries = () => schemaFromSDL(SDL).queries().should()

const NOT_IMPORT = '"not import from" names no glob'
const TYPES_ONLY = '"only have type imports from" names no glob'
const EMPTY = [
  ['notImportFrom()', NOT_IMPORT, () => files().notImportFrom(...none)],
  [
    'notImportFromWithOptions([], …)',
    NOT_IMPORT,
    () => files().notImportFromWithOptions(none, options),
  ],
  ['mustNotDependOn()', NOT_IMPORT, () => files().satisfy(mustNotDependOn(...none))],
  ['onlyHaveTypeImportsFrom()', TYPES_ONLY, () => files().onlyHaveTypeImportsFrom(...none)],
  ['typeOnlyFrom()', TYPES_ONLY, () => files().satisfy(typeOnlyFrom(...none))],
  [
    'notDependOn() after matching()',
    'notDependOn() names no slice',
    () => folders().notDependOn(...none),
  ],
  [
    'notDependOn([], …) after matching()',
    'notDependOn() names no slice',
    () => folders().notDependOn(none, options),
  ],
  [
    'respectLayerOrder() after matching()',
    'respectLayerOrder() names no slice',
    () => folders().respectLayerOrder(...none),
  ],
  [
    'notDependOn() after assignedFrom()',
    'notDependOn() names no slice',
    () => layers().notDependOn(...none),
  ],
  // Bug 1272: a schema rule, which reads no project.
  ['haveFields()', 'haveFields() names no field', () => types().haveFields(...none)],
  ['acceptArgs()', 'acceptArgs() names no argument', () => queries().acceptArgs(...none)],
] as const
const SO = ', so it asks nothing and can never fail. '

describe('a condition that is given an empty list says that it asks nothing', () => {
  it.each(EMPTY)('%s', (_name, said, rule) => {
    const { own, code } = judged(rule())
    expect(own).toEqual([expect.stringContaining(`${said}${SO}`)])
    expect(code).toEqual([])
  })

  it('at each door, and nothing waives it', () => {
    const rule = () => files().notImportFrom(...none)
    const told = [expect.stringContaining(NOT_IMPORT)]
    const thrown = (run: () => unknown) => {
      try {
        run()
      } catch (error) {
        if (error instanceof ArchRuleError) return error.violations.map((v) => v.message)
        throw error
      }
      return []
    }
    expect(thrown(() => rule().check())).toEqual(told)
    expect(thrown(() => rule().warn())).toEqual(told)
    expect(thrown(() => rule().asSeverity('warn').check())).toEqual(told)
    expect(thrown(() => checkAll([rule()]))).toEqual(told)
    expect(judged(rule().excluding(/./)).own).toContainEqual(told[0])
  })

  it('diagnose() has it too, as of every rule that asserts nothing', () => {
    for (const [, said, rule] of EMPTY) {
      const [found] = diagnose([rule()])
      expect(found?.kind).toBe('no-condition')
      expect(found?.advice).toContain(`${said}${SO}`)
    }
    // A selector that matches nothing is another fault, and both are told.
    const dead = modules(p).that().resideInFolder('src/gone/**').should()
    const kinds = diagnose([dead.notImportFrom(...none)]).map((found) => found.kind)
    expect(kinds).toEqual(['no-condition', 'dead-glob'])
    const live = files()
      .notImportFrom(...none)
      .andShould()
      .notImportFrom('**/gone/**')
    expect(diagnose([live]).filter((found) => found.kind === 'no-condition')).toEqual([])
  })

  it('the command says it, and what to do', () => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    writeFileSync(
      join(dir, 'arch.rules.mjs'),
      `import { modules, project } from '${index}'\nconst legacy = []\nexport default [modules(project('tsconfig.json')).should().notImportFrom(...legacy)]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: dir,
      encoding: 'utf8',
    })
    expect(run.status).toBe(1)
    const said = `${run.stdout}${run.stderr}`.replace(/\s+/g, ' ')
    expect(said).toContain(NOT_IMPORT)
    expect(said).toContain('Fix: Name the globs that it is about.')
  })

  it('beside what the other conditions of the rule find', () => {
    const custom = defineCondition<SourceFile>('be judged by hand', (elements, context) =>
      elements
        .filter((file) => file.getBaseName() === 'db.ts')
        .map((file) => ({
          rule: context.rule,
          element: file.getBaseName(),
          file: file.getFilePath(),
          line: 1,
          message: 'found by hand',
        })),
    )
    const rule = files()
      .notImportFrom(...none)
      .andShould()
      .notImportFrom('**/infra/**')
      .andShould()
      .satisfy(custom)
    const { own, code } = judged(rule)
    expect(own).toEqual([expect.stringContaining(NOT_IMPORT)])
    expect(code).toEqual([
      expect.stringContaining('which matches forbidden [**/infra/**]'),
      'found by hand',
    ])
    const two = judged(
      folders()
        .notDependOn(...none)
        .andShould()
        .notDependOn('infra'),
    )
    expect(two.own).toEqual([expect.stringContaining('notDependOn() names no slice')])
    expect(two.code).toEqual([expect.stringContaining('imports forbidden slice "infra"')])
  })
})

describe('what the finding says to do is what works', () => {
  /** A rule for each folder, from a list that is empty for one of them: what somebody who is right writes. */
  const FORBIDDEN: Record<string, string[]> = { app: ['**/infra/**'], infra: [] }

  it('leave the condition out while the list is empty, and the rule if it has no other', () => {
    const rules = (skips: boolean) =>
      Object.entries(FORBIDDEN)
        .filter(([, globs]) => !skips || globs.length > 0)
        .map(([folder, globs]) =>
          modules(p)
            .that()
            .resideInFolder(`src/${folder}/**`)
            .should()
            .notImportFrom(...globs),
        )
    const found = (skips: boolean) => rules(skips).map(judged)
    const app = { own: [], code: [expect.stringContaining('**/infra/**')] }
    expect(found(false)).toEqual([app, { own: [expect.stringContaining(NOT_IMPORT)], code: [] }])
    expect(found(true)).toEqual([app])
  })

  it('or name what it is about', () => {
    expect(judged(files().notImportFrom('**/infra/**')).own).toEqual([])
    expect(judged(folders().notDependOn('infra')).own).toEqual([])
  })
})

describe('nothing is said where the rule can find something', () => {
  it('a list of what is allowed: with none, nothing is', () => {
    for (const rule of [files().onlyImportFrom(...none), files().satisfy(dependOn(...none))]) {
      const { own, code } = judged(rule)
      expect(own).toEqual([])
      expect(code).toContainEqual(expect.stringMatching(/does not (match|import)/))
    }
    const { own, code } = judged(files().onlyBeImportedVia(...none))
    expect(own).toEqual([])
    expect(code).toEqual([expect.stringContaining('is imported by')])
  })

  it('a predicate with an empty list leaves no module out', () => {
    const rule = modules(p)
      .that()
      .notImportFrom(...none)
      .should()
      .notImportFrom('**/infra/**')
    expect(judged(rule)).toEqual({ own: [], code: [expect.stringContaining('**/infra/**')] })
  })

  it('a rule that declares .expectEmpty(), which the first module that comes turns red', () => {
    const rule = modules(p)
      .that()
      .resideInFolder('src/app/**')
      .and()
      .haveNameMatching(/^gone$/)
      .should()
      .notImportFrom(...none)
      .expectEmpty()
    expect(judged(rule)).toEqual({ own: [], code: [] })
  })

  it('a query, which reads the selection and no condition', () => {
    const names = files()
      .notImportFrom(...none)
      .subjects()
      .map((file) => file.getBaseName())
    expect(names.sort()).toEqual(['db.ts', 'order.ts'])
  })

  it('a preset that is given an empty list', () => {
    const found = layeredArchitecture(p, {
      layers: LAYERS,
      shared: none,
      typeImportsAllowed: none,
      restrictedPackages: { 'src/app/**': none },
      report: 'return',
    })
    const boundaries = strictBoundaries(p, { folders: 'src/*', shared: none, report: 'return' })
    const own = [...found, ...boundaries].filter((v) => v.bypassFilters === true)
    expect(own.map((v) => v.message)).toEqual([])
  })
})
