/**
 * `doctor` and `diagnose()` name each glob that a rule forbids an import by and that nothing meets, and say what keeps the others
 * alive; `explain` shows what a rule declares missing (plan 1248).
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { diagnose, modules, project } from '../src/index.js'
import type { ArchProject } from '../src/index.js'

const FILES = {
  'package.json': '{ "name": "targets", "private": true, "type": "module" }\n',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [] }, "include": ["src"] }\n',
  'src/app/a.ts': "import { b } from '../infra/b.js'\nexport const a = b\n",
  'src/infra/b.ts': 'export const b = 1\n',
  'src/v2/c.ts': 'export const c = 1\n',
  'src/v2.ts': 'export const v2 = 1\n',
  // No file of the project's: what a build left behind.
  'src/old/cache/x.json': '{}\n',
  'apps/x.json': '{}\n',
}

const RULES = {
  'dead.rules.mjs': `
export default [
  modules(p).should().notImportFrom('src/infar/**', 'src/infra/**', 'src/old/**', 'knex').rule({ id: 't/dead' }),
  modules(p).should().onlyHaveTypeImportsFrom('src/gone/**').rule({ id: 't/types' }),
]
`,
  'right.rules.mjs': `
export default [
  modules(p).should().notImportFrom('src/infra/**', 'src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' }).rule({ id: 't/right', because: 'v1 is gone' }),
  modules(p).should().notImportFrom('src/infra/**').rule({ id: 't/plain' }),
]
`,
}

let dir: string
let p: ArchProject

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1248-targets-')))
  const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
  const head = `import { modules, project } from '${index}'\nconst p = project('tsconfig.json')\n`
  const rules = Object.entries(RULES).map(([name, text]) => [name, head + text] as const)
  for (const [name, text] of [...Object.entries(FILES), ...rules]) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  // The repository, so that the walk of the disk ends here.
  mkdirSync(join(dir, '.git'))
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** What the command says over a rule file, and how it ends. */
function run(...args: string[]): { said: string; out: string; status: number | null } {
  const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
  const ran = spawnSync(process.execPath, [cli, ...args], { cwd: dir, encoding: 'utf8' })
  return { said: `${ran.stdout}${ran.stderr}`, out: ran.stdout, status: ran.status }
}
/** The document that the command writes. */
const documentOf = (...args: string[]): unknown => JSON.parse(run(...args).out)

const INFAR = `nothing meets "src/infar/**", so the rule forbids nothing by it: no file that the project reads, no import of it, no installed package, and no file on disk under <dir>. "src/infra" is there (src/infra), and the rule forbids "src/infra/**" too: if it is meant, this glob can go. If it is right that nothing is there, not yet or no longer, declare it: .expectMissing('src/infar/**', { not: 'src/infra' }).`

describe('a glob that a rule forbids an import by, and that nothing meets', () => {
  it('is told by `doctor`, which says what keeps the others alive', () => {
    const { said, status } = run('doctor', 'dead.rules.mjs', '--format', 'terminal')
    expect(status).toBe(1)
    expect(said.replaceAll(dir, '<dir>')).toContain(INFAR)
    expect(said).toContain(".expectMissing('src/gone/**').")
    expect(said).toContain(
      'Globs that the rules forbid an import by: 5 (1 met by a file that the project reads, 1 met by the disk alone, 1 not asked, 2 met by nothing).',
    )
    expect(said).toContain('src/old/** (t/dead): src/old/cache/x.json')
  })

  it('is told in the document of doctor, with the ground of each', () => {
    expect(documentOf('doctor', 'dead.rules.mjs', '--format', 'json')).toMatchObject({
      findings: [
        { kind: 'dead-glob', rule: 't/dead', glob: 'src/infar/**', onDisk: 'absent' },
        { kind: 'dead-glob', rule: 't/types', glob: 'src/gone/**', onDisk: 'absent' },
      ],
      targets: [
        { rule: 't/dead', glob: 'src/infar/**', ground: 'none' },
        { rule: 't/dead', glob: 'src/infra/**', ground: 'project', at: 'src/infra/b.ts' },
        { rule: 't/dead', glob: 'src/old/**', ground: 'disk', at: 'src/old/cache/x.json' },
        { rule: 't/dead', glob: 'knex', ground: 'not-asked' },
        { rule: 't/types', glob: 'src/gone/**', ground: 'none' },
      ],
    })
  })

  it('is told by `diagnose()`, and not where it is declared', () => {
    const told = (...globs: string[]) =>
      modules(p)
        .should()
        .notImportFrom(...globs)
    const [found, ...more] = diagnose([told('src/infar/**', 'src/infra/**')])
    expect(more).toEqual([])
    expect(found).toMatchObject({ kind: 'dead-glob', position: 'condition', fault: 'no-match' })
    expect(found?.advice.replaceAll(dir, '<dir>')).toBe(INFAR)
    expect(diagnose([told('src/v1/**').expectMissing('src/v1/**', { not: 'src/v2' })])).toEqual([])
    // What `check` says of it is as it was.
    expect(told('src/infar/**').violations()).toHaveLength(0)
  })

  // Written from the project's folder, from `src`, and from there with a name beside it that is one slip away.
  it.each([
    ['src/gone/**', undefined, undefined],
    ['src/infar/**', 'src/infra/**', 'src/infra'],
    ['infra/**', 'src/infra/**', 'src/infra/**'],
    ['app/**', 'src/app/**', ['src/app/**', 'apps']],
  ])(
    'is told with a glob that reaches something, and a declaration that stands: %s',
    (glob, write, not) => {
      const forbids = (text: string) => modules(p).should().notImportFrom(text)
      const [found] = diagnose([forbids(glob)])
      const quoted = (names: string | string[]) =>
        Array.isArray(names) ? `[${names.map((name) => `'${name}'`).join(', ')}]` : `'${names}'`
      const option = not === undefined ? '' : `, { not: ${quoted(not)} }`
      expect(found?.advice).toContain(`declare it: .expectMissing('${glob}'${option}).`)
      const declared =
        not === undefined
          ? forbids(glob).expectMissing(glob)
          : forbids(glob).expectMissing(glob, { not })
      expect(declared.violations()).toHaveLength(0)
      expect(diagnose([declared])).toEqual([])
      if (write === undefined) return
      expect(found?.advice).toContain(`"${write}"`)
      expect(diagnose([forbids(write)])).toEqual([])
    },
  )

  // What the rule's other globs forbid already is not offered (bug 1278). `src/infra/b.ts` is there, imported as `b.js`.
  describe('beside another of the same rule', () => {
    const beside = (...globs: string[]) =>
      diagnose([
        modules(p)
          .should()
          .notImportFrom(...globs),
      ]).map(({ glob, advice }) => [glob, advice.replaceAll(dir, '<dir>')])

    it.each([
      [['src/infra/b.js', 'src/infra/b.ts']],
      [['src/infra/b.js', 'src/infra/b', 'src/infra/b.ts']],
      [['src/infra/b.{js,mjs}', 'src/infra/b.ts']],
      [['src/{infra,app}/*.js', 'src/infra/*.ts', 'src/app/*.ts']],
      [['{src/infra,src/v2}/{b,c}.js', 'src/infra/b.ts', 'src/v2/c.ts']],
    ])('is not told where that is the same module in another ending: %j', (globs) => {
      expect(beside(...globs)).toEqual([])
    })

    it('is told by itself, and beside one that nothing meets or that finds less', () => {
      const write = 'if it is meant, write "src/infra/b.ts".'
      expect(beside('src/infra/b.js')).toEqual([['src/infra/b.js', expect.stringContaining(write)]])
      expect(beside('src/gone/b.js', 'src/gone/b.ts')).toHaveLength(2)
      // A folder is not the module of its name, and `check` is red for it.
      expect(beside('src/v2', 'src/v2.ts')).toEqual([
        ['src/v2', expect.stringContaining('write "src/v2/**".')],
      ])
      const both = modules(p).should().notImportFrom('src/infra/b.js').andShould()
      const [found] = diagnose([both.onlyHaveTypeImportsFrom('src/infra/b.ts')])
      expect(found).toMatchObject({ glob: 'src/infra/b.js' })
      expect(found?.advice).toContain(write)
    })

    it.each([
      [
        ['src/infar/**', 'src/infra/**'],
        '"src/infra" is there (src/infra), and the rule forbids "src/infra/**" too: if it is meant, this glob can go.',
      ],
      [
        ['src/{infra,infar}/**'],
        '"src/infra" is there (src/infra), and the rule forbids "src/infra/**" too: if it is meant, this half can go.',
      ],
      [
        ['infra/**', 'src/infra/**'],
        'A glob is read from the project\'s folder, and "src/infra/**", which the rule forbids too, reaches src/infra/b.ts: if that is meant, this glob can go.',
      ],
      [
        ['src/infra', 'src/infra/**'],
        'The folder src/infra is there, and the glob matches it and nothing in it. The rule forbids "src/infra/**" too: this glob can go.',
      ],
    ])('is told that it can go where the rule forbids what is meant: %j', (globs, said) => {
      expect(beside(...globs)).toEqual([[expect.any(String), expect.stringContaining(said)]])
    })
  })

  it('is no finding of `doctor` where it is declared, and the ground says so', () => {
    const { said, status } = run('doctor', 'right.rules.mjs', '--format', 'terminal')
    expect([status, said]).toEqual([0, expect.stringContaining('1 declared missing')])
    expect(documentOf('doctor', 'right.rules.mjs', '--format', 'json')).toMatchObject({
      findings: [],
      targets: [{ ground: 'project' }, { glob: 'src/v1/**', ground: 'declared' }, {}],
    })
  })
})

/**
 * A ban on a package is never dead: it finds the package on the day that it comes. So a glob is asked as a path only where its first
 * name can be a folder that is there. Each row over a project that has none of the packages, and over one that has all of them and a
 * folder of each name that a package may have too.
 */
describe('a ban on a package that is not installed', () => {
  const scenes: Record<string, string[]> = {
    bare: [],
    installed: [
      'node_modules/@vendor/client/index.js',
      'node_modules/eslint-config-x/index.js',
      'node_modules/moment/index.js',
      'node_modules/knex/index.js',
      'node_modules/pg/index.js',
    ],
    folders: ['src/eslint-rules/x.ts', 'src/moment/x.ts', 'src/knex/x.ts', 'src/pg/x.ts'],
  }
  /** What `doctor` says of the globs, over a project with `files` beside the ones that every scene has. */
  function doctorOver(
    files: string[],
    globs: string[],
  ): { status: number | null; document: unknown } {
    const root = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1248-package-')))
    try {
      const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
      const written = {
        '.git/HEAD': '',
        'package.json': '{ "name": "x", "private": true, "type": "module" }\n',
        'tsconfig.json':
          '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "types": [] }, "include": ["src"] }\n',
        'src/app/a.ts': 'export const a = 1\n',
        ...Object.fromEntries(files.map((file) => [file, 'export const x = 1\n'])),
        'x.rules.mjs': `import { modules, project } from '${index}'\nexport default [modules(project('tsconfig.json')).should().notImportFrom(...${JSON.stringify(globs)}).rule({ id: 't/x' })]\n`,
      }
      for (const [name, text] of Object.entries(written)) {
        mkdirSync(dirname(join(root, name)), { recursive: true })
        writeFileSync(join(root, name), text)
      }
      const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
      const args = [cli, 'doctor', 'x.rules.mjs', '--format', 'json']
      const ran = spawnSync(process.execPath, args, { cwd: root, encoding: 'utf8' })
      return { status: ran.status, document: JSON.parse(ran.stdout) }
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  }
  //  the glob, and its ground with nothing there, with the packages, and with folders of their names
  const rows: [glob: string, bare: string, installed: string, folders: string][] = [
    // A scope, whole or by its packages.
    ['@vendor/*', 'not-asked', 'package', 'not-asked'],
    ['@vendor/**', 'not-asked', 'package', 'not-asked'],
    ['@vendor/*/**', 'not-asked', 'package', 'not-asked'],
    ['@ven*/**', 'not-asked', 'package', 'not-asked'],
    // One name is an import's text, whatever folder is of the name.
    ['eslint-*', 'not-asked', 'package', 'not-asked'],
    ['{knex,pg}', 'not-asked', 'package', 'not-asked'],
    ['discord.ts', 'not-asked', 'not-asked', 'not-asked'],
    // A path is asked where a folder has the name that it begins with, and only there.
    ['eslint-*/lib/**', 'not-asked', 'package', 'none'],
    ['{knex,pg}/lib/**', 'not-asked', 'package', 'none'],
    ['moment/locale/**', 'not-asked', 'package', 'none'],
    ['scr/infra/**', 'not-asked', 'not-asked', 'not-asked'],
    ['src/infar/**', 'none', 'none', 'none'],
    ['{src,app}/infar/**', 'none', 'none', 'none'],
    ['{src/infar,src/gone}/**', 'none', 'none', 'none'],
    ['*/infar/**', 'none', 'none', 'none'],
    ['**/infar/**', 'none', 'none', 'none'],
    ['./infar/**', 'none', 'none', 'none'],
    // Node's own modules are there by both of their names.
    ['node:*', 'package', 'package', 'package'],
    ['node:fs/**', 'package', 'package', 'package'],
    ['fs/*', 'package', 'package', 'package'],
    ['{fs,node:fs}/**', 'package', 'package', 'package'],
    ['node:test/**', 'not-asked', 'not-asked', 'not-asked'],
  ]
  it.each(Object.entries(scenes))('is no finding of doctor: %s', (scene, files) => {
    const targets = rows.map(([glob, bare, installed, folders]) => ({
      glob,
      ground: { bare, installed, folders }[scene],
    }))
    const all = targets.map(({ glob }) => glob)
    expect(doctorOver(files, all)).toMatchObject({ status: 1, document: { targets } })
    // Without those that are dead there is nothing to tell.
    const alive = targets.filter(({ ground }) => ground !== 'none').map(({ glob }) => glob)
    expect(doctorOver(files, alive)).toMatchObject({ status: 0, document: { findings: [] } })
  })
})

// Bug 1281: `'**/node_modules/@own/core/**'` was "met by a package", and no import of it is found by that.
describe('a ban on a package by its folder', () => {
  let root: string
  let own: ArchProject
  beforeAll(() => {
    root = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1281-doctor-')))
    const written = {
      '.git/HEAD': '',
      'package.json': '{ "name": "x", "dependencies": { "pg": "1" } }',
      'packages/core/package.json': '{ "name": "@own/core", "exports": "./index.ts" }',
      'packages/core/index.ts': 'export const core = 1\n',
      'node_modules/zod/package.json': '{ "name": "zod", "main": "index.js" }',
      'node_modules/zod/index.js': 'exports.z = 1\n',
      'app/tsconfig.json':
        '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
      'app/src/core.ts': "import * as x from '@own/core'\nexport const v = x\n",
      'app/src/knex.ts': "import * as x from 'knex/lib/client'\nexport const v = x\n",
      'app/src/zod.ts': "import * as x from 'zod'\nexport const v = x\n",
    }
    for (const [name, text] of Object.entries(written)) {
      mkdirSync(dirname(join(root, name)), { recursive: true })
      writeFileSync(join(root, name), text)
    }
    mkdirSync(join(root, 'node_modules/@own'))
    symlinkSync('../../packages/core', join(root, 'node_modules/@own/core'))
    own = project(join(root, 'app/tsconfig.json'))
  })
  afterAll(() => rmSync(root, { recursive: true, force: true }))
  const forbids = (...globs: string[]) =>
    modules(own)
      .should()
      .notImportFrom(...globs)
  const found = (glob: string) =>
    forbids(glob)
      .violations()
      .map((v) => v.message.split(' imports ')[0])

  it.each([
    ['**/node_modules/@own/core/**', '@own/core/**'],
    ['node_modules/@own/**', '@own/**'],
  ])('is dead where the package is a link to its source: %s', (glob, write) => {
    expect(found(glob)).toEqual([])
    const [dead, ...more] = diagnose([forbids(glob)])
    expect(more).toEqual([])
    expect(dead).toMatchObject({ kind: 'dead-glob', glob })
    expect(dead?.advice).toContain(
      `"@own/core" is in a node_modules as a link to its source, and an import of it leads there: write "${write}".`,
    )
    expect([found(write), diagnose([forbids(write)])]).toEqual([['core.ts'], []])
  })

  it('is told of the half that is dead, and not of the one that is alive', () => {
    const glob = '**/node_modules/{@own/core,zod}/**'
    expect(found(glob)).toEqual(['zod.ts'])
    expect(diagnose([forbids(glob)])).toMatchObject([{ glob: '**/node_modules/@own/core/**' }])
  })

  it('can go where the rule forbids the package by its name too', () => {
    const [dead, ...more] = diagnose([forbids('**/node_modules/@own/core/**', '@own/core/**')])
    expect([dead?.glob, more]).toEqual(['**/node_modules/@own/core/**', []])
    expect(dead?.advice).toContain('The rule forbids "@own/core/**" too: this glob can go.')
  })

  const doctorOver = (globs: string[]) => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    writeFileSync(
      join(root, 'x.rules.mjs'),
      `import { modules, project } from '${index}'\nexport default [modules(project('app/tsconfig.json')).should().notImportFrom(...${JSON.stringify(globs)}).rule({ id: 't/x' })]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    return (format: string) =>
      spawnSync(process.execPath, [cli, 'doctor', 'x.rules.mjs', '--format', format], {
        cwd: root,
        encoding: 'utf8',
      })
  }

  it('is no finding of `doctor` where the package is not installed, and it says what to write', () => {
    const globs = ['**/node_modules/zod/**', '**/node_modules/knex/**', '**/node_modules/pg/**']
    const doctor = doctorOver(globs)
    const { status, stdout } = doctor('json')
    expect([status, JSON.parse(stdout)]).toMatchObject([
      0,
      {
        findings: [],
        targets: [
          { ground: 'import' },
          { ground: 'not-asked', write: 'knex/**' },
          { ground: 'not-asked', write: 'pg/**' },
        ],
      },
    ])
    expect(doctor('terminal').stderr).toContain('    **/node_modules/knex/** (t/x): knex/**\n')
    // The file imports it, and only the glob that is offered finds that.
    expect([found('**/node_modules/knex/**'), found('knex/**')]).toEqual([[], ['knex.ts']])
  })

  it('says nothing to write where the rule forbids that package by its name too', () => {
    const { stdout } = doctorOver(['**/node_modules/pg/**', 'pg/**'])('json')
    expect(JSON.parse(stdout)).toMatchObject({ targets: [{ ground: 'not-asked' }, {}] })
    expect(stdout).not.toContain('"write"')
  })
})

describe('`explain` shows what a rule declares missing', () => {
  it('in JSON, for the rule that declares and for no other', () => {
    const document = documentOf('explain', 'right.rules.mjs')
    expect(document).toMatchObject({
      rules: [{ id: 't/right', declaredMissing: ['src/v1/**'] }, { id: 't/plain' }],
    })
    expect(document).not.toHaveProperty('rules.1.declaredMissing')
  })

  it('in the table and in the block for an agent', () => {
    const table = run('explain', 'right.rules.mjs', '--markdown').out
    expect(table).toMatch(/t\/right \|.*\(declared missing: `src\/v1\/\*\*`\)/)
    expect(table).not.toMatch(/t\/plain \|.*declared missing/)
    const agent = run('explain', 'right.rules.mjs', '--format', 'agent').out
    expect(agent).toContain('(declared missing: `src/v1/**`)')
  })
})
