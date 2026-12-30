import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { builtinModules } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { modules, project } from '../src/index.js'
import { dependOn } from '../src/conditions/dependency.js'
import { layeredArchitecture } from '../src/presets/index.js'
import type { ArchProject } from '../src/index.js'

/**
 * Bug 1240: `fs` and `node:fs` are one module, and a ban on one passed the other. An import of a module of
 * Node's own is asked by both names, whichever it writes. A glob stays a glob: `fs` says nothing of
 * `fs/promises`.
 */
/** The files of the project, each with the one module that it imports. */
const IMPORTS: Record<string, string> = {
  'fs-bare': 'fs',
  'fs-node': 'node:fs',
  'promises-bare': 'fs/promises',
  'promises-node': 'node:fs/promises',
  // Node has `test` with the prefix alone, so the bare name is the package's
  'test-package': 'test',
  'test-node': 'node:test',
  // A package of a name that Node has: a bare `util` is Node's own, and `util/` is the package
  'util-bare': 'util',
  'util-package': 'util/',
  // A name that Node has, and that the tsconfig leads to a file of the project
  'constants-own': 'constants',
  library: 'library',
}
const ALL = Object.keys(IMPORTS).sort()
const FS = ['fs-bare', 'fs-node']
const PROMISES = ['promises-bare', 'promises-node']

const PACKAGE = 'export declare const v: number\n'
let dir = ''
let p: ArchProject
function write(at: string, files: Record<string, string>): ArchProject {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(at, name)), { recursive: true })
    writeFileSync(join(at, name), text)
  }
  return project(join(at, 'tsconfig.json'))
}
const config = (more: Record<string, unknown> = {}) =>
  JSON.stringify({
    compilerOptions: { module: 'esnext', moduleResolution: 'bundler', types: [], ...more },
    include: ['src'],
  })
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1240-'))
  p = write(join(dir, 'app'), {
    'tsconfig.json': config({ paths: { constants: ['./own/constants.ts'] } }),
    'own/constants.ts': 'export const v = 1\n',
    ...Object.fromEntries(
      ['test', 'util', 'library'].flatMap((name) => [
        [`node_modules/${name}/package.json`, `{ "name": "${name}", "types": "index.d.ts" }`],
        [`node_modules/${name}/index.d.ts`, PACKAGE],
      ]),
    ),
    ...Object.fromEntries(
      Object.entries(IMPORTS).map(([file, name]) => [
        `src/${file}.ts`,
        `import * as x from '${name}'\nexport const v = x\n`,
      ]),
    ),
  })
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const filesOf = (rule: { violations(): { file: string }[] }) =>
  rule
    .violations()
    .map((v) => basename(v.file, '.ts'))
    .sort()

describe.each<[string[], string[]]>([
  [['fs'], FS],
  [['node:fs'], FS],
  [['fs', 'node:fs'], FS],
  [['fs/promises'], PROMISES],
  [['node:fs/promises'], PROMISES],
  [['fs/**'], [...FS, ...PROMISES]],
  [['node:fs/**'], [...FS, ...PROMISES]],
  [
    ['node:*', 'node:*/**'],
    [...FS, ...PROMISES, 'test-node', 'util-bare'],
  ],
  [['node:*'], [...FS, 'test-node', 'util-bare']],
  [['test'], ['test-package']],
  [['node:test'], ['test-node']],
  [['node:util'], ['util-bare']],
  [['util/'], ['util-package']],
  [['node:constants'], []],
  [['constants'], ['constants-own']],
  [['library'], ['library']],
  [['node:library'], []],
  [['!node:*'], ALL.filter((f) => ![...FS, 'test-node', 'util-bare'].includes(f))],
  [['!fs'], ALL.filter((f) => !FS.includes(f))],
])('%j', (globs, found) => {
  const others = ALL.filter((f) => !found.includes(f))
  found = [...found].sort()

  it('as a filter', () => {
    const that = () => modules(p).that().resideInFolder('**/src').and()
    expect(
      filesOf(
        that()
          .importFrom(...globs)
          .should()
          .notExist(),
      ),
    ).toEqual(found)
    expect(
      filesOf(
        that()
          .notImportFrom(...globs)
          .should()
          .notExist(),
      ),
    ).toEqual(others)
  })
  it('as a condition', () => {
    const should = () => modules(p).that().resideInFolder('**/src').should()
    expect(filesOf(should().notImportFrom(...globs))).toEqual(found)
    expect(filesOf(should().onlyHaveTypeImportsFrom(...globs))).toEqual(found)
    expect(filesOf(should().onlyImportFrom(...globs))).toEqual(others)
    expect(filesOf(should().satisfy(dependOn(...globs)))).toEqual(others)
  })
})

// Code for a browser has npm's `buffer` or `events` on purpose, and a bundler takes the package
describe.each(['dependencies', 'devDependencies', 'peerDependencies', 'optionalDependencies'])(
  'a package of a name of Node that %s ask for',
  (asks) => {
    const found = (...globs: string[]) => {
      const browser = write(join(dir, `browser-${asks}`), {
        'tsconfig.json': config(),
        'package.json': JSON.stringify({ [asks]: { buffer: '^6.0.3', util: '^0.12.5' } }),
        ...Object.fromEntries(
          // `events` was brought by another package
          ['buffer', 'util', 'events'].flatMap((name) => [
            [`node_modules/${name}/package.json`, `{ "name": "${name}", "types": "index.d.ts" }`],
            [`node_modules/${name}/index.d.ts`, PACKAGE],
          ]),
        ),
        'src/asked.ts': "import 'buffer'\nexport {}\n",
        'src/below.ts': "import 'util/types'\nexport {}\n",
        'src/hoisted.ts': "import 'events'\nexport {}\n",
        'src/node.ts': "import 'node:buffer'\nexport {}\n",
        // The nearest `package.json` says what its files ask for
        'src/inner/package.json': '{}',
        'src/inner/other.ts': "import 'buffer'\nexport {}\n",
      })
      return filesOf(
        modules(browser)
          .should()
          .notImportFrom(...globs),
      )
    }

    it('is that package, and no module of Node', () => {
      expect(found('node:*')).toEqual(['hoisted', 'node', 'other'])
      expect(found('node:buffer')).toEqual(['node', 'other'])
      expect(found('node:*', 'node:*/**')).toEqual(['hoisted', 'node', 'other'])
    })
    it('is found by its name, with the module of Node', () => {
      expect(found('buffer')).toEqual(['asked', 'node', 'other'])
      expect(found('util/types')).toEqual(['below'])
    })
  },
)

it('a finding names the import as it is written', () => {
  const said = (glob: string) =>
    modules(p)
      .that()
      .resideInFolder('**/src')
      .should()
      .notImportFrom(glob)
      .violations()
      .map((v) => v.message)
  expect(said('fs')).toEqual([
    'fs-bare.ts imports "fs" which matches forbidden [fs]',
    'fs-node.ts imports "node:fs" which matches forbidden [fs]',
  ])
  expect(said('node:fs')).toEqual([
    'fs-bare.ts imports "fs" which matches forbidden [node:fs]',
    'fs-node.ts imports "node:fs" which matches forbidden [node:fs]',
  ])
})

it('a package that one layer alone may import', () => {
  const found = (name: string) =>
    layeredArchitecture(p, {
      layers: { app: '**/src/**' },
      restrictedPackages: { '**/infra/**': [name] },
      report: 'builders',
    })
      .flatMap((rule) => rule.violations())
      .filter((v) => v.message.includes('forbidden'))
      .map((v) => basename(v.file, '.ts'))
      .sort()
  expect(found('fs')).toEqual(FS)
  expect(found('node:fs')).toEqual(FS)
})

it.each(['fs', 'node:fs'])('a glob that is misread is told over an import written %s', (name) => {
  const one = write(join(dir, `misread-${name.replace(':', '-')}`), {
    'tsconfig.json': config(),
    'src/a.ts': `import '${name}'\nexport {}\n`,
  })
  const said = modules(one).should().notImportFrom('node:\\fs').violations()
  expect(said.map((v) => v.message)).toEqual([
    expect.stringMatching(/^A glob of this rule's import condition passes over .*src\/a\.ts:1/),
  ])
})

// The names stand in the engine, for a host that is not Node has none to give. This holds them against the
// Node that runs the tests.
it('each module of the Node at hand', () => {
  const bare = builtinModules.filter((name) => !name.startsWith('node:'))
  const alone = builtinModules.filter((name) => name.startsWith('node:'))
  const files = [...bare, ...bare.map((name) => `node:${name}`), ...alone]
  const all = write(join(dir, 'all'), {
    'tsconfig.json': config(),
    ...Object.fromEntries(
      files.map((name, i) => [`src/m${String(i)}.ts`, `import '${name}'\nexport {}\n`]),
    ),
  })
  const found = (glob: string) =>
    filesOf(modules(all).that().importFrom(glob).should().notExist()).map(
      (file) => files[Number(file.slice(1))],
    )
  const one = (name: string) => [name, `node:${name}`].sort()
  expect(bare.map((name) => found(name).sort())).toEqual(bare.map(one))
  expect(bare.map((name) => found(`node:${name}`).sort())).toEqual(bare.map(one))
  expect(alone.map(found)).toEqual(alone.map((name) => [name]))
  expect(alone.map((name) => found(name.slice('node:'.length)))).toEqual(alone.map(() => []))
})
