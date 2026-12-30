import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import {
  ArchRuleError,
  checkAll,
  crossLayer,
  diagnose,
  haveConsistentExports,
  haveMatchingCounterpart,
  project,
  satisfyPairCondition,
} from '../src/index.js'
import type { SourceFile } from 'ts-morph'
import type { ArchProject, ArchViolation, PairCondition } from '../src/index.js'

/**
 * Bug 1262: a `crossLayer()` rule whose `mapping()` keeps no pair compares nothing. `.check()`, `.warn()` and
 * `.violations()` passed it, and only `checkAll()` and the command did not.
 */
const FILES: Record<string, string> = {
  'src/app/a.ts': 'export const a = 1\n',
  'src/app/b.ts': 'export const b = 1\n',
  'src/infra/a.ts': 'export const a = 1\n',
  'src/infra/c.ts': 'export const c = 1\n',
  'src/sdk/z.ts': 'export const z = 1\n',
  'package.json': '{ "type": "module" }',
  'tsconfig.json':
    '{ "compilerOptions": { "module": "esnext", "moduleResolution": "bundler", "types": [] }, "include": ["src"] }',
}

let dir = ''
let p: ArchProject
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1262-'))
  for (const [name, text] of Object.entries(FILES)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

type Mapping = (left: SourceFile, right: SourceFile) => boolean
const never: Mapping = () => false
const byName: Mapping = (left, right) => left.getBaseName() === right.getBaseName()

const exported = (file: SourceFile): string[] => [...file.getExportedDeclarations().keys()]
const byHand: PairCondition = { description: 'pair up', evaluate: () => [] }
const CONDITIONS: [string, () => PairCondition][] = [
  ['haveConsistentExports()', () => haveConsistentExports(exported, exported)],
  ['satisfyPairCondition()', () => satisfyPairCondition('pair up', () => null)],
  ['a condition by hand', () => byHand],
]
const same = () => satisfyPairCondition('pair up', () => null)

/** A rule over the named folders of `src`, in that order. A name may give its own glob. */
const over = (layers: (string | [string, string])[], mapping: Mapping, condition = same()) => {
  let rule = crossLayer(p)
  for (const layer of layers) {
    const [name, glob] = typeof layer === 'string' ? [layer, `src/${layer}/**`] : layer
    rule = rule.layer(name, glob)
  }
  return rule.mapping(mapping).forEachPair().should(condition)
}
type Rule = ReturnType<typeof over>

/** What a rule finds of itself, which no waiver takes away, and of the code. */
const judged = (rule: Rule) => {
  const found = rule.violations()
  const of = (own: boolean) => found.filter((v) => (v.bypassFilters === true) === own)
  return { own: of(true).map((v) => v.message), code: of(false).map((v) => v.message) }
}
const nothing = { own: [], code: [] }
/** What a door throws with: the messages of its findings. */
const thrown = (door: () => void): string[] => {
  try {
    door()
  } catch (error) {
    if (error instanceof ArchRuleError) return error.violations.map((v) => v.message)
    throw error
  }
  return []
}

const NONE =
  'mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept: 4 between the layers "app" and "infra".'

describe('a mapping() that keeps no pair is a finding of the rule', () => {
  it.each(CONDITIONS)('with %s, at every door', (_, condition) => {
    const rule = over(['app', 'infra'], never, condition())
    expect(judged(rule)).toEqual({ own: [NONE], code: [] })
    expect(thrown(() => rule.check())).toEqual([NONE])
    expect(thrown(() => checkAll([rule]))).toEqual([NONE])
    // `.warn()` prints it and throws, as it does for a `modules()` rule that examined nothing.
    const written = vi.spyOn(process.stderr, 'write').mockReturnValue(true)
    expect(thrown(() => rule.warn())).toEqual([NONE])
    expect(written.mock.calls.join('')).toContain('kept no pair of files')
    written.mockRestore()
  })

  it('and no waiver takes it away', () => {
    const rule = over(['app', 'infra'], never)
    expect(thrown(() => rule.excluding(/.*/).check())).toContain(NONE)
    expect(thrown(() => rule.asSeverity('warn').check())).toEqual([NONE])
  })

  it('that has the receipt it had', () => {
    const receipt = over(['app', 'infra'], never).violations()
    expect([receipt.examined, receipt.declaredEmpty]).toEqual([0, undefined])
  })

  it('that names each two layers it was asked of, and none that is declared', () => {
    expect(judged(over(['app', 'infra', 'sdk'], never)).own).toEqual([
      expect.stringContaining(
        '4 between the layers "app" and "infra", 2 between the layers "infra" and "sdk".',
      ),
    ])
    const one = over(['app', 'infra', 'data'], never).expectMissing('data')
    expect(judged(one)).toEqual({ own: [NONE], code: [] })
    expect(thrown(() => one.check())).toEqual([NONE])
  })
})

describe('what it says to do is so', () => {
  const says = (rule: Rule): string => rule.violations().map((v) => v.suggestion).join() // prettier-ignore

  it('mend mapping()', () => {
    expect(says(over(['app', 'infra'], never))).toContain('Mend mapping()')
    const mended = over(['app', 'infra'], byName)
    expect(judged(mended)).toEqual(nothing)
    expect(() => mended.check()).not.toThrow()
  })

  it('or narrow a layer to the files that are to come, and declare it', () => {
    const [, step, name] =
      /(\.expectMissing\('([^']+)'\))/.exec(says(over(['app', 'infra'], never))) ?? []
    expect([step, name]).toEqual([".expectMissing('infra')", 'infra'])
    const layers: [string, string][] = [
      ['app', 'src/app/**'],
      ['infra', 'src/infra/**/*.schema.ts'],
    ]
    expect(judged(over(layers, never)).own).toEqual([expect.stringContaining('matched 0 files')])
    const declared = over(layers, never).expectMissing('infra')
    expect(judged(declared)).toEqual(nothing)
    expect(() => checkAll([declared])).not.toThrow()
  })

  it('or, for a pair that must not be, keep every pair and let the condition find it', () => {
    const wanted = "no file of 'app' has the name of one of another layer"
    // As it may be written: `mapping()` keeps what must not be, and the condition reports all that is kept.
    const reports = (left: SourceFile, right: SourceFile): ArchViolation => ({
      rule: wanted,
      element: left.getBaseName(),
      file: left.getFilePath(),
      line: 1,
      message: `${left.getBaseName()} is in both, ${right.getFilePath().split('/').at(-2) ?? ''} has it`,
    })
    const kept = satisfyPairCondition(wanted, ({ left, right }) => reports(left, right))
    const before = over(['app', 'sdk'], byName, kept)
    expect(judged(before)).toEqual({ own: [expect.stringContaining('kept no pair')], code: [] })
    expect(says(before)).toContain('keep every pair and let the condition find them')
    // As it is to be written: the question is in the condition.
    const every: Mapping = () => true
    const found = satisfyPairCondition(wanted, ({ left, right }) =>
      byName(left, right) ? reports(left, right) : null,
    )
    const clean = over(['app', 'sdk'], every, found)
    expect(judged(clean)).toEqual(nothing)
    expect(clean.violations().examined).toBe(2)
    expect(() => checkAll([clean])).not.toThrow()
    const planted = over(['app', 'infra'], every, found)
    expect(judged(planted)).toEqual({ own: [], code: ['a.ts is in both, infra has it'] })
    expect(thrown(() => planted.check())).toEqual(['a.ts is in both, infra has it'])
  })

  it('and not a step that the engine refuses', () => {
    const rule = over(['app', 'infra'], never)
    expect(says(rule)).not.toMatch(/expect(?:Non)?Empty/)
    const advice = diagnose([rule]).map((f) => f.advice)
    expect(advice).toEqual([expect.stringContaining('This rule examined 0 layer pairs')])
    expect(advice.join()).not.toMatch(/expect(?:Non)?Empty/)
    expect(advice.join()).toContain('.expectMissing(')
  })
})

describe('a rule is as it was', () => {
  it('where a pair is kept', () => {
    expect(judged(over(['app', 'infra'], byName))).toEqual(nothing)
    // Bug 1270: one pair of layers keeps a pair of files, and the other keeps none.
    expect(judged(over(['app', 'infra', 'sdk'], byName))).toEqual(nothing)
  })

  it('where each two layers have one that is declared', () => {
    const rule = over(['app', 'data', 'infra'], never).expectMissing('data')
    expect(judged(rule)).toEqual(nothing)
    expect(rule.violations().declaredEmpty).toBe(true)
    expect(() => rule.check()).not.toThrow()
    expect(() => checkAll([rule])).not.toThrow()
  })

  it('where the condition finds something with no pair', () => {
    const file = (name: string) =>
      `File "${name}" in layer "app" has no matching counterpart in layer "infra"`
    expect(judged(over(['app', 'infra'], never, haveMatchingCounterpart()))).toEqual({
      own: [],
      code: [file('a.ts'), file('b.ts')],
    })
    const own: PairCondition = {
      description: 'have a pair',
      evaluate: (pairs, { rule }) =>
        pairs.length > 0
          ? []
          : [{ rule, element: 'app', file: join(dir, 'src/app/a.ts'), line: 1, message: 'none' }],
    }
    expect(judged(over(['app', 'infra'], never, own))).toEqual({ own: [], code: ['none'] })
  })

  it('where a layer has no file', () => {
    expect(judged(over(['app', 'data'], never)).own).toEqual([
      expect.stringContaining('Layer "data" matched 0 files'),
    ])
  })
})

it('eess-ts check says it once, and no step that the engine refuses', () => {
  const index = pathToFileURL(resolve(import.meta.dirname, '../dist/index.js')).href
  const rules = `import { crossLayer, project, satisfyPairCondition } from '${index}'
const layers = crossLayer(project('tsconfig.json')).layer('app', 'src/app/**').layer('infra', 'src/infra/**')
export default [layers.mapping(() => false).forEachPair().should(satisfyPairCondition('pair up', () => null))]
`
  writeFileSync(join(dir, 'arch.rules.mjs'), rules)
  const cli = resolve(import.meta.dirname, '../dist/cli/bin.js')
  const run = spawnSync(process.execPath, [cli, 'check', 'arch.rules.mjs', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
  })
  expect(run.status).toBe(1)
  expect(run.stdout.split('kept no pair of files').length).toBeGreaterThan(1)
  expect(run.stdout).not.toContain('pass-without-evidence')
  expect(run.stdout).not.toContain('expectEmpty')
})
