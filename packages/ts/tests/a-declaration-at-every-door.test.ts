/**
 * Every door that reads a rule reads `.expectMissing()` too (plan 1248). `doctor` and `diagnose()` did not: a rule
 * over modules could not be diagnosed, and a layer that is declared missing was told as a dead glob.
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  checkAll,
  crossLayer,
  diagnose,
  modules,
  project,
  satisfyPairCondition,
  slices,
} from '../src/index.js'
import type { ArchProject } from '../src/index.js'

const FILES = {
  'package.json': '{ "name": "doors", "private": true, "type": "module" }\n',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [] }, "include": ["src"] }\n',
  'src/app/a.ts': "import { b } from '../infra/b.js'\nexport const a = b\n",
  'src/infra/b.ts': 'export const b = 1\n',
}

const RULES = `
const p = project('tsconfig.json')
const alike = satisfyPairCondition('be alike', () => null)
export default [
  modules(p).should().notImportFrom('src/none/**').expectMissing('src/none/**').rule({ id: 'd/glob' }),
  slices(p).assignedFrom({ app: 'src/app/**', infra: 'src/infra/**', data: 'src/data/**' }).should().respectLayerOrder('app', 'infra', 'data').expectMissing('data').rule({ id: 'd/slice' }),
  slices(p).matching('src/*/').should().notDependOn('gone').expectMissing('gone').rule({ id: 'd/name' }),
  crossLayer(p).layer('app', 'src/app/**').layer('infra', 'src/infra/**').layer('web', 'src/web/**').mapping(() => true).forEachPair().should(alike).expectMissing('web').rule({ id: 'd/layer' }),
]
`

let dir: string
let p: ArchProject

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1248-doors-')))
  // A repository of its own, so that nothing outside the folder is read.
  mkdirSync(join(dir, '.git'))
  const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
  const imports = `import { crossLayer, modules, project, satisfyPairCondition, slices } from '${index}'\n`
  for (const [name, text] of Object.entries({ ...FILES, 'arch.rules.mjs': imports + RULES })) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** What the command says over the rule file, and how it ends. */
function run(...args: string[]): { said: string; out: string; status: number | null } {
  const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
  const ran = spawnSync(process.execPath, [cli, ...args], { cwd: dir, encoding: 'utf8' })
  return { said: `${ran.stdout}${ran.stderr}`, out: ran.stdout, status: ran.status }
}

const alike = satisfyPairCondition('be alike', () => null)
const rules = {
  'a glob': (glob = 'src/none/**') =>
    modules(p).should().notImportFrom(glob).expectMissing(glob).rule({ id: 'd/glob' }),
  'a slice': (glob = 'src/data/**') =>
    slices(p)
      .assignedFrom({ app: 'src/app/**', infra: 'src/infra/**', data: glob })
      .should()
      .respectLayerOrder('app', 'infra', 'data')
      .expectMissing('data')
      .rule({ id: 'd/slice' }),
  'a layer': (glob = 'src/web/**') =>
    crossLayer(p)
      .layer('app', 'src/app/**')
      .layer('infra', 'src/infra/**')
      .layer('web', glob)
      .mapping(() => true)
      .forEachPair()
      .should(alike)
      .expectMissing('web')
      .rule({ id: 'd/layer' }),
}

describe('eess-ts reads what a rule declares missing', () => {
  it.each([
    ['check', []],
    ['check', ['--format', 'json']],
    ['check', ['--format', 'github']],
    ['explain', []],
    ['doctor', []],
    ['doctor', ['--format', 'json']],
  ])('at %s %j', (command, more) => {
    const { said, status } = run(command, 'arch.rules.mjs', ...more)
    expect(said).not.toMatch(/declined|could not be loaded|dead-glob|no-match/)
    expect(status).toBe(0)
  })

  it('and doctor has no finding', () => {
    const document: unknown = JSON.parse(run('doctor', 'arch.rules.mjs', '--format', 'json').out)
    const targets = [{ rule: 'd/glob', glob: 'src/none/**', ground: 'declared' }]
    expect(document).toMatchObject({ findings: [], loadFailures: [], targets })
  })

  it('and each run of one process says its own, as `--watch` makes them', () => {
    const check = pathToFileURL(resolve(import.meta.dirname, '../dist/cli/commands/check.js')).href
    const twice = `const { runCheck } = await import('${check}')
      for (const run of [1, 2]) await runCheck({ ruleFiles: ['arch.rules.mjs'], format: 'json', fresh: true })`
    const ran = spawnSync(process.execPath, ['--input-type=module', '-e', twice], {
      cwd: dir,
      encoding: 'utf8',
    })
    const line =
      'the rules declare missing: `src/none/**` (`d/glob`); `data` (`d/slice`); `gone` (`d/name`); `web` (`d/layer`)'
    expect(ran.stdout.split(line)).toHaveLength(3)
    expect(ran.stdout).not.toMatch(/; `src\/none|"rule": ""/)
  })
})

describe('diagnose()', () => {
  it.each(Object.entries(rules))('has no finding for %s that is declared', (_, rule) => {
    expect(diagnose([rule()])).toEqual([])
    expect(() => checkAll([rule()])).not.toThrow()
  })

  it('still tells of a layer that is not declared, and of a glob that can never match', () => {
    const undeclared = slices(p)
      .assignedFrom({ app: 'src/app/**', data: 'src/data/**', old: 'src/old/**' })
      .should()
      .respectLayerOrder('app', 'data', 'old')
      .expectMissing('data')
    expect(diagnose([undeclared]).map((found) => found.origin)).toEqual([
      'assignedFrom({ old: "src/old/**" })',
    ])
    const dotted = diagnose([rules['a slice']('../src/data/**')])
    expect(dotted.map((found) => found.fault)).toEqual(['unanchored'])
  })

  it('has none for layers of which each pair has one that is declared', () => {
    const rule = crossLayer(p)
      .layer('app', 'src/app/**')
      .layer('web', 'src/web/**')
      .mapping(() => true)
      .forEachPair()
      .should(alike)
    expect(diagnose([rule.expectMissing('web')])).toEqual([])
    expect(diagnose([rule]).map((found) => found.kind)).toEqual(['dead-glob'])
  })
})
