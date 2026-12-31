import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { isBuiltin } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { Project } from 'ts-morph'
import type { SourceFile } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { createViolation, defineCondition, modules, project, workspace } from '../src/index.js'
import { dependOn } from '../src/conditions/dependency.js'
import { layeredArchitecture } from '../src/presets/index.js'
import type { ArchProject } from '../src/index.js'
import type { ArchViolation } from '@nielspeter/eess'

/**
 * Bug 1279: an import of a module of Node's own is asked by both its names (bug 1240), and the one that the
 * file does not write met a glob of the project's own folder: `**` + `/events/**`, a ban on `src/events`, was
 * red for `import 'node:events'`, and `onlyImportFrom()` of it let that import pass. The name that nobody
 * wrote is asked only of a glob that names the module.
 */
/** The files of the project, each with the one module that it imports. */
const IMPORTS: Record<string, string> = {
  'crypto-bare': 'crypto',
  'crypto-node': 'node:crypto',
  'crypto-own': '../crypto/hash.js',
  'events-bare': 'events',
  'events-node': 'node:events',
  'events-own': '../events/bus.js',
  'fs-bare': 'fs',
  'fs-node': 'node:fs',
}
const ALL = Object.keys(IMPORTS)
const but = (...left: string[]) => ALL.filter((file) => !left.includes(file))
const files = (more: Record<string, string> = {}): Record<string, string> => ({
  'package.json': '{ "type": "module" }',
  'src/events/bus.ts': 'export const v = 1\n',
  'src/crypto/hash.ts': 'export const v = 1\n',
  ...Object.fromEntries(
    Object.entries(IMPORTS).map(([file, name]) => [
      `src/app/${file}.ts`,
      `import * as x from '${name}'\nexport const v = x\n`,
    ]),
  ),
  ...more,
})

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1279-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
let made = 0
function onDisk(all = files(), options: Record<string, unknown> = {}, include = ['src']) {
  const at = join(dir, `p${String(made++)}`)
  const compilerOptions = {
    module: 'esnext',
    moduleResolution: 'bundler',
    ignoreDeprecations: '5.0',
    types: [],
    ...options,
  }
  const config = JSON.stringify({ compilerOptions, include })
  for (const [file, text] of Object.entries({ 'tsconfig.json': config, ...all })) {
    mkdirSync(dirname(join(at, file)), { recursive: true })
    writeFileSync(join(at, file), text)
  }
  return project(join(at, 'tsconfig.json'))
}
function inMemory(all: Record<string, string>, root = '/app'): ArchProject {
  const tsm = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { module: 199, moduleResolution: 99 },
  })
  for (const [file, text] of Object.entries(all)) tsm.createSourceFile(`${root}/${file}`, text)
  return {
    tsConfigPath: `${root}/tsconfig.json`,
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
}

type Judged = { violations(): { file: string }[] }
const filesOf = (rule: Judged) => [
  ...new Set(rule.violations().map((v) => basename(v.file, '.ts'))),
]
const sorted = (names: string[]) => [...names].sort()
const app = (p: ArchProject) => modules(p).that().resideInFolder('src/app')
/** The files whose import `glob` finds, where the step is asked of every file. */
const found = (p: ArchProject, glob: string) => sorted(filesOf(app(p).should().notImportFrom(glob)))

/** A glob, and the files whose import it finds, in a project with `src/events` and `src/crypto`. */
const FORMS: [string, string[]][] = [
  // A folder of the project's own: what a file writes is matched, and no more
  ['**/events/**', ['events-bare', 'events-own']],
  ['**/crypto/**', ['crypto-bare', 'crypto-own']],
  ['**/events', ['events-bare']],
  ['./events/**', ['events-bare']],
  ['./events', ['events-bare']],
  ['*/events/**', ['events-own']],
  ['src/events/**', ['events-own']],
  ['??/**', ['fs-bare']],
  ['*:events', ['events-node']],
  ['!**/events/**', but('events-bare', 'events-own')],
  ['!**/events', but('events-bare')],
  // The module, whichever name the glob has
  ['events', ['events-bare', 'events-node']],
  ['node:events', ['events-bare', 'events-node']],
  ['events/**', ['events-bare', 'events-node']],
  ['node:events/**', ['events-bare', 'events-node']],
  ['e*s', ['events-bare', 'events-node']],
  ['@(events|fs)', ['events-bare', 'events-node', 'fs-bare', 'fs-node']],
  ['node:*', but('crypto-own', 'events-own')],
  ['!events', but('events-bare', 'events-node')],
  ['!events/**', but('events-bare', 'events-node')],
  ['!node:events', but('events-bare', 'events-node')],
  // Each half of its braces by itself
  ['{fs,events}', ['events-bare', 'events-node', 'fs-bare', 'fs-node']],
  ['{fs,**/events/**}', ['events-bare', 'events-own', 'fs-bare', 'fs-node']],
  ['{**/crypto,{fs,./events}}', ['crypto-bare', 'events-bare', 'fs-bare', 'fs-node']],
  ['{fs,src/events}/**', ['events-own', 'fs-bare', 'fs-node']],
  ['{node:*,zod}/**', but('crypto-own', 'events-own')],
  ['!{fs,**/events/**}', but('events-bare', 'events-own', 'fs-bare', 'fs-node')],
  // Every name but one is no name of a module
  ['!(events)', but('events-bare', 'events-own', 'crypto-own')],
  ['[^e]*', but('events-bare', 'events-own', 'crypto-own')],
]

describe.each(FORMS)('%s', (glob, meets) => {
  let p: ArchProject
  beforeAll(() => {
    p = onDisk()
  })
  const has = (rule: Judged, files: string[]) =>
    expect(sorted(filesOf(rule))).toEqual(sorted(files))

  it('as a condition', () => {
    const should = () => app(p).should()
    has(should().notImportFrom(glob), meets)
    has(should().notImportFromWithOptions([glob], { ignoreTypeImports: true }), meets)
    has(should().onlyHaveTypeImportsFrom(glob), meets)
    has(should().onlyImportFrom(glob), but(...meets))
    has(should().onlyImportFromWithOptions([glob], { ignoreTypeImports: true }), but(...meets))
    has(should().satisfy(dependOn(glob)), but(...meets))
  })

  it('as a filter', () => {
    has(app(p).and().importFrom(glob).should().notExist(), meets)
    has(app(p).and().notImportFrom(glob).should().notExist(), but(...meets))
  })

  it('in a preset', () => {
    const said = (builders: { violations(): ArchViolation[] }[], id: string) => ({
      violations: () => builders.flatMap((b) => b.violations()).filter((v) => v.ruleId === id),
    })
    const layers = { outer: 'src/none/**', app: 'src/app/**' }
    const restricted = layeredArchitecture(p, {
      layers,
      restrictedPackages: { 'src/none/**': [glob] },
      report: 'builders',
    })
    has(said(restricted, 'preset/layered/restricted-packages'), meets)
    const strict = layeredArchitecture(p, {
      layers,
      shared: [glob],
      strict: true,
      report: 'builders',
    })
    has(said(strict, 'preset/layered/innermost-isolation'), but(...meets))
  })
})

// With a slash after its first name, a glob is of the folder of that name, where the project has one.
describe('events/**', () => {
  const V = 'export const v = 1\n'
  const OTHER = { 'src/other/a.ts': V }
  /** Where a path of the project begins with the name `events`. */
  const PLACES: Record<string, () => ArchProject> = {
    'a folder at the root that is read': () =>
      onDisk(files({ 'events/top.ts': V }), {}, ['src', 'events']),
    'a folder at the root that is on the disk alone': () =>
      onDisk(files({ 'events/x.json': '{}' })),
    'a folder of a project held in memory': () => inMemory(files({ 'events/top.ts': V })),
    'a folder that baseUrl leads to': () => onDisk(files(), { baseUrl: 'src' }),
    'a key of paths': () => onDisk(files(OTHER), { paths: { 'events/*': ['./src/other/*'] } }),
  }
  it.each(Object.entries(PLACES))('%s', (_, make) => {
    const p = make()
    expect(found(p, 'events/**')).toEqual(['events-bare'])
    expect(found(p, 'event?/**')).toEqual(['events-bare'])
    expect(found(p, '{fs,events}/**')).toEqual(['events-bare', 'fs-bare', 'fs-node'])
    expect(found(p, '{zod,{fs,events}}/**')).toEqual(['events-bare', 'fs-bare', 'fs-node'])
    // One name is what an import writes, and `node:events` is no folder's
    expect(found(p, 'events')).toEqual(['events-bare', 'events-node'])
    expect(found(p, 'node:events/**')).toEqual(['events-bare', 'events-node'])
  })
  it('a folder at the root of another project of the workspace', () => {
    const [one, other] = [onDisk(), onDisk({ 'src/a.ts': V, 'events/x.json': '{}' })]
    const both = workspace([one.tsConfigPath, other.tsConfigPath])
    expect(found(both, 'events/**')).toEqual(['events-bare'])
    expect(found(both, 'fs/**')).toEqual(['fs-bare', 'fs-node'])
  })
  it('a key of paths that is the whole name', () => {
    const p = onDisk(files(OTHER), { paths: { events: ['./src/other/a.ts'] } })
    // What `events` leads to is a file of the project, and no module of Node's
    expect(found(p, 'events/**')).toEqual(['events-bare'])
    expect(found(p, 'node:events/**')).toEqual(['events-node'])
  })
  /** Where none does: what bears the name is no folder, or is elsewhere. */
  const ELSEWHERE: Record<string, () => ArchProject> = {
    'a file at the root': () => onDisk(files({ events: '' })),
    'no folder of a project held in memory': () => inMemory(files()),
    'a folder on the disk where a project is held in memory': () => {
      const { tsConfigPath } = onDisk(files({ 'events/x.json': '{}' }))
      return inMemory(files(), dirname(tsConfigPath))
    },
    'a folder in another': () => onDisk(files({ 'lib/events/x.json': '{}' })),
  }
  it.each(Object.entries(ELSEWHERE))('%s', (_, make) => {
    expect(found(make(), 'events/**')).toEqual(['events-bare', 'events-node'])
  })
})

// What nothing is there to meet may be declared so, and an import of Node's module is not there for a folder.
it('a declaration that a folder is missing does not expire by an import of node:events', () => {
  const p = onDisk({ 'src/a.ts': "import 'node:events'\nexport {}\n" })
  const declared = (glob: string) =>
    modules(p).should().notImportFrom(glob).expectMissing(glob).violations()
  expect(declared('**/events/**').map((v) => v.message)).toEqual([])
  expect(declared('events/**').map((v) => v.message)).toEqual(
    expect.arrayContaining([
      expect.stringContaining(
        `.expectMissing('events/**') has expired: "node:events", which src/a.ts:1 imports, is there`,
      ),
    ]),
  )
})

// `notImportFrom('fs')` finds `node:fs` too, so to have the prefix written a rule reads the text, as docs/modules.md shows.
it('a rule that wants the prefix written', () => {
  const writeThePrefix = defineCondition<SourceFile>(
    'write a module of Node with "node:"',
    (all, context) =>
      all.flatMap((file) =>
        [...file.getImportDeclarations(), ...file.getExportDeclarations()].flatMap((found) => {
          const name = found.getModuleSpecifierValue()
          if (name === undefined || name.startsWith('node:') || !isBuiltin(name)) return []
          const message = `${file.getBaseName()} writes "${name}": write "node:${name}"`
          return [createViolation(found, message, context)]
        }),
      ),
  )
  const p = onDisk({
    'src/right.ts':
      "import 'node:fs'\nimport 'zod'\nexport * from 'node:path'\nexport const v = 1\n",
    'src/wrong.ts':
      "import type { Stats } from 'fs'\nexport * from 'path'\nexport type S = Stats\n",
  })
  const said = modules(p).should().satisfy(writeThePrefix).violations()
  expect(said.map((v) => v.message).sort()).toEqual([
    'wrong.ts writes "fs": write "node:fs"',
    'wrong.ts writes "path": write "node:path"',
  ])
})
