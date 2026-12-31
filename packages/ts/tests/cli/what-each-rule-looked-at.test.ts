/**
 * A run says how much each rule looked at (plan 1285, bug 0174). A rule whose glob had come to match 2 files where it matched
 * 200 was green in the same words.
 *
 * These run the command that ships, on rules of a project on disk. The recorded runs of the command cannot show any of this:
 * they are the oracle's, which said nothing of it, and their replay leaves it out.
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

const CONFIG =
  '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [], "jsx": "preserve" }, "include": ["src"] }\n'

const FILES = {
  'package.json': '{ "name": "looked", "private": true, "type": "module" }\n',
  'tsconfig.json': CONFIG,
  'src/app/a.ts':
    "import { b } from '../infra/b.js'\nexport function a() {\n  return [1].map((n) => n + b())\n}\n",
  'src/app/view.tsx': 'export const view = <p><b>x</b></p>\n',
  'src/infra/b.ts':
    'export function b() {\n  return Number("1")\n}\nexport interface B { n: number }\nexport class Store {}\n',
  'src/infra/c.ts': 'export class Cache {}\nexport class Queue {}\nexport type C = string\n',
  // A project of its own, with one module.
  'other/tsconfig.json': CONFIG,
  'other/src/one.ts': 'export const one = 1\n',
}

let dir: string

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-1285-')))
  mkdirSync(join(dir, '.git'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

interface Ran {
  readonly out: string
  readonly err: string
  readonly status: number | null
}

/**
 * The command that ships, over a rule file whose rules are `rules`; on the terminal where `args` name no format, for the command
 * itself picks GitHub's on a runner of GitHub.
 */
function check(rules: string, ...args: string[]): Ran {
  const index = pathToFileURL(resolve(import.meta.dirname, '../../dist/index.js')).href
  const text = `import * as eess from '${index}'
const { byName, calls, checkAll, classes, crossLayer, crossProject, functions, jsxElements, modules, project, satisfyPairCondition, slices, smells, tsconfig, types, within } = eess
const p = project('tsconfig.json')
const other = project('other/tsconfig.json')
const inApp = () => modules(p).that().resideInFolder('**/src/app/**').should()
const every = () => modules(p).should()
export default [
${rules}
]
`
  writeFileSync(join(dir, 'arch.rules.mjs'), text)
  const cli = resolve(import.meta.dirname, '../../dist/cli/bin.js')
  const format = args.includes('--format') ? [] : ['--format', 'terminal']
  const ran = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs', ...args, ...format], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  return { out: ran.stdout, err: ran.stderr, status: ran.status }
}

/** What the run says after its summary. */
function said(ran: Ran): string[] {
  const [summary, ...after] = ran.err.split('\n').filter((line) => line !== '')
  expect(summary, ran.err).toMatch(/^\s*[✓✗] eess-ts — /)
  return after
}

/** The document of a run in JSON: its members in their order, and what each holds. */
function documentOf(ran: Ran): Map<string, unknown> {
  const document: unknown = JSON.parse(ran.out)
  if (typeof document !== 'object' || document === null) throw new Error(ran.out)
  return new Map(Object.entries(document))
}

const THREE = `
  inApp().notImportFrom('express').rule({ id: 'app/no-express' }),
  every().notImportFrom('lodash').rule({ id: 'no-lodash' }),
  modules(p).that().resideInFolder('**/src/legacy/**').should().notExist().rule({ id: 'no-legacy' }),
`
const EACH = [
  'what each rule looked at:',
  '  none of 4 modules: `no-legacy`',
  '  2 of 4 modules: `app/no-express`',
  '  all 4 modules: `no-lodash`',
]

describe('a run of a few rules says what each looked at', () => {
  it('on the terminal, after the summary', () => {
    const ran = check(THREE, '--format', 'terminal')
    expect(ran.out).toBe('')
    expect(said(ran)).toEqual(EACH.map((line) => `  ${line}`))
    expect(ran.status).toBe(0)
  })

  it('in the log of GitHub, and no annotation', () => {
    const ran = check(THREE, '--format', 'github')
    expect(ran.out).toBe(EACH.map((line) => `  ${line}\n`).join(''))
  })

  it('in JSON, an entry for each and one note, with the findings before the entries', () => {
    const ran = check(THREE, '--format', 'json')
    expect(ran.err).toBe('')
    const document = documentOf(ran)
    expect(document.get('summary')).toMatchObject({ total: 0, examined: null })
    expect(document.get('notes')).toEqual([
      {
        text: 'what each rule looked at: none of 4 modules: `no-legacy`; 2 of 4 modules: `app/no-express`; all 4 modules: `no-lodash`',
        warns: false,
      },
    ])
    expect(document.get('rules')).toEqual([
      {
        rule: 'that reside in folder matching "**/src/app/**" should not import from "express"',
        ruleId: 'app/no-express',
        examined: 2,
        of: 4,
        unit: 'modules',
        project: 'tsconfig.json',
      },
      {
        rule: 'should not import from "lodash"',
        ruleId: 'no-lodash',
        examined: 4,
        of: 4,
        unit: 'modules',
        project: 'tsconfig.json',
      },
      {
        rule: 'that reside in folder matching "**/src/legacy/**" should not exist',
        ruleId: 'no-legacy',
        examined: 0,
        of: 4,
        unit: 'modules',
        project: 'tsconfig.json',
      },
    ])
    expect([...document.keys()]).toEqual([
      'summary',
      'notes',
      'untestedAllowlists',
      'commentSuppressed',
      'violations',
      'rules',
    ])
  })

  it('and of one rule it is one line', () => {
    const one = check(`inApp().notImportFrom('express').rule({ id: 'app/no-express' })`)
    expect(said(one)).toEqual(['  `app/no-express` looked at 2 of 4 modules'])
  })

  it('and it is said of a run that fails too', () => {
    const red = check(`inApp().notImportFrom('**/infra/**').rule({ id: 'app/no-infra' })`)
    expect(red.status).toBe(1)
    expect(red.err).toMatch(
      / 1 of 1 rule failing .*\n {2}`app\/no-infra` looked at 2 of 4 modules\n/,
    )
  })
})

describe('each kind of rule says what it counts, and of how many', () => {
  const alike = `satisfyPairCondition('be alike', () => null)`
  it.each([
    ['modules', `inApp().notImportFrom('express')`, 2, 4],
    [
      'classes',
      `classes(p).that().haveNameMatching(/^(Cache|Store)$/).should().beExported()`,
      2,
      3,
    ],
    ['functions', `functions(p).that().haveNameMatching(/^b$/).should().beExported()`, 1, 2],
    ['types', `types(p).that().haveNameMatching(/^B$/).should().beExported()`, 1, 2],
    ['calls', `calls(p).that().onObject('eval').should().notExist()`, 0, 3],
    ['JSX elements', `jsxElements(p).that().areHtmlElements('i').should().notExist()`, 0, 2],
    [
      'callbacks',
      `within(calls(p)).functions().should().satisfy({ description: 'be', evaluate: () => [] })`,
      1,
      undefined,
    ],
    ['slices', `slices(p).matching('src/*/').should().beFreeOfCycles()`, 2, undefined],
    [
      'pairs',
      `crossLayer(p).layer('app', '**/src/app/**').layer('infra', '**/src/infra/**').mapping(() => true).forEachPair().should(${alike})`,
      4,
      undefined,
    ],
    ['function bodies', `smells.duplicateBodies(p).minLines(1)`, 2, undefined],
    ['settings', `tsconfig(p).requires({ strict: true })`, 1, undefined],
    [
      'subjects of both sides',
      `crossProject(p).side('a', functions(p), byName()).side('b', ['a', 'b']).beComplete()`,
      4,
      undefined,
    ],
  ])('%s', (unit, rule, examined, of) => {
    const ran = check(`${rule}.rule({ id: 'a/rule' })`, '--format', 'json')
    expect(ran.status, ran.out + ran.err).toBe(0)
    const entry = { ruleId: 'a/rule', examined, unit, project: 'tsconfig.json' }
    const whole = of === undefined ? {} : { of }
    const rules = documentOf(ran).get('rules')
    expect(rules).toMatchObject([{ ...entry, ...whole }])
    if (of === undefined) expect(rules).not.toHaveProperty('0.of')
  })
})

/** So many rules over all of the project, and `more` beside them. */
const beside = (many: number, more: string): string =>
  Array.from(
    { length: many },
    (_, n) => `every().notImportFrom('p${n}').rule({ id: 'p${n}' }),`,
  ).join('\n') + more

describe('a run of many rules names those that looked at least', () => {
  // Bug 0174: a glob that has come to match one file is green in the same words as one that matches them all.
  it('and one that has shrunk is among them', () => {
    const wide = check(
      beside(20, `inApp().notImportFrom('express').rule({ id: 'app/no-express' })`),
    )
    expect(said(wide)).toEqual([
      '  the rules that looked at least, of 21:',
      '    2 of 4 modules: `app/no-express`',
    ])
    const shrunk = `modules(p).that().resideInFile('**/a.ts').should().notImportFrom('express').rule({ id: 'app/no-express' })`
    expect(said(check(beside(20, shrunk)))[1]).toBe('    1 of 4 modules: `app/no-express`')
  })

  it('and where every rule looked at everything it says how much that is', () => {
    const all = check(beside(20, `functions(p).should().beExported()`))
    expect(said(all)).toEqual(['  every rule looked at everything: all 4 modules, all 2 functions'])
  })

  it('and rules of one name over several projects are named once, with the project where it looked at least', () => {
    const one = (project: string): string =>
      `modules(${project}).that().resideInFile('**/{a,one}.ts').should().notImportFrom('express').rule({ id: 'no-express' }),`
    const two = check(one('p') + one('other') + one('p'))
    expect(said(two)).toEqual([
      '  what each rule looked at:',
      '    1 of 4 modules: `no-express` \u00d72 in `tsconfig.json`',
      '    1 of 1 modules: `no-express` in `other/tsconfig.json`',
    ])
    const many = check(beside(8, one('p') + one('other')))
    expect(said(many)).toEqual([
      '  the rules that looked at least, of 10:',
      '    1 of 4 modules: `no-express` in `tsconfig.json` (the least of 2)',
    ])
  })
})

describe('rules in one receipt keep an entry each', () => {
  const RULES = `inApp().notImportFrom('express').rule({ id: 'a' }), every().notImportFrom('lodash').rule({ id: 'b' })`

  it('in a list that is handed to checkAll()', () => {
    const ran = check(`]; checkAll([${RULES}]); [`, '--format', 'github')
    expect(ran.out).toContain(
      '  what each rule looked at:\n    2 of 4 modules: `a`\n    all 4 modules: `b`\n',
    )
  })

  it('and in receipts that are merged', () => {
    const merged = `{ violations: () => eess.mergeCollectResults([${RULES}].map((rule) => rule.violations())) }`
    expect(said(check(merged))).toEqual([
      '  what each rule looked at:',
      '    2 of 4 modules: `a`',
      '    all 4 modules: `b`',
    ])
  })

  it('and a receipt that was made by hand, and does not say it, is counted', () => {
    const own = `{ violations: () => eess.collectResult([], { examined: 1 }) }`
    expect(said(check(`${own}, ${RULES}`))).toEqual([
      '  what each rule looked at (1 other rule does not say):',
      '    2 of 4 modules: `a`',
      '    all 4 modules: `b`',
    ])
    expect(said(check(own))).toEqual([])
  })

  it('and beside what one declares missing, which its entry holds too', () => {
    const ran = check(
      `every().notImportFrom('**/legacy/**').expectMissing('**/legacy/**').rule({ id: 'no-legacy' })`,
      '--format',
      'json',
    )
    const document = documentOf(ran)
    expect(document.get('rules')).toMatchObject([
      { ruleId: 'no-legacy', examined: 4, of: 4, declaredMissing: { '**/legacy/**': 0 } },
    ])
    expect(document.get('notes')).toEqual([
      { text: 'the rules declare missing: `**/legacy/**` (`no-legacy`)', warns: false },
      { text: '`no-legacy` looked at all 4 modules', warns: false },
    ])
  })
})
