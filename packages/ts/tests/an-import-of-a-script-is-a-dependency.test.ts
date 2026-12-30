import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import { Project } from 'ts-morph'
import { modules, project, slices } from '../src/index.js'
import { layeredArchitecture } from '../src/presets/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1190: TypeScript calls a file with no `import` and no `export` "not a module" and gives an import of
 * it no file, so the rules that go from file to file saw no import there: a layer that imports a higher
 * one's `setup.ts`, for what it does, was green. Each rule answers as it does with an `export {}` in the file.
 */
const SCRIPT = 'console.log(1)\n'
const FILES: Record<string, string> = {
  'src/ui/u.ts': "import '../db/setup.js'\nexport const u = 1\n",
  'src/ui/v.ts': "import '../db/setup.js?once'\nexport const v = 1\n",
  'src/ui/typed.ts': "import type {} from '../db/setup.js'\nexport const t = 1\n",
  // The way back, for a cycle of the two slices.
  'src/db/own.ts': "import './setup.js'\nimport '../ui/u.js'\nexport const o = 1\n",
  'src/db/alone.ts': 'console.log(1)\n',
}
const files = (setup: string) => ({ ...FILES, 'src/db/setup.ts': setup })

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1190-'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const onDisk = (name: string, setup: string): ArchProject => {
  const at = join(dir, name)
  const compilerOptions = { module: 'nodenext', moduleResolution: 'nodenext', types: [] }
  const config = { compilerOptions, include: ['src'] }
  const all = { ...files(setup), 'package.json': '{ "type": "module" }' }
  for (const [file, text] of Object.entries({ ...all, 'tsconfig.json': JSON.stringify(config) })) {
    mkdirSync(dirname(join(at, file)), { recursive: true })
    writeFileSync(join(at, file), text)
  }
  return project(join(at, 'tsconfig.json'))
}
const held = (_: string, setup: string): ArchProject => {
  const tsm = new Project({
    useInMemoryFileSystem: true,
    compilerOptions: { module: 199, moduleResolution: 99 },
  })
  tsm.createSourceFile('/package.json', '{ "type": "module" }')
  for (const [file, text] of Object.entries(files(setup))) tsm.createSourceFile(`/${file}`, text)
  return {
    tsConfigPath: '/tsconfig.json',
    _project: tsm,
    getSourceFiles: () => tsm.getSourceFiles(),
  }
}

const RULES: Record<string, (p: ArchProject) => { violations(): ArchViolation[] }> = {
  respectLayerOrder: (p) => layers(p).respectLayerOrder('db', 'ui'),
  'respectLayerOrder, without types': (p) =>
    layers(p).respectLayerOrder(['db', 'ui'], { ignoreTypeImports: true }),
  notDependOn: (p) => layers(p).notDependOn('db'),
  beFreeOfCycles: (p) => layers(p).beFreeOfCycles(),
  beImported: (p) => modules(p).that().resideInFolder('**/db/**').should().beImported(),
  onlyBeImportedVia: (p) =>
    modules(p).that().resideInFile('**/setup.ts').should().onlyBeImportedVia('**/db/**'),
}
const layers = (p: ArchProject) =>
  slices(p).assignedFrom({ ui: 'src/ui/**', db: 'src/db/**' }).should()
/** Each finding, with the file it stands in and its line, and no path of the project's own. */
const said = (found: ArchViolation[]) =>
  found.map((v) => `${basename(v.file)}:${String(v.line)} ${v.message.replaceAll(dir, '')}`)

describe.each([
  ['on disk', onDisk],
  ['held in memory', held],
])('%s', (where, load) => {
  it.each(Object.entries(RULES))('%s answers as of a module', (name, rule) => {
    const script = said(rule(load(`${name}-script`, SCRIPT)).violations())
    const module = said(rule(load(`${name}-module`, `${SCRIPT}export {}\n`)).violations())
    const plain = (all: string[]) => all.map((one) => one.replace(/-(script|module)\b/g, ''))
    expect(plain(script)).toEqual(plain(module))
    expect(script.length, where).toBeGreaterThan(0)
  })
})

it('names the import, and only a file that nothing imports is said to be imported by none', () => {
  const p = onDisk('named', SCRIPT)
  expect(said(layers(p).respectLayerOrder('db', 'ui').violations())).toEqual([
    expect.stringMatching(/^typed\.ts:1 /),
    expect.stringMatching(/^u\.ts:1 /),
    expect.stringMatching(/^v\.ts:1 /),
  ])
  const imported = modules(p).that().resideInFolder('**/db/**').should().beImported()
  expect(said(imported.violations())).toEqual([
    expect.stringMatching(/^alone\.ts:1 alone\.ts is not imported by any other module/),
    expect.stringMatching(/^own\.ts:1 own\.ts is not imported by any other module/),
  ])
})

it('the preset for layers sees it too', () => {
  const found = layeredArchitecture(onDisk('preset', SCRIPT), {
    layers: { db: '**/db/**', ui: '**/ui/**' },
    report: 'return',
  })
  const order = found.filter((v) => v.ruleId === 'preset/layered/layer-order')
  expect(order.map((v) => basename(v.file))).toEqual(['typed.ts', 'u.ts', 'v.ts'])
})
