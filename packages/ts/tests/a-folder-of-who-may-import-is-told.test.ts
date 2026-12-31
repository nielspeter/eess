import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { ArchRuleError, modules, onlyBeImportedVia, project } from '../src/index.js'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Bug 1224: `onlyBeImportedVia()` asks its globs of the path of each file that imports, and no file has the path of a
 * folder. So `'!src/old'` let every importer in, and said nothing. It is told as bug 1207 tells of `notImportFrom('src/old')`.
 */
const importer = (up: string) => `import { db } from '${up}infra/db.js'\nexport const it = db\n`
const FILES: Record<string, string> = {
  'src/infra/db.ts': 'export const db = 1\n',
  'src/app/order.ts': importer('../'),
  'src/old/way.ts': importer('../'),
  'tools/run.ts': importer('../src/'),
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "nodenext", "types": [] }, "include": ["src", "tools"] }',
}
const ORDER = 'src/app/order.ts'
const WAY = 'src/old/way.ts'
const RUN = 'tools/run.ts'

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1224-'))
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
const toWrite = (glob: string) => [
  `To name what is in it, write "${glob}" (as it is written in a rule file's string).`,
]

describe('a folder that may not import is told, for no file has its path', () => {
  it('and what it says to write finds the importer that passed', () => {
    expect(
      db()
        .onlyBeImportedVia('!src/old')
        .violations()
        .map((v) => v.message),
    ).toEqual([
      expect.stringContaining(
        `A glob of this rule's importer condition names a folder, and an importer is a file: "!src/old" matches the folder "src/old", which exists, and no file, so it lets every importer in. ${toWrite('!src/old/**').join('')}`,
      ),
    ])
    expect(via('!src/old/**')).toEqual([WAY])
  })

  it.each([
    ['!src/old/', '!src/old/**', WAY],
    ['!./src/old', '!src/old/**', WAY],
    ['!**/old', '!**/old/**', WAY],
    ['!tools', '!tools/**', RUN],
  ])('%s', (glob, written, finds) => {
    expect(via(glob)).toEqual(toWrite(written))
    expect(via(written)).toEqual([finds])
  })

  it('beside another glob', () => {
    expect(via('src/app/**', '!src/old')).toEqual(toWrite('!src/old/**'))
    expect(via('src/app/**', '!src/old/**')).toEqual([WAY])
  })

  it('beside a glob that lets the folder in, and the step it says to add finds the importer', () => {
    expect(via('!tools/**', '!src/old')).toEqual([
      'Take "!src/old" out of the step, and add .andShould().onlyBeImportedVia("!src/old/**").',
    ])
    const steps = db().onlyBeImportedVia('!tools/**').andShould()
    expect(found(steps.onlyBeImportedVia('!src/old/**'))).toEqual([WAY, RUN])
  })

  it('as a condition by itself, and check() and warn() throw', () => {
    const rule = () => db().satisfy(onlyBeImportedVia('!src/old'))
    expect(found(rule())).toEqual(toWrite('!src/old/**'))
    expect(() => rule().check()).toThrow(ArchRuleError)
    expect(() => rule().warn()).toThrow(ArchRuleError)
  })
})

// Each as eess-ts 1.4.0 answers it.
it.each([
  [['!src/old/**'], [WAY]],
  [['!src/old/*'], [WAY]],
  [['!src/*'], []],
  [['!src/gone'], []],
  [['src/old'], [ORDER, WAY, RUN]],
])('nothing is told of another glob: %j', (globs, finds) => {
  expect(via(...globs)).toEqual(finds)
})
