import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  ArchRuleError,
  and,
  dependOn,
  importFrom,
  modules,
  not,
  predicateNotImportFrom,
  project,
} from '../src/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1223: `dependOn()` is met by an import that any one of its globs matches, and a selection by `notImportFrom()`
 * leaves out a module with one. A `!` matches all that it does not name, so under another glob it takes nothing out:
 * any import met `dependOn('src/log/**', '!src/log/old/**')`, and `notImportFrom('src/infra/**', '!src/infra/pub.ts')`
 * kept the modules that import nothing. It is told where another glob holds all that the `!` names, as in bug 1260.
 */
const THINGS: Record<string, string> = {
  log: '../log/log.js',
  index: '../log/index.js',
  oldLog: '../log/old/way.js',
  oldIndex: '../log/old/index.js',
  db: '../infra/db.js',
  pub: '../infra/pub.js',
  zod: 'zod',
}
/** The modules of `src/app`, each named by what it imports. */
const APP = [
  ...['nothing', 'log', 'index', 'oldLog', 'oldIndex', 'db', 'pub', 'zod'],
  ...['log-oldLog', 'oldLog-zod', 'db-pub', 'pub-zod'],
]
const named = (module: string) => module.split('-').filter((name) => name !== 'nothing')
const C = 'export const c = 1\nexport type C = number\n'
const FILES: Record<string, string> = {
  ...Object.fromEntries(
    ['log/log', 'log/index', 'log/old/way', 'log/old/index', 'infra/db', 'infra/pub'].map(
      (name) => [`src/${name}.ts`, C],
    ),
  ),
  ...Object.fromEntries(
    APP.map((module) => [
      `src/app/${module}.ts`,
      `${named(module)
        .map((name) => `import '${THINGS[name] ?? ''}'\n`)
        .join('')}export const it = 1\n`,
    ]),
  ),
  // Each with a type alone.
  'src/types/log.ts': "import type { C } from '../log/log.js'\nexport type A = C\n",
  'src/types/pub.ts': "import type { C } from '../infra/pub.js'\nexport type A = C\n",
  'node_modules/zod/package.json': '{ "name": "zod", "types": "index.d.ts" }',
  'node_modules/zod/index.d.ts': 'export declare const c: number\n',
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1223-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const TYPES = { ignoreTypeImports: true }
const of = (file: string) => file.replace(/^.*\/src\/(app\/)?/, '').replace(/\.ts$/, '')
const modulesOf = (folder = 'src/app/**') => modules(p).that().resideInFolder(folder)
const should = (condition: ReturnType<typeof dependOn>, folder?: string) =>
  modulesOf(folder).should().satisfy(condition).violations()
const kept = (predicate: ReturnType<typeof importFrom>, folder?: string) =>
  modulesOf(folder).and().satisfy(predicate).should().haveDefaultExport().violations()
/** The modules that a rule finds, none of them by a finding of the rule itself. */
const found = (violations: ArchViolation[]) => {
  expect(violations.filter((v) => v.bypassFilters === true).map((v) => v.message)).toEqual([])
  return violations.map((v) => of(v.file)).sort()
}
/** What the one finding says, and what it says to write. */
const told = (violations: ArchViolation[]) => {
  expect(violations.map((v) => v.bypassFilters)).toEqual([true])
  const { message = '', suggestion = '' } = violations[0] ?? {}
  // For a host that shows the message alone.
  expect(message).toContain(suggestion)
  return { message, suggestion }
}
const but = (...left: string[]) => APP.filter((module) => !left.includes(module)).sort()

/** What `eess-ts check` finds with the text that a finding prints, as it is printed, in a rule file. */
const printed = (text: string, end = '', folder = 'src/app/**') => {
  const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
  writeFileSync(
    join(dir, 'arch.rules.mjs'),
    `import { dependOn, importFrom, modules, or, predicateNotImportFrom, project } from '${index}'
export default [modules(project('tsconfig.json')).that().resideInFolder('${folder}')${text}${end}.rule({ id: 'app/printed' })]\n`,
  )
  const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
  const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
  })
  const files = [...run.stdout.matchAll(/"file": ?"([^"]*)"/g)].map((match) => of(match[1] ?? ''))
  expect(run.stderr).toBe('')
  return [...new Set(files)].sort()
}

describe('a `!` under another glob of dependOn() is told', () => {
  const MORE =
    ' They also find a module that imports both: something that counts, and something that a "!" names.'
  const KEEPS =
    ' The last step forbids all that it names. To keep an exception, write in its place, for each "!", .onlyImportFrom("!src/log/old/**", "<the exception>").'
  const FIRST = '.satisfy(dependOn("src/log/**")).andShould().notImportFrom("src/log/old/**")'
  /** The steps that a finding prints. */
  const steps = (suggestion: string) =>
    /^Write two steps: (.*)\. They also/.exec(suggestion)?.[1] ?? ''

  it('with what holds all that it names, and what the rule still finds', () => {
    // `src/app/nothing.ts` imports nothing: the rule does find it, and the finding stands.
    const { message, suggestion } = told(should(dependOn('src/log/**', '!src/log/old/**')))
    expect(message).toContain(
      'A glob of this rule\'s dependOn() takes nothing out: an import meets it where any one of its globs matches. Each import that "!src/log/old/**" names is matched by "src/log/**", and it matches every other, so every import meets it, and it finds only a module that imports nothing. Write two steps: ',
    )
    expect(suggestion).toBe(`Write two steps: ${FIRST}.${MORE}`)
  })

  it.each<[string[], string, string[]]>([
    [['src/log/**', '!src/log/old/**'], FIRST, but('log', 'index')],
    [['!src/log/old', 'src/log/**'], FIRST, but('log', 'index')],
    [
      ['**', '!src/log/old/**'],
      '.satisfy(dependOn("**")).andShould().notImportFrom("src/log/old/**")',
      ['nothing', 'oldLog', 'oldIndex', 'log-oldLog', 'oldLog-zod'].sort(),
    ],
    [
      ['src/log/**', 'zod', '!src/log/old/**'],
      `.satisfy(dependOn("src/log/**", "zod")).andShould().notImportFrom("src/log/old/**")`,
      but('log', 'index', 'zod', 'pub-zod'),
    ],
  ])(
    '%j, and the steps as they are printed find what is meant, and who imports both',
    (globs, writes, finds) => {
      const { suggestion } = told(should(dependOn(...globs)))
      expect(steps(suggestion)).toBe(writes)
      expect(printed(`.should()${steps(suggestion)}`)).toEqual(finds)
    },
  )

  it('beside an exception, and how to keep one', () => {
    const exception = 'src/log/old/index.ts'
    const { suggestion } = told(should(dependOn('src/log/**', '!src/log/old/**', exception)))
    expect(suggestion).toContain(MORE + KEEPS)
    expect(printed(`.should()${steps(suggestion)}`)).toEqual(but('log', 'index'))
    const instead = steps(suggestion).replace(
      /\.notImportFrom\(.*$/,
      /\.onlyImportFrom\([^)]*\)/.exec(KEEPS)?.[0].replace('<the exception>', exception) ?? '',
    )
    expect(printed(`.should()${instead}`)).toEqual(but('log', 'index', 'oldIndex'))
  })

  it('with the options of the condition', () => {
    const globs = ['src/log/**', '!src/log/old/**']
    const { message, suggestion } = told(should(dependOn(globs, TYPES), 'src/types/**'))
    expect(message).toContain('it finds only a module that imports nothing but types.')
    expect(steps(suggestion)).toBe(
      '.satisfy(dependOn(["src/log/**"], { ignoreTypeImports: true })).andShould().notImportFromWithOptions(["src/log/old/**"], { ignoreTypeImports: true })',
    )
    expect(printed(`.should()${steps(suggestion)}`)).toEqual(but('log', 'index'))
    const both = ['types/log', 'types/pub']
    expect(printed(`.should()${steps(suggestion)}`, '', 'src/types/**')).toEqual(both)
  })
})

describe('a `!` under another glob of a selection by notImportFrom() is told', () => {
  const MORE =
    ' It also selects a module that imports both: something that a "!" names, and something that is left out.'
  const FIRST =
    '.satisfy(or(predicateNotImportFrom("src/infra/**"), importFrom("src/infra/pub.ts")))'
  /** The step that a finding prints. */
  const step = (suggestion: string) =>
    /^Write (.*) in its place\. It also/.exec(suggestion)?.[1] ?? ''
  const END = '.should().haveDefaultExport()'

  it('with what holds all that it names, and what the selection still keeps', () => {
    const rule = modulesOf()
      .and()
      .notImportFrom('src/infra/**', '!src/infra/pub.ts')
      .should()
      .haveDefaultExport()
    const { message, suggestion } = told(rule.violations())
    expect(message).toContain(
      'A glob of this rule\'s selection by notImportFrom() takes nothing out: a module is left out where any one of the globs matches an import of it. Each import that "!src/infra/pub.ts" names is matched by "src/infra/**", and it matches every other, so every import leaves its module out, and it keeps only the modules that import nothing. Write ',
    )
    expect(suggestion).toBe(`Write ${FIRST} in its place.${MORE}`)
  })

  it.each<[string, () => ReturnType<typeof importFrom>, string, string[]]>([
    [
      'notImportFrom()',
      () => predicateNotImportFrom('src/infra/**', '!src/infra/pub.ts'),
      FIRST,
      but('db'),
    ],
    [
      'not(importFrom())',
      () => not(importFrom('src/infra/**', '!src/infra/pub.ts')),
      FIRST,
      but('db'),
    ],
    [
      'one in and()',
      () => and(importFrom('**'), predicateNotImportFrom('!src/infra/pub.ts', 'src/infra/**')),
      FIRST,
      but('db'),
    ],
    [
      'under all',
      () => predicateNotImportFrom('**', '!src/log/old'),
      '.satisfy(or(predicateNotImportFrom("**"), importFrom("src/log/old/**")))',
      ['nothing', 'oldLog', 'oldIndex', 'log-oldLog', 'oldLog-zod'].sort(),
    ],
  ])(
    '%s, and what is printed keeps what is meant, and who imports both',
    (_, predicate, writes, keeps) => {
      const { suggestion } = told(kept(predicate()))
      expect(step(suggestion)).toBe(writes)
      expect(printed(`.and()${step(suggestion)}`, END)).toEqual(keeps)
    },
  )

  it('with the options of the selection', () => {
    const globs = ['src/infra/**', '!src/infra/pub.ts']
    const { message, suggestion } = told(kept(predicateNotImportFrom(globs, TYPES)))
    expect(message).toContain('it keeps only the modules that import nothing but types.')
    expect(step(suggestion)).toBe(
      '.satisfy(or(predicateNotImportFrom(["src/infra/**"], { ignoreTypeImports: true }), importFrom(["src/infra/pub.ts"], { ignoreTypeImports: true })))',
    )
    expect(printed(`.and()${step(suggestion)}`, END)).toEqual(but('db'))
  })
})

/**
 * Bug 1282: an import leads to a file, and no file has the path of a folder. So the `!` of `dependOn('!src/log')` held for
 * any import, one of what is in the folder too, as in bug 1224.
 */
describe('a folder with no stars is told where any import passes', () => {
  const LOG = ['nothing', 'log', 'index', 'oldLog', 'oldIndex', 'log-oldLog'].sort()
  const FOLDER = (glob: string, folder: string, so: string) =>
    `names a folder, and an import leads to a file: "${glob}" matches the folder "${folder}", which exists, and no file, so ${so}. `
  const WAYS: [string, (...globs: string[]) => ArchViolation[], string][] = [
    ['dependOn()', (...globs) => should(dependOn(...globs)), 'any import meets it'],
    [
      'a selection by notImportFrom()',
      (...globs) => kept(predicateNotImportFrom(...globs)),
      'any import leaves its module out',
    ],
  ]

  describe.each(WAYS)('in %s', (_, ask, so) => {
    it.each([
      ['!src/log', '!src/log/**'],
      ['!src/log/', '!src/log/**'],
      ['!./src/log', '!./src/log/**'],
    ])('%s, and with what is written it finds the module that passed', (glob, writes) => {
      const { message, suggestion } = told(ask(glob))
      expect(message).toContain(FOLDER(glob, 'src/log', so))
      expect(suggestion).toContain(`write "${writes}"`)
      expect(found(ask(writes))).toEqual(LOG)
    })

    it('beside an exception, which stays', () => {
      const { suggestion } = told(ask('!src/log', 'src/log/old/index.ts'))
      expect(suggestion).toContain('write "!src/log/**"')
    })

    it('a scope, of which no import is written', () => {
      const { message, suggestion } = told(ask('!@acme'))
      expect(message).toContain(`no import is written "!@acme", so ${so}. `)
      expect(suggestion).toContain('write "!@acme/**"')
      expect(found(ask('!@acme/**'))).toEqual(['nothing'])
    })
  })

  it('and where another glob matches what is in it, it says what to write as it does of a `!` with its stars', () => {
    const globs = ['!src/log/old', 'src/{log,app}*/**']
    const need = told(should(dependOn(...globs))).suggestion
    expect(need).toContain(
      'Write two steps: .satisfy(dependOn("src/{log,app}*/**")).andShould().notImportFrom("src/log/old/**").',
    )
    const selection = told(kept(predicateNotImportFrom(...globs))).suggestion
    expect(selection).toContain(
      'Write .satisfy(or(predicateNotImportFrom("src/{log,app}*/**"), importFrom("src/log/old/**"))) in its place.',
    )
  })

  it('and nothing is said where nothing passes by it', () => {
    // Each module is found: what is asked for is in no folder's own path.
    expect(found(should(dependOn('src/log')))).toEqual([...APP].sort())
    expect(found(kept(predicateNotImportFrom('src/log')))).toEqual([...APP].sort())
    // One name alone is a package's.
    expect(found(should(dependOn('!zod')))).toEqual(['nothing', 'zod'])
  })
})

// Each as eess-ts 1.4.0 answers it.
describe('nothing is told of a right list, or without proof', () => {
  const LOG = ['log', 'index', 'oldLog', 'oldIndex', 'log-oldLog']
  it.each<[string[], string[]]>([
    [['src/log/**'], but(...LOG, 'oldLog-zod')],
    [['!src/log/**'], ['nothing', ...LOG].sort()],
    [['!src/log/**', 'src/log/index.ts'], ['nothing', ...LOG].filter((m) => m !== 'index').sort()],
    // Known limits: each is met by more than it reads as.
    [['!src/log/**', '!src/infra/**'], ['nothing']],
    [
      ['src/log/**', '!src/infra/**'],
      ['db', 'db-pub', 'nothing', 'pub'],
    ],
  ])('dependOn() with %j', (globs, finds) => {
    expect(found(should(dependOn(...globs)))).toEqual(finds)
  })

  it.each<[string, () => ReturnType<typeof importFrom>, string[]]>([
    ['who imports only that', () => predicateNotImportFrom('!src/log/**'), ['nothing', ...LOG]],
    [
      'who imports only that, but for the old',
      () => predicateNotImportFrom('!src/log/**', 'src/log/old/**'),
      ['nothing', 'log', 'index'],
    ],
    // It selects too much, which is seen.
    ['importFrom()', () => importFrom('src/log/**', '!src/log/old/**'), but('nothing')],
    ['a known limit', () => predicateNotImportFrom('!src/log/**', '!src/infra/**'), ['nothing']],
  ])('a selection: %s', (_, predicate, keeps) => {
    expect(found(kept(predicate()))).toEqual([...keeps].sort())
  })
})

it('check() and warn() throw, in the condition and in the selection', () => {
  const condition = () => modulesOf().should().satisfy(dependOn('**', '!src/log/old/**'))
  const selection = () =>
    modulesOf().and().notImportFrom('**', '!src/log/old/**').should().haveDefaultExport()
  for (const rule of [condition, selection]) {
    expect(() => rule().excluding(/.*/).check()).toThrow(ArchRuleError)
    expect(() => rule().warn()).toThrow(ArchRuleError)
  }
})
