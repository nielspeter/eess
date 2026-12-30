import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import {
  ArchRuleError,
  crossLayer,
  defineCondition,
  dispatchRule,
  finishPreset,
  haveMatchingCounterpart,
  mergeCollectResults,
  modules,
  project,
  slices,
} from '../src/index.js'
import type { SourceFile } from 'ts-morph'
import type { ArchProject, ArchViolation } from '../src/index.js'

/**
 * Plan 1248: `.expectMissing()` declares that a glob that a rule forbids, or a layer, names nothing yet, or nothing any
 * more. It turns no ban off, and a declaration that is wrong fails the rule: stale, expired, or with a near name.
 */
const FILES: Record<string, string> = {
  'src/app/order.ts': "import { db } from '../infra/db.js'\nexport const order = db\n",
  'src/infra/db.ts': 'export const db = 1\n',
  'src/api/v2/a.ts': 'export const a = 1\n',
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1248-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Rule = { violations(): ArchViolation[] }
/** What a rule finds: of itself, which nothing waives, and of the code. */
const judged = (rule: Rule) => {
  const found = rule.violations()
  const of = (own: boolean) =>
    found.filter((v) => (v.bypassFilters === true) === own).map((v) => v.message)
  return { own: of(true), code: of(false) }
}
const nothing = { own: [], code: [] }
const forbids = (...globs: string[]) =>
  modules(p)
    .should()
    .notImportFrom(...globs)

describe('a glob that a rule forbids', () => {
  it('is declared where nothing meets it', () => {
    expect(judged(forbids('src/old/**').expectMissing('src/old/**'))).toEqual(nothing)
    const types = modules(p).should().onlyHaveTypeImportsFrom('src/old/**', '@old/**')
    expect(judged(types.expectMissing('src/old/**', '@old/**'))).toEqual(nothing)
  })

  it('is stale where the rule names no such glob', () => {
    expect(judged(forbids('src/old/**').expectMissing('src/odl/**')).own).toEqual([
      expect.stringContaining(
        "This rule's .expectMissing('src/odl/**') is stale: the rule names 'src/old/**', and not 'src/odl/**'.",
      ),
    ])
  })

  it('has expired where a file meets it, and what imports the file is found beside that', () => {
    const { own, code } = judged(forbids('src/infra/**').expectMissing('src/infra/**'))
    expect(own).toEqual([
      expect.stringContaining(
        "This rule's .expectMissing('src/infra/**') has expired: src/infra/db.ts is there. Remove the declaration.",
      ),
    ])
    expect(code).toEqual([expect.stringContaining('matches forbidden [src/infra/**]')])
  })

  it('is judged beside a condition that the rule file writes itself', () => {
    const never = defineCondition<SourceFile>('be fine', () => [])
    const rule = forbids('src/old/**').andShould().satisfy(never)
    expect(judged(rule.expectMissing('src/old/**'))).toEqual(nothing)
    expect(judged(rule.expectMissing('src/odl/**')).own).toEqual([
      expect.stringContaining('is stale'),
    ])
  })

  it('has a near name until the declaration answers it, by what the finding says to write', () => {
    const [finding, ...others] = forbids('src/api/v1/**')
      .expectMissing('src/api/v1/**')
      .violations()
    expect(others).toEqual([])
    expect(finding?.bypassFilters).toBe(true)
    expect(finding?.message).toContain(
      "has a near name: 'src/api/v2' is there (src/api/v2), one letter off",
    )
    expect(finding?.suggestion).toContain(".expectMissing('src/api/v1/**', { not: 'src/api/v2' })")
    const answers = ['src/api/v2', ['src/api/v2', 'src/api/v3']]
    for (const not of answers) {
      const answered = forbids('src/api/v1/**').expectMissing('src/api/v1/**', { not })
      expect(judged(answered)).toEqual(nothing)
    }
    const wrong = forbids('src/api/v1/**').expectMissing('src/api/v1/**', { not: 'src/api/v3' })
    expect(judged(wrong).own).toEqual([expect.stringContaining('has a near name')])
  })
})

describe('a layer', () => {
  const layers = { app: 'src/app/**', data: 'src/data/**' }

  it('of assignedFrom() is declared by its key', () => {
    const rule = slices(p).assignedFrom(layers).should().respectLayerOrder('app', 'data')
    expect(judged(rule.expectMissing('data'))).toEqual(nothing)
    expect(judged(rule.expectMissing('app')).own).toEqual([
      expect.stringContaining(".expectMissing('app') has expired: src/app/order.ts is there"),
    ])
  })

  it('after matching() is declared by the name in the condition', () => {
    const rule = slices(p).matching('src/*/').should().notDependOn('legacy', 'infra')
    expect(judged(rule.expectMissing('legacy'))).toEqual({
      own: [],
      code: [expect.stringContaining('infra')],
    })
    expect(judged(rule.expectMissing('infra')).own).toEqual([
      expect.stringContaining('.expectMissing(\'infra\') has expired: "infra" is there'),
    ])
  })

  it('of crossLayer() is declared by its name, and its pair compares nothing', () => {
    const rule = crossLayer(p)
      .layer('app', 'src/app/**')
      .layer('data', 'src/data/**')
      .mapping(() => false)
      .forEachPair()
      .should(haveMatchingCounterpart())
    expect(judged(rule).own).toEqual([expect.stringContaining('data')])
    expect(judged(rule.expectMissing('data'))).toEqual(nothing)
    expect(() => rule.expectMissing('data').check()).not.toThrow()
  })
})

describe('at the doors that end a rule', () => {
  it('check() throws, and warn() does', () => {
    const rule = forbids('src/infar/**').expectMissing('src/infar/**')
    expect(() => rule.check()).toThrow(ArchRuleError)
    expect(() => rule.warn()).toThrow(ArchRuleError)
    expect(() => forbids('src/old/**').expectMissing('src/old/**').check()).not.toThrow()
  })

  it.each([
    ['no waiver', ''],
    ['.excluding()', '.excluding(/.*/)'],
    [".asSeverity('warn')", ".asSeverity('warn')"],
  ])('eess-ts check is red over a wrong declaration, with %s', (_, waived) => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    const rules = `import { modules, project } from '${index}'\nexport default [modules(project('tsconfig.json')).should().notImportFrom('src/infar/**').expectMissing('src/infar/**')${waived}.rule({ id: 'no/infra' })]\n`
    writeFileSync(join(dir, 'arch.rules.mjs'), rules)
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs'], {
      cwd: dir,
      encoding: 'utf8',
    })
    expect(`${run.stdout}${run.stderr}`).toContain('has a near name')
    expect(run.status).toBe(1)
  })

  it('and a baseline does not take it', () => {
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const run = (...args: string[]) =>
      spawnSync(process.execPath, [cli, ...args], { cwd: dir, encoding: 'utf8' })
    run('baseline', 'arch.rules.mjs', '--output', 'arch-baseline.json')
    const held = run('check', 'arch.rules.mjs', '--baseline', 'arch-baseline.json')
    expect(`${held.stdout}${held.stderr}`).toContain('has a near name')
    expect(held.status).toBe(1)
  })
})

describe('what rests on a declaration says so', () => {
  const declared = (id: string, glob: string) => forbids(glob).expectMissing(glob).rule({ id })

  it('in the receipt, which a merge keeps', () => {
    const [v1, old] = [declared('no/v1', 'src/v1/**'), declared('no/old', 'src/old/**')]
    const entry = (ruleId: string, glob: string) => ({
      rule: expect.stringContaining(glob),
      ruleId,
      examined: 3,
      missing: [glob],
    })
    expect(v1.violations().declaredMissing).toEqual([entry('no/v1', 'src/v1/**')])
    expect(forbids('src/v1/**').violations().declaredMissing).toBeUndefined()
    const parts = [v1.violations(), forbids('src/x/**').violations(), old.violations()]
    const all = [entry('no/v1', 'src/v1/**'), entry('no/old', 'src/old/**')]
    expect(mergeCollectResults(parts).declaredMissing).toEqual(all)
    const finished = finishPreset(mergeCollectResults(parts), { report: 'return' })
    expect(finished.declaredMissing).toEqual(all)
    const warned = dispatchRule(forbids('src/v1/**').expectMissing('src/v1/**'), 'no/v1', 'error', {
      'no/v1': 'warn',
    })
    expect(warned.declaredMissing).toEqual([entry('no/v1', 'src/v1/**')])
  })

  const line = 'the rules declare missing: `src/v1/**` (`no/v1`); `src/old/**` (`no/old`)'
  const check = (format: string) => {
    const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
    const rule = (id: string, glob: string) =>
      `modules(p).should().notImportFrom('${glob}').expectMissing('${glob}').rule({ id: '${id}' })`
    const rules = [rule('no/v1', 'src/v1/**'), rule('no/old', 'src/old/**')]
    writeFileSync(
      join(dir, 'declared.rules.mjs'),
      `import { modules, project } from '${index}'\nconst p = project('tsconfig.json')\nexport default [${rules.join(', ')}]\n`,
    )
    const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
    const args = [cli, 'check', 'declared.rules.mjs', '--format', format]
    const run = spawnSync(process.execPath, args, { cwd: dir, encoding: 'utf8' })
    expect(run.status, run.stderr).toBe(0)
    return run
  }

  it('at the end of a run, on the terminal and on GitHub', () => {
    expect(check('terminal').stderr).toContain(`\n  ${line}\n`)
    expect(check('github').stdout).toContain(`  ${line}\n`)
  })

  it('and in the document of a run, on the entry of each rule', () => {
    const said: unknown = JSON.parse(check('json').stdout)
    expect(said).toMatchObject({
      notes: [{ text: line, warns: false }],
      rules: [
        { ruleId: 'no/v1', examined: 3, declaredMissing: { 'src/v1/**': 0 } },
        { ruleId: 'no/old', examined: 3, declaredMissing: { 'src/old/**': 0 } },
      ],
    })
  })
})
