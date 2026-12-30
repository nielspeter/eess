import path from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { pathToFileURL } from 'node:url'
import { ArchRuleError, project, slices } from '../../src/index.js'
import { layeredArchitecture } from '../../src/presets/index.js'
import type { ArchProject, ArchViolation } from '../../src/index.js'

/**
 * Bug 1208: `notDependOn('ap')` over `assignedFrom({ app, … })`. The name is none of the rule's own slices, and
 * the condition left it out, so one letter turned the rule off and nothing said so.
 */
const FILES: Record<string, string> = {
  'src/app/order.ts': "import { db } from '../infra/db.js'\nexport const order = db\n",
  'src/infra/db.ts': 'export const db = 1\n',
  'src/legacy/old.ts': "import { order } from '../app/order.js'\nexport const old = order\n",
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
  'package.json': '{ "type": "module" }',
}
const SLICES = { app: 'src/app/**', infra: 'src/infra/**', legacy: 'src/legacy/**' }

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(path.join(tmpdir(), 'eess-1208-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    writeFileSync(path.join(dir, name), text)
  }
  p = project(path.join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const should = () => slices(p).assignedFrom(SLICES).should()
const messages = (found: readonly ArchViolation[]) => found.map((v) => v.message)
/** The rule's own findings, which nothing waives, and then what it found in the code. */
const judged = (rule: { violations(): ArchViolation[] }) => {
  const found = rule.violations()
  return {
    own: messages(found.filter((v) => v.bypassFilters === true)),
    code: messages(found.filter((v) => v.bypassFilters !== true)),
  }
}
const DEFINES = 'assignedFrom() defines "app", "infra" and "legacy"'

describe('a slice condition that names no slice of its own rule says so', () => {
  it.each([
    ['notDependOn', () => should().notDependOn('ap')],
    ['notDependOn', () => should().notDependOn(['ap'], { ignoreTypeImports: true })],
  ])('%s', (name, rule) => {
    expect(judged(rule())).toEqual({
      own: [expect.stringContaining(`${name}() names "ap", which is no slice of this rule`)],
      code: [],
    })
    expect(judged(rule()).own[0]).toContain(DEFINES)
  })

  it('respectLayerOrder, where fewer than two names of the order are left', () => {
    for (const [order, left] of [
      [['infra', 'ap'], '"infra" alone is left'],
      [['ap'], 'no slice is left'],
      [['ap', 'nfra'], 'no slice is left'],
    ] as const) {
      const { own, code } = judged(should().respectLayerOrder(...order))
      expect(own).toEqual([
        expect.stringContaining(`${DEFINES}, so ${left} of the order and nothing is compared`),
      ])
      expect(code).toEqual([])
    }
  })

  it('beside what the names that are right find', () => {
    const { own, code } = judged(should().notDependOn('App', 'app', 'lgeacy', 'App'))
    expect(own).toEqual([
      expect.stringContaining('names "App" and "lgeacy", which are no slices of this rule'),
    ])
    expect(code).toEqual([expect.stringContaining('imports forbidden slice "app"')])
  })

  it('once for each condition, and with no other slice than the one there is', () => {
    const { own } = judged(should().notDependOn('ap').andShould().respectLayerOrder('infa', 'app'))
    expect(own).toEqual([
      expect.stringContaining('notDependOn() names "ap"'),
      expect.stringContaining('respectLayerOrder() names "infa"'),
    ])
    const one = slices(p).assignedFrom({ app: SLICES.app }).should().notDependOn('ap')
    expect(judged(one).own).toEqual([expect.stringContaining('assignedFrom() defines "app", so')])
  })

  it('where every slice is empty too, which is another fault', () => {
    const rule = slices(p).assignedFrom({ gone: 'src/gone/**' }).should().notDependOn('ap')
    expect(judged(rule).own).toEqual([
      expect.stringContaining('Every slice in assignedFrom(...) is empty'),
      expect.stringContaining('names "ap"'),
    ])
  })

  it('and one that names none at all', () => {
    for (const rule of [should().notDependOn(), should().respectLayerOrder()]) {
      expect(judged(rule)).toEqual({
        own: [expect.stringContaining('names no slice, so it asks nothing and can never fail')],
        code: [],
      })
    }
  })
})

describe('nothing is said where the name may be right', () => {
  it('an order kept for several packages, of which two or more layers are here', () => {
    // `respectLayerOrder()` has always said of itself that a layer it does not find is passed over.
    const rule = should().respectLayerOrder('ui', 'infra', 'app', 'domain')
    const { own, code } = judged(rule)
    expect(own).toEqual([])
    expect(code).toEqual([expect.stringContaining('app')])
    expect(judged(should().respectLayerOrder('app'))).toEqual({ own: [], code: [] })
  })

  it('the same order over a package with a single layer, which it names', () => {
    const { app } = SLICES
    const single = slices(p).assignedFrom({ app }).should()
    const quiet = { own: [], code: [] }
    expect(judged(single.respectLayerOrder('ui', 'app', 'domain'))).toEqual(quiet)
    expect(judged(single.respectLayerOrder('ui', 'domain')).own).toEqual([
      expect.stringContaining('no slice is left of the order'),
    ])
  })

  it('a name the rule defines, though the slice is empty', () => {
    const rule = slices(p)
      .assignedFrom({ ...SLICES, gone: 'src/gone/**' })
      .should()
    expect(judged(rule.notDependOn('gone'))).toEqual({ own: [], code: [] })
    expect(judged(rule.beFreeOfCycles())).toEqual({ own: [], code: [] })
  })

  it('under matching(), whose slices are the folders there are', () => {
    const rule = () => slices(p).matching('src/*/').should()
    expect(judged(rule().notDependOn('deprecated'))).toEqual({ own: [], code: [] })
    expect(judged(rule().notDependOn('app')).code).toHaveLength(1)
  })

  it('in layeredArchitecture(), which names the layers it defines', () => {
    const rules = layeredArchitecture(p, {
      layers: { legacy: SLICES.legacy, app: SLICES.app, infra: SLICES.infra },
      strict: true,
      report: 'builders',
    })
    expect(rules.flatMap((rule) => messages(rule.violations()))).toEqual([])
  })
})

describe('at the doors that end a rule', () => {
  it('check() throws', () => {
    const rule = should().notDependOn('ap')
    expect(() => rule.check()).toThrow(ArchRuleError)
  })

  it('eess-ts check is red, whatever waives the rule', () => {
    const index = pathToFileURL(path.resolve(import.meta.dirname, '../../dist/index.js')).href
    const rule = `slices(project('tsconfig.json')).assignedFrom(${JSON.stringify(SLICES)}).should().notDependOn('ap').excluding(/.*/).rule({ id: 'no/app' })`
    writeFileSync(
      path.join(dir, 'arch.rules.mjs'),
      `import { slices, project } from '${index}'\nexport default [${rule}]\n`,
    )
    const cli = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: dir,
      encoding: 'utf8',
    })
    expect(`${run.stdout}${run.stderr}`).toContain('notDependOn() names "ap"')
    expect(run.status).toBe(1)
  })
})
