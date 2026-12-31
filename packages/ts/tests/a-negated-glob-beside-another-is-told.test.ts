import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { ArchRuleError, modules, onlyImportFrom, project } from '../src/index.js'
import { onlyDependOn } from '../src/rules/dependencies.js'
import { layeredArchitecture, strictBoundaries } from '../src/presets/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1260: an import is allowed where any one glob of `onlyImportFrom()` allows it, so a `!` under another glob
 * takes nothing out: `onlyImportFrom('src/**', '!src/infra/**')` was green over every import there is. It is told
 * where another glob allows all that the `!` names, by the text of the two, and nowhere else.
 */
const write = (root: string, files: Record<string, string>) => {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, name)), { recursive: true })
    writeFileSync(join(root, name), text)
  }
  return project(join(root, 'tsconfig.json'))
}
const imports = (...names: string[]) =>
  `${names.map((name, i) => `import { c as c${String(i)} } from '${name}'`).join('\n')}\nexport const c = [${names.map((_, i) => `c${String(i)}`).join(', ')}]\n`
const each = (names: string[], of: (name: string) => [string, string][]) =>
  Object.fromEntries(names.flatMap(of))
const packages = (...names: string[]) =>
  each(names, (name) => [
    [`node_modules/${name}/package.json`, `{ "name": "${name}", "types": "index.d.ts" }`],
    [`node_modules/${name}/index.d.ts`, 'export declare const c: number\n'],
  ])
const sources = (...names: string[]) =>
  each(names, (name) => [[`src/${name}.ts`, 'export const c = 1\n']])
const tsconfig = (...include: string[]) =>
  JSON.stringify({
    compilerOptions: {
      module: 'esnext',
      moduleResolution: 'bundler',
      types: [],
      baseUrl: '.',
      paths: { '@/*': ['src/*'] },
    },
    include,
  })

/** `src/app/a.ts` imports each thing that a rule here is about. */
const FILES: Record<string, string> = {
  'src/app/a.ts': imports(
    ...['infra/db', 'infra/index', 'shared/s', 'features/f/index', 'features/f/deep'].map(
      (name) => `../${name}.js`,
    ),
    ...['zod', 'lodash', '@acme/kit', '@acme/ui', './near.js', '@/legacy/api.js'],
    ...['@/legacy/old.js', 'node:path', './x.test.js'],
  ),
  ...sources('infra/db', 'infra/index', 'shared/s', 'features/f/index', 'features/f/deep'),
  ...sources('app/near', 'legacy/api', 'legacy/old', 'app/x.test', 'bare/one'),
  ...packages('zod', 'lodash', '@acme/kit', '@acme/ui'),
  'package.json': '{ "type": "module" }',
  'tsconfig.json': tsconfig('src'),
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1260-'))
  p = write(join(dir, 'plain'), FILES)
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Rule = { violations(): ArchViolation[] }
const app = () => modules(p).that().resideInFile('src/app/a.ts').should()
/** The import that a finding names, by its place under `src` or its package. */
const named = (message: string) =>
  / "([^"]+)" /
    .exec(message)?.[1]
    ?.replace(/^(.*\/)?(src|node_modules)\//, '')
    .replace(/(\/index\.d)?\.ts$/, '')
/** What a rule finds, each by the import that it names, or by what the finding of the rule itself says to do. */
const found = (rule: Rule) =>
  rule.violations().map((v) => {
    if (v.bypassFilters !== true) return named(v.message)
    expect(v.message).toContain("A glob of this rule's import condition takes nothing out")
    // For a host that shows the message alone.
    expect(v.message).toContain(v.suggestion)
    return v.suggestion
  })
const only = (...globs: string[]) => found(app().onlyImportFrom(...globs))

const INFRA = ['infra/db', 'infra/index']
const SRC = [
  ...INFRA,
  'shared/s',
  'features/f/index',
  'features/f/deep',
  'app/near',
  'legacy/api',
  'legacy/old',
  'app/x.test',
]

describe('a `!` under another glob of onlyImportFrom() is told', () => {
  const list = (globs: string[]) => globs.map((glob) => `"${glob}"`).join(', ')
  const two = (first: string[], second: string[]) =>
    `Write two steps: .onlyImportFrom(${list(first)}).andShould().notImportFrom(${list(second)}).`
  const KEEPS =
    ' The last step forbids all that it names. To keep an exception, write in its place, for each "!", .onlyImportFrom("!src/infra/**", "<the exception>").'

  it('with what allows all that it names', () => {
    const rule = app().onlyImportFrom('src/**', '!src/infra/**')
    expect(rule.violations().map((v) => v.message)).toEqual([
      expect.stringContaining(
        `A glob of this rule's import condition takes nothing out: an import is allowed where any one of the step's globs allows it. Each import that "!src/infra/**" names is allowed by "src/**", and it allows every other, so the step can find none. ${two(['src/**'], ['src/infra/**'])}`,
      ),
    ])
    for (const again of [
      rule,
      app().onlyImportFrom('!src/infra/**', 'src/**').because('of the order'),
      app().satisfy(onlyImportFrom('src/**', '!src/infra/**')),
      app().satisfy(onlyDependOn('src/**', '!src/infra/**')),
    ]) {
      expect(found(again)).toEqual([two(['src/**'], ['src/infra/**'])])
    }
  })

  // Whatever the `!` begins with. `**` allows all, so what the two steps find is what the `!` names.
  it.each<[string, (root: string) => string, string[], ((root: string) => string)?]>([
    ['from the project', () => 'src/infra/**', INFRA],
    ['the files of a folder', () => 'src/infra/*', INFRA],
    ['a file', () => 'src/infra/db.ts', ['infra/db']],
    ['from the root of the disk', (root) => `${root}/src/infra/**`, INFRA],
    ['from anywhere', () => '**/infra/**', INFRA],
    ['the name of a file', () => '**/x.test.ts', ['app/x.test']],
    ['the end of a name', () => '**/*.test.ts', ['app/x.test']],
    ['a part of a folder', () => 'src/infra/d*', ['infra/db']],
    ['a folder by a part of its name', () => 'src/i*/**', INFRA],
    ['the modules of Node', () => 'node:*', ['node:path']],
    ['in braces', () => 'src/{infra,legacy}/**', [...INFRA, 'legacy/api', 'legacy/old']],
    ['a package', () => 'zod', ['zod']],
    ['a package of a scope', () => '@acme/kit', ['@acme/kit']],
    ['a scope', () => '@acme/**', ['@acme/kit', '@acme/ui']],
    ['a scope alone', () => '@acme', ['@acme/kit', '@acme/ui'], () => '@acme/**'],
    ['a folder with an index', () => 'src/infra', INFRA, () => 'src/infra/**'],
    ['a folder with none', () => 'src/legacy', ['legacy/api', 'legacy/old'], () => 'src/legacy/**'],
  ])('%s, and the two steps find what passed', (_, of, finds, written = of) => {
    const root = join(dir, 'plain')
    const steps = (glob: string) => app().onlyImportFrom('**').andShould().notImportFrom(glob)
    expect(only('**', `!${of(root)}`)).toEqual([two(['**'], [written(root)])])
    expect(found(steps(written(root)))).toEqual(finds)
  })

  // Each half allows what it does by itself (bug 1225), wherever its beginning and its star are.
  it.each(['{src/,lib/}**', '{src/**,lib/**}', '{zod,{lib,src}/**}', '{**/src/x,**}'])(
    'by one of the globs in the braces of %s, and the two steps find what passed',
    (allowed) => {
      expect(only(allowed, '!src/infra/**')).toEqual([two([allowed], ['src/infra/**'])])
      const steps = app().onlyImportFrom(allowed).andShould().notImportFrom('src/infra/**')
      expect(found(steps)).toEqual(expect.arrayContaining(INFRA))
    },
  )

  it('and the others are forbidden as they are written, covered or not', () => {
    const others = ['zod', './src/infra/**', '**/legacy/**']
    expect(only('**', ...others.map((glob) => `!${glob}`))).toEqual([two(['**'], others)])
    const steps = app()
      .onlyImportFrom('**')
      .andShould()
      .notImportFrom(...others)
    expect(found(steps)).toEqual([...INFRA, 'zod', 'legacy/api', 'legacy/old'])
  })

  it('beside an exception, which the two steps forbid, and how to keep one', () => {
    const allowed = ['src/**', '**', 'src/infra/index.ts']
    expect(only(...allowed, '!src/infra')).toEqual([two(allowed, ['src/infra/**']) + KEEPS])
    const first = () =>
      app()
        .onlyImportFrom(...allowed)
        .andShould()
    expect(found(first().notImportFrom('src/infra/**'))).toEqual(INFRA)
    expect(found(first().onlyImportFrom('!src/infra/**', 'src/infra/index.ts'))).toEqual([
      'infra/db',
    ])
  })

  it('with the options of the step', () => {
    const options = { ignoreTypeImports: true }
    const rule = app().onlyImportFromWithOptions(['**', '!src/infra'], options)
    expect(found(rule)).toEqual([
      'Write two steps: .onlyImportFromWithOptions(["**"], { ignoreTypeImports: true }).andShould().notImportFromWithOptions(["src/infra/**"], { ignoreTypeImports: true }).',
    ])
    const steps = app()
      .onlyImportFromWithOptions(['**'], options)
      .andShould()
      .notImportFromWithOptions(['src/infra/**'], options)
    expect(found(steps)).toEqual(INFRA)
  })
})

// Each as eess-ts 1.4.0 answers it.
describe('nothing is told without proof, and the rule finds what it did', () => {
  it.each([
    // Exceptions to one `!`, by a part of a path, by the name of a file, by an alias.
    [['!src/infra/**'], INFRA],
    [['!src/infra/**', '!src/infra/**'], INFRA],
    [['!src/infra/**', 'src/infra/index.ts'], ['infra/db']],
    [['!src/infra/**', 'src/infra/index.ts', 'zod'], ['infra/db']],
    [
      ['!src/{infra,legacy}/**', 'src/infra/index.ts'],
      ['infra/db', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/{infra,legacy}/**', 'src/{infra,legacy}/index.ts'],
      ['infra/db', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/{infra,features/*}/**', 'src/{infra,features/*}/index.ts'],
      ['infra/db', 'features/f/deep'],
    ],
    [
      ['!src/@(infra|legacy)/**', 'src/@(infra|legacy)/index.ts'],
      ['infra/db', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/[il]*/**', 'src/[il]*/index.ts'],
      ['infra/db', 'legacy/api', 'legacy/old'],
    ],
    [['!src/features/**', 'src/features/*/index.ts'], ['features/f/deep']],
    [['!src/features/*/**', 'src/features/*/index.ts'], ['features/f/deep']],
    [['!src/infra/**', '**/index.ts'], ['infra/db']],
    [['!src/features/**', '**/index.ts'], ['features/f/deep']],
    [
      ['!src/{infra,features}/**', '**/index.ts'],
      ['infra/db', 'features/f/deep'],
    ],
    [['!src/features/**', '**/index.*'], ['features/f/deep']],
    [['!src/infra/**', 'src/*/index.ts'], ['infra/db']],
    [['!src/legacy/**', '**/api.ts'], ['legacy/old']],
    [['!src/infra/**', './src/infra/index.ts'], ['infra/db']],
    [['!./src/infra/**', 'src/infra/index.ts'], ['infra/db']],
    [['!./src/infra/**', './src/infra/index.ts'], ['infra/db']],
    [['!src/legacy/**', '@/legacy/api.js'], ['legacy/old']],
    [['!@/legacy/**', '@/legacy/api.js'], ['legacy/old']],
    [['!src/infra/**', 'src/infra/index'], INFRA],
    [['!**/infra/**', '**/infra/index.ts'], ['infra/db']],
    [['!**/infra/**', 'src/infra/index.ts'], ['infra/db']],
    [['!src/infra/**/*', 'src/infra/index.ts'], ['infra/db']],
    [['!src/infra/*', 'src/infra/index.ts'], ['infra/db']],
    [['!src/infra/*.ts', 'src/infra/index.ts'], ['infra/db']],
    [
      ['!src/**', 'src/app/**', 'src/shared/**'],
      [...INFRA, 'features/f/index', 'features/f/deep', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/**', '**/index.ts', 'src/app/**'],
      ['infra/db', 'shared/s', 'features/f/deep', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/*/**', 'src/*/index.ts', 'src/app/**'],
      ['infra/db', 'shared/s', 'features/f/index', 'features/f/deep', 'legacy/api', 'legacy/old'],
    ],
    [
      ['!src/!(app|shared)/**', 'src/!(app|shared)/index.ts'],
      ['infra/db', 'features/f/index', 'features/f/deep', 'legacy/api', 'legacy/old'],
    ],
    // Packages, by the name they are written as and by the files they lead to.
    [
      ['!**/node_modules/**', 'zod'],
      ['lodash', '@acme/kit', '@acme/ui'],
    ],
    [['!**/node_modules/**', 'zod', '@acme/*'], ['lodash']],
    [
      ['!node_modules/**', 'zod'],
      ['lodash', '@acme/kit', '@acme/ui'],
    ],
    [
      ['!**/node_modules/**', '**/node_modules/zod/**'],
      ['lodash', '@acme/kit', '@acme/ui'],
    ],
    [['!@acme/**', '@acme/kit'], ['@acme/ui']],
    [['!@acme/*', '@acme/kit'], ['@acme/ui']],
    [['!@acme/*', '@acme/{kit,x}'], ['@acme/ui']],
    [['!node:*', 'node:path'], []],
    [['!lodash', 'zod'], ['lodash']],
    [
      ['!{zod,lodash}', '@acme/kit'],
      ['zod', 'lodash'],
    ],
    [['!src/**', 'zod'], SRC],
    [['src/**', '!zod'], ['zod']],
    // Each half allows what it does by itself (bug 1225), and `src/i**` stops at the first slash.
    [['{src/i,lib/}**', '!src/infra/**'], INFRA],
    // Two `!`: an import has two names, and may be in both.
    [['!src/infra/**', '!src/legacy/**'], []],
    [['!zod', '!lodash'], []],
    [['!src/infra/**', '!src/legacy/**', '**/index.ts'], []],
    [['!{zod,lodash}', '!zod'], ['zod']],
    [
      ['!src/legacy/**', '!@/legacy/**'],
      ['legacy/api', 'legacy/old'],
    ],
    [['!src/**', '!src/infra/**'], INFRA],
    // Known limits: each finds fewer than it reads as, and says nothing.
    [['src/shared/**', '!src/infra/**'], INFRA],
    [['src/app/**', '!**/*.test.ts'], []],
    [['src/**', '!**/infra/**'], []],
    [['src/*/*', '!src/infra/**'], []],
    [['!src/**', '!node_modules/**'], []],
  ])('%j', (globs, finds) => {
    expect(only(...globs)).toEqual(finds)
  })
})

describe('in a preset, of the globs in its options', () => {
  // Nothing in here is wrong: `app` and `features` reach the others by an index or an api, and import `zod`.
  const CLEAN: Record<string, string> = {
    'src/app/a.ts': imports('../features/f/index.js', '../infra/index.js', '../shared/s.js', 'zod'),
    'src/features/f/index.ts': imports('./deep.js', '../../shared/s.js', 'zod'),
    'src/infra/index.ts': imports('./db.js'),
    'src/shared/s.ts': imports('zod', '../../tools/t.js'),
    ...sources('features/f/deep', 'infra/db'),
    'tools/t.ts': 'export const c = 1\n',
    ...packages('zod'),
    'package.json': '{ "type": "module" }',
    'tsconfig.json': tsconfig('src', 'tools'),
  }
  const boundaries = (at: ArchProject, shared: string[]) =>
    strictBoundaries(at, { folders: 'src/*', shared, report: 'builders' })
  const layers = (at: ArchProject, shared: string[]) =>
    layeredArchitecture(at, {
      layers: { app: 'src/app/**', infra: 'src/infra/**' },
      shared,
      strict: true,
      report: 'builders',
    })
  /** The finding of the bug, once for each rule that has it. */
  const told = (rules: Rule[]) =>
    rules
      .flatMap((rule) => rule.violations())
      .filter((v) => v.message.includes('takes nothing out'))
      .map((v) => v.suggestion)
  /** What the rules that have `shared` beside the folder of the rule find: the files of `shared` have a rule of their own. */
  const crossing = (rules: Rule[]) =>
    rules
      .flatMap((rule) => rule.violations())
      .filter((v) => v.ruleId === 'preset/boundaries/no-cross-boundary')
      .map((v) => named(v.message))
  let clean: ArchProject
  beforeAll(() => {
    clean = write(join(dir, 'clean'), CLEAN)
  })

  it.each([
    // The rule of the folder itself can find nothing, and the rules of the others are what is meant.
    [['!src/infra/db.ts']],
    [['!src/features/f/deep.ts']],
    [['!src/{infra,features/f}/{db,deep}.ts']],
    [['!src/app/**']],
    [['!src/**', '**/index.ts', 'src/shared/**']],
  ])('a right one is as it was: %j', (shared) => {
    expect(told(boundaries(clean, shared))).toEqual([])
    expect(told(layers(clean, shared))).toEqual([])
    expect(crossing(boundaries(clean, shared))).toEqual([])
  })

  it('a `!` under another glob of `shared` is told, and the rule beside the preset finds what passed', () => {
    const says =
      'Take each glob with a "!" out of the preset\'s options, and write a rule beside it of the same modules, with .notImportFrom("src/infra/**").'
    const shared = ['**', '!src/infra']
    expect(new Set(told(boundaries(p, shared)))).toEqual(new Set([says]))
    expect(told(layers(p, shared))).toEqual([says])
    expect(told(boundaries(p, ['**']))).toEqual([])
    expect(found(app().notImportFrom('src/infra/**'))).toEqual(INFRA)
  })
})

describe('at the doors that end a rule', () => {
  it('check() and warn() throw', () => {
    const rule = () => app().onlyImportFrom('src/**', '!src/infra/**')
    expect(() => rule().check()).toThrow(ArchRuleError)
    expect(() => rule().warn()).toThrow(ArchRuleError)
  })

  it('eess-ts check is red, whatever waives the rule', () => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    writeFileSync(
      join(dir, 'plain', 'arch.rules.mjs'),
      `import { modules, project } from '${index}'\nexport default [modules(project('tsconfig.json')).should().onlyImportFrom('**', '!src/infra/**').excluding(/.*/).rule({ id: 'app/no-infra' })]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: join(dir, 'plain'),
      encoding: 'utf8',
    })
    expect(`${run.stdout}${run.stderr}`).toContain(
      'Write two steps: .onlyImportFrom("**").andShould().notImportFrom("src/infra/**").',
    )
    expect(run.status).toBe(1)
  })
})
