/**
 * Bug 1281: `notImportFrom('**\/node_modules/express/**')`, which the documentation teaches, passed over an import of `express`: its
 * types lie in `@types/express`, and that is the file TypeScript reads. A package with no types was found by no glob on a folder.
 *
 * The packages are written on disk, each way a package manager lays them, for the defect is in the file that an import leads to.
 */
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join, relative } from 'node:path'
import { Project } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { dependOn, modules, project } from '../src/index.js'
import type { ArchProject } from '../src/index.js'

const TYPES = 'export declare const v: number\n'
const CODE = 'exports.v = 1\n'
const json = (value: unknown) => JSON.stringify(value)

/** The packages, each by its files. */
const PACKAGES: Record<string, Record<string, string>> = {
  typed: {
    'package.json': json({ name: 'typed', types: 'index.d.ts', main: 'index.js' }),
    'index.d.ts': TYPES,
    'index.js': CODE,
  },
  apart: {
    'package.json': json({ name: 'apart', main: 'lib/main.js' }),
    'lib/main.js': CODE,
    'lib/router.js': CODE,
  },
  '@types/apart': {
    'package.json': json({ name: '@types/apart', types: 'index.d.ts' }),
    'index.d.ts': TYPES,
  },
  '@scope/apart': {
    'package.json': json({ name: '@scope/apart', main: 'index.js' }),
    'index.js': CODE,
  },
  '@types/scope__apart': {
    'package.json': json({ name: '@types/scope__apart', types: 'index.d.ts' }),
    'index.d.ts': TYPES,
  },
  untyped: {
    'package.json': json({ name: 'untyped', main: 'untyped.js' }),
    'untyped.js': CODE,
    'fp.js': CODE,
    'dist/style.css': 'a{}\n',
  },
  '@scope/untyped': {
    'package.json': json({ name: '@scope/untyped', main: 'index.js' }),
    'index.js': CODE,
  },
  '@types/alone': {
    'package.json': json({ name: '@types/alone', types: 'index.d.ts' }),
    'index.d.ts': TYPES,
  },
}

/** The files of the project, each with the one import that it has. */
const IMPORTS: Record<string, string> = {
  typed: 'typed',
  apart: 'apart',
  // A part of the package that its types do not have.
  'apart-part': 'apart/lib/router',
  'scope-apart': '@scope/apart',
  untyped: 'untyped',
  'untyped-part': 'untyped/fp',
  'untyped-style': 'untyped/dist/style.css',
  'untyped-query': 'untyped?worker',
  'scope-untyped': '@scope/untyped',
  alone: 'alone',
  // What is in no `node_modules`.
  absent: 'absent',
  'broken-alias': '@/gone',
  node: 'node:fs',
  own: './lib/untyped.js',
}
const ALL = Object.keys(IMPORTS).sort()
const OF_A_PACKAGE = ALL.filter((name) => !['absent', 'broken-alias', 'node', 'own'].includes(name))

let dir = ''
const projects = new Map<string, ArchProject>()
const projectOf = (name: string): ArchProject => {
  const found = projects.get(name)
  if (found === undefined) throw new Error(`no project ${name}`)
  return found
}
function write(at: string, files: Record<string, string>): void {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(at, name)), { recursive: true })
    writeFileSync(join(at, name), text)
  }
}
function link(to: string, at: string): void {
  mkdirSync(dirname(at), { recursive: true })
  symlinkSync(relative(dirname(at), to), at)
}
function install(modulesFolder: string, names: string[]): void {
  for (const name of names) write(join(modulesFolder, name), PACKAGES[name] ?? {})
}
const config = (more: Record<string, unknown> = {}) =>
  json({
    compilerOptions: {
      module: 'esnext',
      moduleResolution: 'bundler',
      types: [],
      paths: { '@/*': ['./src/*'] },
      ...more,
    },
    include: ['src'],
  })
const importing = (imports: Record<string, string>) =>
  Object.fromEntries(
    Object.entries(imports).map(([file, name]) => [
      `src/${file}.ts`,
      `import * as x from '${name}'\nexport const v = x\n`,
    ]),
  )

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-1281-')))
  const names = Object.keys(PACKAGES)
  const types = names.filter((name) => name.startsWith('@types/'))
  const make = (name: string, app: string, more: Record<string, unknown> = {}) => {
    const at = join(dir, name, app)
    write(at, {
      'package.json': json({ name: 'app' }),
      'tsconfig.json': config(more),
      'src/lib/untyped.ts': 'export const v = 1\n',
      ...importing(IMPORTS),
    })
    mkdirSync(join(dir, name, '.git'), { recursive: true })
    projects.set(name, project(join(at, 'tsconfig.json')))
  }
  install(join(dir, 'its own folder', 'node_modules'), names)
  make('its own folder', '')
  install(join(dir, 'hoisted', 'node_modules'), names)
  make('hoisted', 'packages/app')
  // A package beside the project, and its types at the root.
  install(join(dir, 'split', 'node_modules'), types)
  install(
    join(dir, 'split', 'packages/app/node_modules'),
    names.filter((name) => !types.includes(name)),
  )
  make('split', 'packages/app')
  for (const name of names) {
    const store = join(dir, 'pnpm', 'node_modules/.pnpm', `${name.replace('/', '+')}@1.0.0`)
    install(join(store, 'node_modules'), [name])
    link(join(store, 'node_modules', name), join(dir, 'pnpm', 'node_modules', name))
  }
  make('pnpm', '')
  install(join(dir, 'node16', 'node_modules'), names)
  make('node16', '', { module: 'nodenext', moduleResolution: 'nodenext' })
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const filesOf = (rule: { violations(): { file: string }[] }) =>
  rule
    .violations()
    .map((v) => basename(v.file, '.ts'))
    .sort()

const LAYOUTS = ['its own folder', 'hoisted', 'split', 'pnpm', 'node16']

/** The packages that each glob names, by the files that import one. */
const FOUND: [string, string[]][] = [
  ['typed', ['typed']],
  ['apart', ['apart', 'apart-part']],
  ['@scope/apart', ['scope-apart']],
  ['untyped', ['untyped', 'untyped-part', 'untyped-query', 'untyped-style']],
  ['@scope/untyped', ['scope-untyped']],
  ['@scope', ['scope-apart', 'scope-untyped']],
  ['alone', ['alone']],
  ['*', OF_A_PACKAGE],
  ['{typed,untyped}', ['typed', 'untyped', 'untyped-part', 'untyped-query', 'untyped-style']],
  // One that nothing is installed of is no package by its name, and neither is a broken alias.
  ['absent', []],
  ['@', []],
]

const TWO_NAMES = ['broken-alias', 'scope-apart', 'scope-untyped', 'untyped-part']

describe.each(LAYOUTS)('with the packages in %s', (layout) => {
  const should = () => modules(projectOf(layout)).that().resideInFolder('**/src').should()
  const that = () => modules(projectOf(layout)).that().resideInFolder('**/src').and()

  describe.each(FOUND)('of the package %s', (name, found) => {
    const others = ALL.filter((file) => !found.includes(file))

    // From any folder, and with no `**/`, which names the project's own folder and no other.
    it.each([`**/node_modules/${name}/**`, `node_modules/${name}/**`])('%s', (glob) => {
      expect(filesOf(should().notImportFrom(glob))).toEqual(found)
      expect(filesOf(should().onlyImportFrom(`!${glob}`))).toEqual(found)
      expect(filesOf(should().onlyHaveTypeImportsFrom(glob))).toEqual(found)
      expect(filesOf(should().onlyImportFrom(glob))).toEqual(others)
      expect(filesOf(should().satisfy(dependOn(glob)))).toEqual(others)
      expect(filesOf(that().importFrom(glob).should().notExist())).toEqual(found)
      expect(filesOf(that().notImportFrom(glob).should().notExist())).toEqual(others)
    })
  })

  it('a list that lets every package in lets in one with no types', () => {
    const outside = ['absent', 'broken-alias', 'node']
    expect(filesOf(should().onlyImportFrom('**/src/**', '**/node_modules/**'))).toEqual(outside)
    expect(filesOf(should().notImportFrom('**/node_modules/**'))).toEqual(OF_A_PACKAGE)
  })

  it('finds the types by their own folder as before', () => {
    const typesAlone = ['alone', 'apart', 'scope-apart']
    expect(filesOf(should().notImportFrom('**/node_modules/@types/**'))).toEqual(typesAlone)
  })

  it('says the import as the file writes it', () => {
    const said = (glob: string) => {
      const found = should().notImportFrom(glob).violations()
      return found.map((v) => v.message).join('\n')
    }
    expect(said('**/node_modules/@scope/untyped/**')).toContain(
      'scope-untyped.ts imports "@scope/untyped" which matches forbidden',
    )
    const apart = said('**/node_modules/apart/**')
    expect(apart).toContain('apart.ts imports "apart" which matches forbidden')
    expect(apart).toContain('apart-part.ts imports "apart/lib/router" which matches forbidden')
  })

  // The name begins with a folder that these do not name, so it says nothing to them (bug 1279).
  it.each([
    // `untyped` has a file in `dist` and `apart` its own in `lib`: that is not the project's `src/lib`.
    ['**/lib/**', ['apart-part', 'own']],
    ['**/dist/**', ['untyped-style']],
    ['*/lib/**', ['apart-part', 'own']],
    ['**/*.js', []],
    ['node_modules', []],
    // `node_modules/untyped` is of two names, and so is `@scope/untyped`, which the file writes.
    ['*/*', TWO_NAMES],
    // Each glob that braces make is asked by itself, and the one with no `node_modules` finds none by that name.
    ['{**/node_modules/absent/**,*/*}', TWO_NAMES],
    ['{**/node_modules/typed/**,*/*}', [...TWO_NAMES, 'typed'].sort()],
  ])('%s finds what it did', (glob, found) => {
    expect(filesOf(should().notImportFrom(glob))).toEqual(found)
  })
})

// A baseline knows a finding by its message.
describe('a finding that was there before', () => {
  it.each([
    [['node_modules/typed/**'], 'node_modules/typed/index.d.ts'],
    [['node_modules/@types/**', 'node_modules/apart/**'], 'node_modules/@types/apart/index.d.ts'],
  ])('names the import as it did: %s', (globs, named) => {
    const found = modules(projectOf('its own folder'))
      .that()
      .resideInFile('**/src/{typed,apart}.ts')
      .should()
      .notImportFrom(...globs)
      .violations()
    expect(found.map((v) => v.message)).toEqual([
      expect.stringContaining(` imports "${named}" which matches forbidden [${globs.join(', ')}]`),
    ])
  })
})

describe('a package of the workspace', () => {
  const should = () => modules(projectOf('workspace')).that().resideInFolder('**/src').should()

  beforeAll(() => {
    const root = join(dir, 'workspace')
    install(join(root, 'node_modules'), ['untyped'])
    write(join(root, 'packages/ui'), {
      'package.json': json({
        name: '@own/ui',
        exports: { '.': './src/index.ts', './styles.css': './styles.css' },
      }),
      'src/index.ts': 'export const v = 1\n',
      'styles.css': 'a{}\n',
    })
    link(join(root, 'packages/ui'), join(root, 'node_modules/@own/ui'))
    write(join(root, 'packages/app'), {
      'tsconfig.json': config(),
      ...importing({ code: '@own/ui', style: '@own/ui/styles.css', untyped: 'untyped' }),
    })
    projects.set('workspace', project(join(root, 'packages/app/tsconfig.json')))
  })

  it('is its source, and so is its stylesheet', () => {
    expect(filesOf(should().onlyImportFrom('**/node_modules/**'))).toEqual(['code', 'style'])
    expect(filesOf(should().notImportFrom('**/node_modules/@own/**'))).toEqual([])
    expect(filesOf(should().notImportFrom('@own/ui/**'))).toEqual(['code', 'style'])
  })
})

// Node leads the name of a package, from a file in it, to what its `package.json` says in `exports`, and looks in no `node_modules`.
describe('a package that has a published one of its own name beside it', () => {
  const should = (manifest: Record<string, unknown>) => {
    const at = mkdtempSync(join(dir, 'own-name-'))
    install(join(at, 'node_modules'), ['untyped'])
    write(at, {
      'package.json': json({ name: 'untyped', ...manifest }),
      'tsconfig.json': config(),
      'part.js': CODE,
      ...importing({ whole: 'untyped', part: 'untyped/part.js', marked: 'untyped/part.js?raw' }),
    })
    return modules(project(join(at, 'tsconfig.json'))).should()
  }
  it('is not found in it where it has `exports`', () => {
    const own = () => should({ exports: { '.': './part.js', './part.js': './part.js' } })
    expect(filesOf(own().notImportFrom('**/node_modules/untyped/**'))).toEqual([])
    expect(filesOf(own().onlyImportFrom('**/node_modules/**'))).toEqual(['marked', 'part', 'whole'])
  })
  it('is found in it where it has none', () => {
    const found = filesOf(should({}).notImportFrom('**/node_modules/untyped/**'))
    expect(found).toEqual(['marked', 'part', 'whole'])
  })
})

// A project that the caller holds is read by another way, over the disk and in memory.
describe("a project of the caller's own ts-morph", () => {
  const held = (tsm: Project): ArchProject => ({
    tsConfigPath: '/w/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles().filter((f) => f.getFilePath().includes('/src/')),
  })
  const names = ['apart', 'scope-apart', 'untyped', 'untyped-part', 'absent']
  const imports = Object.fromEntries(names.map((name) => [name, IMPORTS[name] ?? '']))
  const over: Record<string, () => ArchProject> = {
    'over the disk': () =>
      held(new Project({ tsConfigFilePath: join(dir, 'hoisted/packages/app/tsconfig.json') })),
    'in memory': () => {
      const compilerOptions = { module: 99, moduleResolution: 100, types: [] }
      const tsm = new Project({ useInMemoryFileSystem: true, compilerOptions })
      for (const [name, files] of Object.entries(PACKAGES))
        for (const [file, text] of Object.entries(files))
          tsm.createSourceFile(`/w/node_modules/${name}/${file}`, text)
      for (const [file, text] of Object.entries(importing(imports)))
        tsm.createSourceFile(`/w/${file}`, text)
      return held(tsm)
    },
  }
  it.each(Object.keys(over))('%s', (how) => {
    const p = over[how]?.()
    if (p === undefined) throw new Error(how)
    const found = (glob: string) =>
      filesOf(modules(p).should().notImportFrom(glob)).filter((name) => names.includes(name))
    expect(found('**/node_modules/apart/**')).toEqual(['apart'])
    expect(found('**/node_modules/@scope/apart/**')).toEqual(['scope-apart'])
    expect(found('node_modules/untyped/**')).toEqual(['untyped', 'untyped-part'])
    expect(found('**/node_modules/absent/**')).toEqual([])
  })
})

describe('an import that a tsconfig leads to a package', () => {
  // To a file of JavaScript it leads to no file that TypeScript reads, and its name is no package's: that limit is in the record.
  it('is of that package, whatever its name', () => {
    const at = join(dir, 'aliased')
    install(join(at, 'node_modules'), Object.keys(PACKAGES))
    const paths = {
      server: ['./node_modules/@types/apart/index.d.ts'],
    }
    write(at, { 'tsconfig.json': config({ paths }), ...importing({ a: 'server' }) })
    const should = () => modules(project(join(at, 'tsconfig.json'))).should()
    expect(filesOf(should().notImportFrom('**/node_modules/apart/**'))).toEqual(['a'])
    expect(filesOf(should().notImportFrom('**/node_modules/server/**'))).toEqual([])
  })
})

// An import is allowed where any glob allows it, and what is told of a `!…` that takes nothing out rests on that (bug 1260). The
// name of a package's folder is one more name of an import, and is asked of some globs alone.
describe('a list with a `!…` for a package', () => {
  const only = (...globs: string[]) =>
    modules(projectOf('hoisted'))
      .that()
      .resideInFolder('**/src')
      .should()
      .onlyImportFrom(...globs)
      .violations()

  it.each([
    ['**/node_modules/**', '!**/node_modules/untyped/**'],
    ['**', '!**/node_modules/untyped/**'],
    ['node_modules/**', '!node_modules/untyped/**'],
    ['**/node_modules/@scope/**', '!**/node_modules/@scope/untyped/**'],
  ])('%s, %s finds nothing, and that is told', (allowed, not) => {
    const found = only(allowed, not)
    expect(found.map((v) => v.message).join('\n')).toContain('takes nothing out')
    expect(found).toHaveLength(1)
  })

  it('of dependOn() and of a selection asks as little, and that is told', () => {
    const globs = ['**/node_modules/**', '!**/node_modules/untyped/**'] as const
    const all = () => modules(projectOf('hoisted'))
    const needed = all()
      .should()
      .satisfy(dependOn(...globs))
    const leftOut = all()
      .that()
      .notImportFrom(...globs)
      .should()
      .notExist()
    for (const rule of [needed, leftOut])
      expect(rule.violations().map((v) => v.message)).toEqual([
        expect.stringContaining('takes nothing out'),
      ])
  })

  it('finds the package where no other glob allows it', () => {
    const found = only('**/src/**', '!**/node_modules/untyped/**')
    expect(found.map((v) => basename(v.file, '.ts')).sort()).toEqual([
      'untyped',
      'untyped-part',
      'untyped-query',
      'untyped-style',
    ])
  })
})
