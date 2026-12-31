import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, relative, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import {
  ArchRuleError,
  crossLayer,
  defineCondition,
  dispatchRule,
  finishPreset,
  haveConsistentExports,
  haveMatchingCounterpart,
  mergeCollectResults,
  modules,
  project,
  satisfyPairCondition,
  silent,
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
  // A repository of its own: a finding names a folder from its root, and the temporary folder may be in one.
  mkdirSync(join(dir, '.git'))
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
/** What the one finding about a near name says to write in the rule. */
const meant = (own: string[]) =>
  /If '([^']+)' is meant, write it in the rule/.exec(own.join())?.[1] ?? ''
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

  it('is written from another folder, and the declaration does not hide what is there', () => {
    // `src/app/order.ts` imports `../infra/db.js`: read from the project's folder, this glob reaches none of it.
    const [finding, ...others] = forbids('infra/**').expectMissing('infra/**').violations()
    expect(others).toEqual([])
    expect(finding?.bypassFilters).toBe(true)
    expect(finding?.message).toContain(
      "hides src/infra/db.ts, which is there: a glob is read from the project's folder",
    )
    expect(finding?.suggestion).toContain("write 'src/infra/**' in the rule")
    expect(judged(forbids('src/infra/**')).code).toHaveLength(1)
    // Another folder of that name is right to be there.
    for (const not of ['src/infra/**', 'src/infra', '**/infra/**'])
      expect(judged(forbids('infra/**').expectMissing('infra/**', { not }))).toEqual(nothing)
  })

  it("is written from the repository's folder, for the project of a package in it", () => {
    const files = { ...FILES, 'src/app/kit.ts': "export { kit } from '../../../b/src/kit.js'\n" }
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(dir, 'packages/a', name)), { recursive: true })
      writeFileSync(join(dir, 'packages/a', name), text)
    }
    mkdirSync(join(dir, 'packages/b/src'), { recursive: true })
    writeFileSync(join(dir, 'packages/b/src/kit.ts'), 'export const kit = 1\n')
    const a = project(join(dir, 'packages/a/tsconfig.json'))
    for (const [glob, place] of [
      ['packages/a/src/infra/**', 'packages/a/src/infra/db.ts'],
      // A file of another package that this one imports has a name from the repository's folder alone.
      ['packages/b/**', 'packages/b/src/kit.ts'],
    ] as const) {
      const rule = modules(a).should().notImportFrom(glob)
      expect(judged(rule)).toEqual(nothing)
      const [finding, ...others] = rule.expectMissing(glob).violations()
      expect(others).toEqual([])
      expect(finding?.message).toContain(`hides ${place}, which is there`)
      expect(finding?.suggestion).toContain(`write '**/${glob}' in the rule`)
      expect(judged(modules(a).should().notImportFrom(`**/${glob}`)).code).toHaveLength(1)
      const not = `**/${glob}`
      const answered = modules(a).should().notImportFrom(glob).expectMissing(glob, { not })
      expect(judged(answered)).toEqual(nothing)
    }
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

  it.each(['src/infar/**', '**/infar/**', './src/infar/**'])(
    'and what the finding says to write for %s finds what was meant',
    (glob) => {
      const { own } = judged(forbids(glob).expectMissing(glob))
      const written = meant(own)
      expect(written.endsWith('/**')).toBe(true)
      expect(judged(forbids(written))).toEqual({
        own: [],
        code: [expect.stringContaining('matches forbidden')],
      })
    },
  )

  it.each([
    ['**/infra', '**/infra/**'],
    ['src/inf*', 'src/inf*/**'],
    ['*/infra', '*/infra/**'],
    ['src/infra/', 'src/infra/**'],
  ])('%s names a folder that is there, and %s what is in it', (glob, written) => {
    const { own } = judged(forbids(glob).expectMissing(glob))
    expect(own).toContainEqual(
      expect.stringContaining(
        `.expectMissing('${glob}') has expired: the folder src/infra is there`,
      ),
    )
    expect(own.join()).toContain(`write '${written}' in the rule`)
    expect(judged(forbids(written)).code).toHaveLength(1)
  })

  it.each(['knex', '@scope/name', 'node:fs'])('is not declared for the package %s', (name) => {
    expect(() => forbids(name).expectMissing(name).violations()).toThrow(
      /names a package, and a ban on a package is never held to be dead/,
    )
  })

  it.each(['legacy', 'knex'])('is stale for %s where the rule names another text', (name) => {
    expect(judged(forbids('src/legacy/**').expectMissing(name)).own).toEqual([
      expect.stringContaining(
        `.expectMissing('${name}') is stale: the rule names 'src/legacy/**', and not '${name}'`,
      ),
    ])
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

  it('with a near name is told the glob to write, and that finds what was meant', () => {
    const over = (glob: string) =>
      slices(p)
        .assignedFrom({ app: 'src/app/**', data: glob })
        .should()
        .respectLayerOrder('data', 'app')
    const written = meant(judged(over('src/infar/**').expectMissing('data')).own)
    expect(written).toBe('src/infra/**')
    expect(judged(over(written)).code).toHaveLength(1)
  })

  it('is one of all that are declared, and the rule says that it compares nothing', () => {
    const rule = slices(p)
      .assignedFrom({ data: 'src/data/**', old: 'src/old/**' })
      .should()
      .respectLayerOrder('data', 'old')
      .expectMissing('data', 'old')
    const { own } = judged(rule)
    expect(own).toEqual([
      expect.stringContaining('is declared missing, so there is nothing to compare'),
    ])
    expect(own.join()).not.toContain('misspelled')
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

  it('of crossLayer() hides no pair of layers that are there and compare nothing', () => {
    const of = (pairs: () => boolean, ...globs: string[]) => {
      let layers = crossLayer(p)
      for (const glob of globs) layers = layers.layer(glob, `src/${glob}/**`)
      const same = haveConsistentExports(
        () => [],
        () => [],
      )
      return layers.mapping(pairs).forEachPair().should(same).expectMissing('data')
    }
    const never = () => false
    // The pair with no declared layer has files and keeps none of them: a finding of the rule (bug 1262).
    const bare = of(never, 'app', 'infra', 'data')
    expect(judged(bare).own).toEqual([expect.stringContaining('mapping() kept no pair of files')])
    expect(() => bare.check()).toThrow(ArchRuleError)
    expect(bare.violations().declaredEmpty).toBeUndefined()
    expect(of(() => true, 'app', 'infra', 'data').violations().examined).toBe(1)
    // Each pair has it.
    expect(of(never, 'app', 'data', 'infra').violations().declaredEmpty).toBe(true)
  })

  it('of crossLayer() is no finding of a condition that the rule file writes itself', () => {
    const asked: string[] = []
    const own = satisfyPairCondition('pair up', (pair) => {
      asked.push(`${pair.leftLayer} ${pair.rightLayer}`)
      return null
    })
    const rule = crossLayer(p)
      .layer('app', 'src/app/**')
      .layer('infra', 'src/infra/**')
      .layer('data', 'src/data/**')
      .mapping(() => true)
      .forEachPair()
      .should(own)
    expect(judged(rule).own).toEqual([expect.stringContaining('matched 0 files')])
    expect(asked).toEqual([])
    expect(judged(rule.expectMissing('data'))).toEqual(nothing)
    expect(asked).toEqual(['app infra'])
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
      rule: `should not import from "${glob}"`,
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

    // How much each rule looked at (plan 1285) goes the same way, a rule's that declares nothing too.
    const looked = (ruleId: string | undefined, glob: string, missing?: string) => ({
      rule: `should not import from "${glob}"`,
      ...(ruleId === undefined ? {} : { ruleId }),
      examined: 3,
      of: 3,
      unit: 'modules',
      project: relative(process.cwd(), join(dir, 'tsconfig.json')),
      ...(missing === undefined ? {} : { declaredMissing: { [missing]: 0 } }),
    })
    const [first, last] = [
      looked('no/v1', 'src/v1/**', 'src/v1/**'),
      looked('no/old', 'src/old/**', 'src/old/**'),
    ]
    expect(v1.violations().looked).toEqual([first])
    const each = [first, looked(undefined, 'src/x/**'), last]
    expect(mergeCollectResults(parts).looked).toEqual(each)
    expect(finished.looked).toEqual(each)
    expect(warned.looked).toEqual([first])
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
      notes: [
        { text: line, warns: false },
        { text: 'every rule looked at everything: all 3 modules', warns: false },
      ],
      rules: [
        { ruleId: 'no/v1', examined: 3, declaredMissing: { 'src/v1/**': 0 } },
        { ruleId: 'no/old', examined: 3, declaredMissing: { 'src/old/**': 0 } },
      ],
    })
  })
})

/** ADR-028 clause 6: an entry of `.excluding()` that matches no finding of its rule is an error of that rule. */
describe('a list beside a declaration', () => {
  const says = 'This exclusion excludes nothing: '
  const listed = (rule: Rule) => judged(rule).own.filter((message) => message.startsWith(says))

  it('is read as any other: what is declared missing excuses no entry left over', () => {
    const rule = () => forbids('src/old/**').expectMissing('src/old/**').excluding('order.ts')
    expect(judged(rule())).toEqual({
      own: [expect.stringContaining(`${says}'order.ts' matches no finding of`)],
      code: [],
    })
    expect(() => rule().check()).toThrow(ArchRuleError)
    // One way out for an entry that is to stay until the folder is there.
    const kept = silent('order.ts', 'it moves to src/old in March')
    expect(judged(forbids('src/old/**').expectMissing('src/old/**').excluding(kept))).toEqual(
      nothing,
    )
  })

  it('and an entry that is in use is, for another glob of the same ban', () => {
    const both = forbids('src/old/**', 'src/infra/**').expectMissing('src/old/**')
    expect(judged(both).code).toHaveLength(1)
    expect(judged(both.excluding(/order\.ts/).expectAllExcluded())).toEqual(nothing)
  })

  it('is not spoken of while the declaration is wrong, and is once that is mended', () => {
    const list = (rule: ReturnType<typeof forbids>) => rule.excluding(/order\.ts/, 'left-over')
    const wrong = list(forbids('src/infra/**').expectMissing('src/infra/**'))
    expect(judged(wrong).own).toEqual([expect.stringContaining('src/infra/**')])
    expect(listed(wrong)).toEqual([])
    expect(listed(list(forbids('src/infra/**')).expectAllExcluded())).toEqual([
      expect.stringContaining("'left-over'"),
    ])
  })

  it('of a crossLayer() that compares nothing for it is spoken of in words that are true', () => {
    const rule = crossLayer(p)
      .layer('app', 'src/app/**')
      .layer('data', 'src/data/**')
      .mapping(() => false)
      .forEachPair()
      .should(haveMatchingCounterpart())
      .expectMissing('data')
      .excluding('order.ts')
    const [message, ...others] = listed(rule)
    expect(others).toEqual([])
    expect(message).toContain('it examined 0 subjects')
    // That it looks at nothing is what .expectEmpty() says, which this rule does not have.
    expect(message).not.toContain('expectEmpty')
  })
})
