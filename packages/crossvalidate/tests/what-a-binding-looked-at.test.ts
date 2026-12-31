/**
 * A rule of each dialect says how much it looked at, and one that compares two sides says how many each side holds (plan 1285,
 * phase 5). An index that had fallen from 28 rows to one was green in the same words where the rule asked one direction, and the
 * sum of both sides does not show it.
 *
 * These run the command that ships over one rule file, which every dialect's rules stand in; what eess-ts's own say is held in
 * `packages/ts/tests/cli/what-each-rule-looked-at.test.ts`.
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

const ADR = (title: string): string => `# ${title}

## Enforcement

| Clause | Tier | Mechanism | Status |
| --- | --- | --- | --- |
| one | 2 | \`tests/a.cases.ts\` · \`it('adds')\` | gated |
| two | 5 | review | manual |
`

const FILES = {
  'package.json': '{ "name": "looked", "private": true, "type": "module" }\n',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "NodeNext", "moduleResolution": "NodeNext", "strict": true, "types": [] }, "include": ["src", "tests"] }\n',
  'src/a.ts': 'export class Store {}\nexport class Cache {}\n',
  'tests/a.cases.ts': `declare function it(name: string, fn?: () => void): void
it('adds', () => {})
it('subtracts', () => {})
it('jobs.feature › Run a job', () => {})
export {}
`,
  'adr/README.md': '# Index\n\n| ADR | Title |\n| --- | --- |\n| 001 | one |\n| 002 | two |\n',
  'adr/001-one.md': ADR('One'),
  'adr/002-two.md': ADR('Two'),
  'docs/a.md': `# Entity: Job

**Owner:** Ann

**Status:** open

See [b](b.md), [the site](https://example.com) and bug 12; \`src/a.ts:1\`, \`features/jobs.feature\` · 'Run a job'.

## Properties

| Property | Type |
| --- | --- |
| id | UUID |

\`\`\`mermaid
erDiagram
    Job {
        UUID id PK
    }
\`\`\`
`,
  'docs/b.md': `# B

**Owner:** Bo

See [a](a.md), bug 13 and [bug 14](a.md).

\`\`\`mermaid
classDiagram
    class Store
\`\`\`

\`\`\`ts
const n = 1
\`\`\`
`,
  'work/one.md': '# One\n\nState: Done\n\n- [x] built\n- [ ] told: deferred→next\n',
  'work/two.md': '# Two\n\nState: Draft\n\n- [ ] build\n',
  'features/jobs.feature':
    'Feature: Jobs\n\n  Scenario: Run a job\n    Given a job\n\n  @later\n  Scenario: Stop a job\n    Given a job\n',
  'classes.mmd':
    'classDiagram\n    class Store\n    class Cache\n    class Queue\n    <<abstract>> Queue\n',
}

let dir: string

beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-crossvalidate-1285-')))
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

const built = (path: string): string =>
  pathToFileURL(resolve(import.meta.dirname, '../..', path)).href

/** The command that ships, over a rule file whose rules are `rules`. */
function check(rules: string, format: string): Ran {
  const text = `import { correspondence, CorrespondenceBuilder } from '${built('core/dist/index.js')}'
import { crossProject, functions, byName, project } from '${built('ts/dist/index.js')}'
import * as md from '${built('md/dist/index.js')}'
import { adrEnforcement } from '${built('md/dist/rules/adr.js')}'
import { honestyAtClose } from '${built('md/dist/rules/ledger.js')}'
import { features, scenarios } from '${built('gherkin/dist/index.js')}'
import { classes, diagram } from '${built('mermaid/dist/index.js')}'
import { adrCitationsResolve } from '${built('crossvalidate/dist/md-ts.js')}'
import { embeddedDiagramsMatchCode } from '${built('crossvalidate/dist/md-mermaid.js')}'
import { tableErAgree } from '${built('crossvalidate/dist/md-mermaid-er.js')}'
import { scenarioCitationsResolve } from '${built('crossvalidate/dist/md-gherkin.js')}'
import { scenarioExemptionsCurrent, scenarioTestsResolve, scenariosCovered } from '${built('crossvalidate/dist/gherkin-ts.js')}'
import { diagramMatchesCode } from '${built('crossvalidate/dist/mermaid-ts.js')}'

const p = project('tsconfig.json')
const c = md.corpus({ roots: ['docs/**'] })
const adrs = md.corpus({ roots: ['adr/**'] })
const work = md.corpus({ roots: ['work/**'] })
const set = features({ roots: ['features/**'] })
const drawn = diagram('classes.mmd')
const report = 'return'
const receipt = (violations) => ({ violations })
const parser = {
  name: 'none',
  version: '1',
  canaries: [{ text: 'x', expect: 'invalid' }],
  parse: (texts) => texts.map((text) => text === 'x' ? { outcome: 'invalid', message: 'x', line: null, remedy: 'x' } : { outcome: 'valid' }),
}
const parsed = await md.parseCodeBlocks(c, { language: 'mermaid', parser })
const named = (label, names) => ({ elements: names.map((name) => ({ name })), label, identify: (one) => ({ name: one.name }) })
export default [
${rules}
]
`
  writeFileSync(join(dir, 'arch.rules.mjs'), text)
  const cli = resolve(import.meta.dirname, '../../ts/dist/cli/bin.js')
  const ran = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs', '--format', format], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  return { out: ran.stdout, err: ran.stderr, status: ran.status }
}

/** The entries of a run's report in JSON, of rules that are all green. */
function entries(rules: string): unknown {
  const ran = check(rules, 'json')
  expect(ran.status, ran.out + ran.err).toBe(0)
  const report: unknown = JSON.parse(ran.out)
  return typeof report === 'object' && report !== null ? Reflect.get(report, 'rules') : undefined
}

/** What a run says after its summary. */
function said(rules: string): string[] {
  const ran = check(rules, 'terminal')
  const [summary, ...after] = ran.err.split('\n').filter((line) => line !== '')
  expect(summary, ran.err).toMatch(/^\s*✓ eess-ts — /)
  return after
}

/** A rule's own words, which its other tests hold. */
const inWords: unknown = expect.any(String)

describe('each rule over documents, scenarios and a diagram says what it counts, and of how many', () => {
  it.each([
    [
      'documents',
      1,
      2,
      `md.docs(c).that().resideInFile('docs/a.md').should().haveSection('Properties')`,
    ],
    ['links', 3, 4, `md.links(c).that().areInternal().should().resolve()`],
    ['pointers', 1, 1, `md.pointers(c).should().resolve()`],
    [
      'sections',
      1,
      3,
      `md.sections(c).that().areNamed('Properties').should().satisfy(whole('a section'))`,
    ],
    ['task items', 2, 3, `md.taskItems(work).that().areOpen().should().haveTextMatching(/./)`],
    // Of every row of every table, for a table that has lost its heading is in no other number.
    [
      'rows',
      2,
      6,
      `md.rows(adrs, { section: 'Index', columns: { adr: /^ADR$/ } }).should().satisfy(whole('a row'))`,
    ],
    [
      'mentions',
      1,
      3,
      `md.mentions(c, { pattern: /bug \\d+/g }).that().satisfy(md.areLinked()).should().satisfy(whole('a bug'))`,
    ],
    [
      'terms',
      1,
      2,
      `md.terms(c, { label: /\\*\\*Owner:\\*\\*/ }).that().resideInFile('docs/a.md').should().resolveAgainst(/^Ann$/)`,
    ],
    [
      'fields',
      1,
      1,
      `md.fields(c, { label: 'Status', forms: ['bold'] }).should().resolveAgainst(/^open$/)`,
    ],
    ['mermaid blocks', 2, 2, `md.codeBlocks(parsed).should().parse()`],
    ['scenarios', 1, 2, `scenarios(set).that().haveTag('later').should().haveUniqueTitles()`],
    [
      'diagram classes',
      1,
      3,
      `classes(drawn).that().areAbstract().should().satisfy(whole('a class'))`,
    ],
  ])('%s', (unit, examined, of, rule) => {
    const whole = `...(() => { const whole = (description) => ({ description, evaluate: () => [] }); return [${rule}.rule({ id: 'a/rule' })] })()`
    expect(entries(whole)).toEqual([{ rule: inWords, ruleId: 'a/rule', examined, of, unit }])
  })
})

describe('a preset has an entry for each of its rules', () => {
  it('adrEnforcement(), one it was asked to warn of among them', () => {
    const documents = { rule: inWords, examined: 2, of: 3, unit: 'documents' }
    const all = [
      { ...documents, ruleId: 'adr/enforcement-declared' },
      { ...documents, ruleId: 'adr/valid-tiers' },
      { ...documents, ruleId: 'adr/citations-resolve' },
    ]
    expect(entries(`receipt(() => adrEnforcement(adrs, { dir: 'adr/**', report }))`)).toEqual(all)
    const warned = `receipt(() => adrEnforcement(adrs, { dir: 'adr/**', report, overrides: { 'adr/valid-tiers': 'warn' } }))`
    expect(entries(warned)).toEqual(all)
  })

  it('honestyAtClose()', () => {
    expect(
      entries(`receipt(() => honestyAtClose(work, { report, closeInPlace: true }))`),
    ).toMatchObject([
      { ruleId: 'ledger/no-readable-state', examined: 2, of: 2, unit: 'documents' },
      { ruleId: 'ledger/silent-open-box', examined: 1, of: 3, unit: 'task items' },
      { ruleId: 'ledger/deferred-none-lie', examined: 1, of: 2, unit: 'documents' },
    ])
  })
})

describe('a rule of two sides says how many each holds', () => {
  const both = (left: string, one: number, right: string, two: number): object => ({
    examined: one + two,
    unit: 'subjects',
    sides: [
      { label: left, count: one },
      { label: right, count: two },
    ],
  })

  it.each([
    [
      'correspondence()',
      `correspondence({ left: named('index row', ['a', 'b']), right: named('ADR file', ['b', 'a']) }).should().beComplete().rule({ id: 'spec/index' })`,
      { rule: 'correspondence', ruleId: 'spec/index', ...both('index row', 2, 'ADR file', 2) },
    ],
    [
      'and with no id and no label',
      `correspondence({ left: named('', ['a']), right: named('file', ['a']) }).should().beComplete()`,
      { rule: 'correspondence', ruleId: null, ...both('left', 1, 'file', 1) },
    ],
    // One direction examines the one side; the other is what has fallen.
    [
      'asked one direction',
      `correspondence({ left: named('row', ['a']), right: named('file', ['a', 'b', 'c']) }).should().beComplete({ direction: 'left-to-right' }).rule({ id: 'spec/index' })`,
      { rule: 'correspondence', ruleId: 'spec/index', ...both('row', 1, 'file', 3), examined: 1 },
    ],
    [
      'adrCitationsResolve()',
      `receipt(() => adrCitationsResolve(adrs, p, { dir: 'adr/**', report }))`,
      {
        rule: 'correspondence',
        ruleId: 'crossval/adr-citations-resolve',
        ...both('cited it()', 2, 'test', 3),
        examined: 2,
      },
    ],
    [
      'diagramMatchesCode()',
      `receipt(() => diagramMatchesCode(diagram('stores.mmd'), p, { report }))`,
      {
        rule: 'correspondence',
        ruleId: 'crossval/diagram-completeness',
        ...both('diagram class', 2, 'TS class', 2),
      },
    ],
  ])('%s', (_, rule, entry) => {
    writeFileSync(join(dir, 'stores.mmd'), 'classDiagram\n    class Store\n    class Cache\n')
    expect(entries(rule)).toEqual([entry])
  })

  it('crossProject() too, of eess-ts', () => {
    writeFileSync(join(dir, 'src/f.ts'), 'export function a() {}\n')
    const rule = `crossProject(p).side('code', functions(p).that().resideInFolder('**/src/**'), byName()).side('list', ['a']).beComplete().rule({ id: 'x' })`
    expect(entries(rule)).toMatchObject([{ ruleId: 'x', ...both('code', 1, 'list', 1) }])
    rmSync(join(dir, 'src/f.ts'))
  })

  it('and on the terminal, by their labels', () => {
    const rule = (id: string, files: string): string =>
      `correspondence({ left: named('index row', ['a']), right: named('ADR file', ${files}) }).should().beComplete({ direction: 'left-to-right' }).rule({ id: '${id}' }),`
    expect(said(rule('spec/index', `['a', 'b']`))).toEqual([
      '  `spec/index` looked at index row (1) and ADR file (2)',
    ])
    const two = rule('spec/index', `['a', 'b']`) + rule('spec/other', `['a']`)
    expect(said(two)).toEqual([
      '  what each rule looked at:',
      '    index row (1) and ADR file (1): `spec/other`',
      '    index row (1) and ADR file (2): `spec/index`',
    ])
  })
})

describe('each binding over documents or scenarios says what it counts', () => {
  it.each([
    [
      `receipt(() => embeddedDiagramsMatchCode(c, p, { report }))`,
      { ruleId: 'crossval/embedded-diagram', examined: 1, of: 2, unit: 'mermaid blocks' },
    ],
    [
      `receipt(() => tableErAgree(c, { docs: 'docs/**', entity: () => 'Job', table: { section: /Properties/, name: /Property/, type: /Type/ }, report }))`,
      { ruleId: 'crossval/table-er-agree', examined: 1, unit: 'erDiagram blocks' },
    ],
    [
      `receipt(() => scenarioCitationsResolve(c, set, { dir: 'docs/**', report }))`,
      { ruleId: 'crossval/scenario-citations-resolve', examined: 1, unit: 'scenario citations' },
    ],
    // Few that cite of many titles is a convention that has slipped, and no other number shows it.
    [
      `receipt(() => scenarioTestsResolve(p, set, { report }))`,
      { ruleId: 'crossval/scenario-tests-resolve', examined: 1, of: 3, unit: 'test titles' },
    ],
    [
      `receipt(() => scenariosCovered(p, set, { include: (one) => !one.tags.includes('later'), report }))`,
      { ruleId: 'crossval/scenarios-covered', examined: 1, of: 2, unit: 'scenarios' },
    ],
    [
      `receipt(() => scenarioExemptionsCurrent(p, set, { isExempt: (one) => one.tags.includes('later'), report }))`,
      { ruleId: 'crossval/scenario-exemption-stale', examined: 1, of: 2, unit: 'scenarios' },
    ],
  ])('%s', (rule, entry) => {
    expect(entries(rule)).toEqual([{ rule: inWords, ...entry }])
  })
})

describe('and the entry stays with the receipt', () => {
  const sides = `{ left: named('row', ['a']), right: named('file', ['a']) }`
  const entry = { ruleId: 'spec/index', unit: 'subjects', sides: [{ count: 1 }, { count: 1 }] }

  it('that .violations() hands back', () => {
    const rule = `receipt(() => correspondence(${sides}).should().beComplete().rule({ id: 'spec/index' }).violations())`
    expect(entries(rule)).toMatchObject([entry])
  })

  it("that an author's own class hands on", () => {
    const rule = `...(() => {
      class Own extends CorrespondenceBuilder { collectViolations() { return super.collectViolations() } }
      return [new Own(${sides}).should().beComplete().rule({ id: 'spec/index' })]
    })()`
    expect(entries(rule)).toMatchObject([entry])
  })
})
