import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { ArchRuleError, modules, onlyBeImportedVia, project } from '../src/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1222: an importer is allowed where any one glob of `onlyBeImportedVia()` matches it, so a `!` under another
 * takes nothing out: `onlyBeImportedVia('src/**', '!src/old/**')` was green over an import by a file of `src/old`.
 * It is told where another glob allows all that the `!` names, by the text of the two, as in bug 1260.
 */
const importer = (up: string) => `import { db } from '${up}infra/db.js'\nexport const it = db\n`
const FILES: Record<string, string> = {
  'src/infra/db.ts': 'export const db = 1\n',
  'src/app/order.ts': importer('../'),
  'src/old/index.ts': importer('../'),
  'src/old/way.ts': importer('../'),
  'src/.gen/made.ts': importer('../'),
  'tools/run.ts': importer('../src/'),
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "nodenext", "types": [] }, "include": ["src", "src/.gen/*.ts", "tools"] }',
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1222-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const db = () => modules(p).that().resideInFile('src/infra/db.ts').should()
/** What a rule finds, each by the file that imports, or by what the finding of the rule itself says to do. */
const found = (rule: { violations(): ArchViolation[] }) =>
  rule
    .violations()
    .map((v) => {
      if (v.bypassFilters !== true) return / imported by (\S+) /.exec(v.message)?.[1]
      expect(v.message).toContain(v.suggestion)
      return v.suggestion
    })
    .sort()
const via = (...globs: string[]) => found(db().onlyBeImportedVia(...globs))
const INDEX = 'src/old/index.ts'
const WAY = 'src/old/way.ts'
const MADE = 'src/.gen/made.ts'
const RUN = 'tools/run.ts'

describe('a `!` under another glob of onlyBeImportedVia() is told', () => {
  const says = (...steps: string[]) => [
    `Write two steps: ${steps.map((globs) => `.onlyBeImportedVia(${globs})`).join('.andShould()')}.`,
  ]
  const TWO_STEPS = says('"src/**"', '"!src/old/**"')

  it('and the two steps it says to write find the importers that passed', () => {
    const rule = db().onlyBeImportedVia('src/**', '!src/old/**')
    expect(rule.violations().map((v) => v.message)).toEqual([
      expect.stringContaining(
        `A glob of this rule's importer condition takes nothing out: an importer is allowed where any one of the step's globs allows it. Each importer that "!src/old/**" names is allowed by "src/**", and it allows every other, so the step can find none. ${TWO_STEPS.join('')}`,
      ),
    ])
    const steps = db().onlyBeImportedVia('src/**').andShould().onlyBeImportedVia('!src/old/**')
    expect(found(steps)).toEqual([MADE, INDEX, WAY, RUN])
  })

  it('whatever the order, and however the step is written', () => {
    for (const rule of [
      db().onlyBeImportedVia('!src/old/**', 'src/**'),
      // No path of a file is a folder's own.
      db().onlyBeImportedVia('src/**', '!src/old'),
      db().satisfy(onlyBeImportedVia('src/**', '!src/old/**')),
      db().beImported().andShould().onlyBeImportedVia('src/**', '!src/old/**'),
    ]) {
      expect(found(rule)).toEqual(TWO_STEPS)
    }
  })

  // Whatever the `!` begins with. `**` allows all but the file in `.gen`, which no star matches.
  it.each<[string, string, string[], string?]>([
    ['from the project', 'src/old/**', [INDEX, WAY]],
    ['the files of a folder', 'src/old/*', [INDEX, WAY]],
    ['a file', 'src/old/way.ts', [WAY]],
    ['from anywhere', '**/old/**', [INDEX, WAY]],
    ['the name of a file', '**/run.ts', [RUN]],
    ['the end of a name', '**/*n.ts', [RUN]],
    ['a part of a folder', 'src/old/w*', [WAY]],
    ['in braces', '{src/old,tools}/**', [INDEX, WAY, RUN]],
    ['a folder', 'src/old', [INDEX, WAY], 'src/old/**'],
    ['a folder of one name', 'tools', [RUN], 'tools/**'],
    ['a folder from anywhere', '**/old', [INDEX, WAY], '**/old/**'],
  ])('%s, and the steps find who passed', (_, of, finds, written = of) => {
    expect(via('**', `!${of}`)).toEqual(says('"**"', `"!${written}"`))
    const steps = db().onlyBeImportedVia('**').andShould().onlyBeImportedVia(`!${written}`)
    expect(found(steps)).toEqual([MADE, ...finds])
  })

  // Of `**` too, but where the project is in a folder with a dot before its name.
  it('from the root of the disk, and the steps find who passed', () => {
    const [src, old] = [`${dir}/src/**`, `!${dir}/src/old/**`]
    expect(via(src, old)).toEqual(says(`"${src}"`, `"${old}"`))
    const steps = db().onlyBeImportedVia(src).andShould().onlyBeImportedVia(old)
    expect(found(steps)).toEqual([MADE, INDEX, WAY, RUN])
  })

  it('beside an exception, which the step keeps out, and how to let one in', () => {
    expect(via('**', '!src/old/**', INDEX)).toEqual([
      `${says(`"**", "${INDEX}"`, '"!src/old/**"').join('')} A step with a "!" keeps out all that it names. To let an exception in, write it beside that: .onlyBeImportedVia("!src/old/**", "<the exception>").`,
    ])
    const steps = () => db().onlyBeImportedVia('**', INDEX).andShould()
    expect(found(steps().onlyBeImportedVia('!src/old/**'))).toEqual([MADE, INDEX, WAY])
    expect(found(steps().onlyBeImportedVia('!src/old/**', INDEX))).toEqual([MADE, WAY])
  })

  it('with a step for each `!`', () => {
    expect(via('**', '!src/old/**', '!tools')).toEqual([
      'Write 3 steps: .onlyBeImportedVia("**").andShould().onlyBeImportedVia("!src/old/**").andShould().onlyBeImportedVia("!tools/**").',
    ])
    const steps = db().onlyBeImportedVia('!src/old/**').andShould().onlyBeImportedVia('!tools/**')
    expect(found(steps)).toEqual([INDEX, WAY, RUN])
  })

  it('check() and warn() throw', () => {
    const rule = () => db().onlyBeImportedVia('src/**', '!src/old/**')
    expect(() => rule().check()).toThrow(ArchRuleError)
    expect(() => rule().warn()).toThrow(ArchRuleError)
  })
})

// Each as eess-ts 1.4.0 answers it.
it.each([
  [['!src/old/**'], [INDEX, WAY]],
  [['!src/old/**', INDEX], [WAY]],
  [['!src/old/**', '**/index.ts'], [WAY]],
  [
    ['!src/**', '!src/old/**'],
    [INDEX, WAY],
  ],
  // No star matches a name with a dot before it.
  [['src/**', '!src/.gen/**'], [MADE]],
  // Known limits: each finds fewer than it reads as.
  [['!src/old/**', '!tools/**'], []],
  [
    ['src/app/**', '!src/old/**'],
    [INDEX, WAY],
  ],
  [['src/**', '!**/way.ts'], []],
])('nothing is told without proof: %j', (globs, finds) => {
  expect(via(...globs)).toEqual(finds)
})
