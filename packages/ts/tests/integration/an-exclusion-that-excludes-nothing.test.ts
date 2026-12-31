import { afterEach, describe, expect, it, vi } from 'vitest'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ArchRuleError, dispatchRule, finishPreset, mergeCollectResults } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import {
  call,
  checkAll,
  collectViolations,
  functions,
  generateBaseline,
  modules,
  project,
  silent,
  smells,
  type SilentExclusion,
} from '../../src/index.js'

/**
 * ADR-028 clause 6 (bug 1124): an entry of `.excluding()` that matches no finding of its rule is a
 * finding of that rule, an error at every door. A rule checked alone is taken as the only holder of
 * its id; where the whole run is seen, an entry that any rule of that id used is in use.
 */

const ID = 'demo/no-eval'
const EXCLUDES_NOTHING = 'This exclusion excludes nothing: '

const created: string[] = []

afterEach(() => {
  resetCommentSuppression()
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** A project of `files`, by path from its folder. */
function app(files: Readonly<Record<string, string>>): { tsconfig: string; dir: string } {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-excludes-nothing-')))
  created.push(dir)
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    fs.writeFileSync(path.join(dir, name), text)
  }
  const tsconfig = path.join(dir, 'tsconfig.json')
  const config = { compilerOptions: { strict: true }, include: ['src/**/*.ts', 'tools/**/*.ts'] }
  fs.writeFileSync(tsconfig, JSON.stringify(config))
  return { tsconfig, dir }
}

/** `run` in `src/` and `tool` in `tools/` each call `eval`; `clean` in `src/` does not. */
const twoCalls = () =>
  app({
    'src/a.ts': "export function run(): void { eval('1') }\nexport function clean(): void {}\n",
    'tools/b.ts': "export function tool(): void { eval('2') }\n",
  })

/** No function under `folder` calls `eval`, but for `list`. */
function noEval(
  tsconfig: string,
  folder: string,
  list: readonly (string | RegExp | SilentExclusion)[],
  id: string | null = ID,
) {
  const rule = functions(project(tsconfig))
    .that()
    .resideInFolder(`**/${folder}`)
    .should()
    .notContain(call('eval'))
    .excluding(...list)
    .expectAllExcluded()
  return id === null ? rule : rule.rule({ id })
}

/** `silent()` as JavaScript, or a rule file written for 1.x, calls it: the type requires the reason, and the call does not. */
const {
  silent: asBefore,
}: { silent(this: void, pattern: string, reason?: string): SilentExclusion } = {
  silent,
}

interface Said {
  /** What each finding says excludes nothing, as it names it. */
  stale: string[]
  /** The other findings' elements. */
  others: string[]
  stderr: string
}

/** What `run` throws, or hands back. */
function said(run: () => unknown): Said {
  let stderr = ''
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    stderr += String(chunk)
    return true
  })
  let found: readonly { element: string; message: string }[] = []
  try {
    const back = run()
    if (Array.isArray(back)) found = back
  } catch (err) {
    if (!(err instanceof ArchRuleError)) throw err
    found = err.violations
  } finally {
    spy.mockRestore()
  }
  const stale = found.filter((v) => v.message.startsWith(EXCLUDES_NOTHING))
  return {
    stale: stale.map((v) => v.element),
    others: found.filter((v) => !stale.includes(v)).map((v) => v.element),
    stderr,
  }
}

describe('an entry of .excluding() that matches no finding of its rule is an error (ADR-028)', () => {
  it('at each terminal, beside an entry that is in use, and the note is gone', () => {
    const { tsconfig } = twoCalls()
    const rule = () => noEval(tsconfig, 'src', ['run', 'Gone.ts'])
    for (const door of [() => rule().check(), () => rule().warn(), () => rule().violations()]) {
      expect(said(door)).toMatchObject({ stale: ["'Gone.ts'"], others: [] })
      resetCommentSuppression()
    }
    expect(said(() => rule().check()).stderr).not.toContain('Unused exclusion')
    // Taken out, the rule passes: what was wrong was the list.
    expect(said(() => noEval(tsconfig, 'src', ['run']).check())).toMatchObject({ stale: [] })
  })

  it('of a rule that says it looks at nothing, in words that are true of it', () => {
    const { tsconfig } = twoCalls()
    const rule = (...list: (string | SilentExclusion)[]) =>
      functions(project(tsconfig))
        .that()
        .haveNameMatching(/^generated/)
        .should()
        .notContain(call('eval'))
        .expectEmpty()
        .excluding(...list)
        .rule({ id: ID })
    expect(said(() => rule('Gone.ts').check())).toMatchObject({ stale: ["'Gone.ts'"], others: [] })
    const [found] = rule('Gone.ts').violations()
    // Neither of the two causes it gives any other rule: no finding is gone, and none is written otherwise.
    expect(found?.message).toContain('.expectEmpty()')
    expect(found?.message).not.toContain('the finding is gone')
    expect(found?.suggestion).toContain("Take it out of this rule's exclusions")
    // The ways out it names: out of the list, or declared.
    expect(said(() => rule().check())).toMatchObject({ stale: [], others: [] })
    const declared = rule(silent('Gone.ts', 'only the api generates code'))
    expect(said(() => declared.check())).toMatchObject({ stale: [], others: [] })
  })

  it('beside a finding that stays, and in a rule that finds nothing', () => {
    const { tsconfig } = twoCalls()
    const beside = noEval(tsconfig, 'src', ['Gone.ts'])
    expect(said(() => beside.check())).toMatchObject({ stale: ["'Gone.ts'"], others: ['run'] })
    const clean = modules(project(tsconfig))
      .should()
      .notImportFrom('**/nowhere/**')
      .excluding(/legacy/i)
      .rule({ id: 'demo/clean' })
    expect(said(() => clean.check())).toMatchObject({ stale: ['/legacy/i'], others: [] })
  })

  it('names the rule and the entry as written, and says what to do', () => {
    const { tsconfig } = twoCalls()
    const [text, pattern] = noEval(tsconfig, 'src', ['run', 'Gone.ts', /Old$/]).violations()
    expect(text).toMatchObject({ ruleId: ID, bypassFilters: true, element: "'Gone.ts'" })
    expect(text?.message).toContain(`'Gone.ts' matches no finding of '${ID}'`)
    expect(text?.message).toContain('its file (the absolute path)')
    expect(pattern?.element).toBe('/Old$/')
    const fix = text?.suggestion ?? ''
    // The rule may have stopped to look at it: said first, with how much it looks at, for the entry is what shows that.
    expect(text?.message).toContain('it examined 2 subjects;')
    expect(fix).toMatch(
      /^First see whether what the entry is for is still in the code: where it is .* mend what the rule selects \(its `\.that\(\)`, .* keep the entry, .* Else take it out of this rule's exclusions, or correct it/,
    )
    // The three ways an entry is in use elsewhere, each with its way out: none of them is to delete it there.
    expect(fix).toContain('give each rule the entries it uses')
    expect(fix).toContain(`If another rule shares the id '${ID}'`)
    expect(fix).toContain("silent('Gone.ts', '<why it may match nothing here>')")
    expect(pattern?.suggestion).toContain("silent(/Old$/, '<why it may match nothing here>')")
  })

  it('each way it names ends green where it applies: the thing is gone, or the rule no longer looks at it', () => {
    /** No function of `folder` is named `legacy…`, but for `list`. */
    const noLegacy = (tsconfig: string, folder: string, list: readonly string[]) =>
      functions(project(tsconfig))
        .that()
        .resideInFolder(`**/${folder}`)
        .and()
        .haveNameMatching(/^legacy/)
        .should()
        .notExist()
        .excluding(...list)
        .expectAllExcluded()
        .rule({ id: ID })
    const stands = 'export function legacyOne(): void {}\n'
    const before = app({ 'src/a.ts': stands }).tsconfig
    expect(said(() => noLegacy(before, 'src', ['legacyOne']).check()).stale).toEqual([])

    // Renamed: the rule looks at nothing, as it should. Taken out, it is green.
    const renamed = app({ 'src/a.ts': stands.replace('legacyOne', 'current') }).tsconfig
    const [left, ...others] = noLegacy(renamed, 'src', ['legacyOne']).violations()
    expect(others).toEqual([])
    expect(left?.message).toContain('it examined 0 subjects;')
    expect(left?.suggestion).toMatch(
      /^First see whether what the entry is for is still in the code: .* Else take it out/,
    )
    expect(said(() => noLegacy(renamed, 'src', []).check())).toMatchObject({
      stale: [],
      others: [],
    })

    // Moved to a folder the rule does not select: still in the code, so the rule is mended and the entry kept.
    const moved = app({ 'src/b.ts': 'export {}\n', 'tools/a.ts': stands }).tsconfig
    const list = ['legacyOne']
    expect(said(() => noLegacy(moved, 'src', list).check()).stale).toEqual(["'legacyOne'"])
    expect(said(() => noLegacy(moved, 'tools', list).check())).toMatchObject({
      stale: [],
      others: [],
    })
  })

  it('a rule with no id is named by its sentence', () => {
    const { tsconfig } = twoCalls()
    const [found] = noEval(tsconfig, 'src', ['run', 'Gone.ts'], null).violations()
    expect(found?.message).toContain("'Gone.ts' matches no finding of this rule")
    expect(found?.rule).toContain("not contain call to 'eval'")
    expect(found?.suggestion).not.toContain('shares the id')
  })

  it('an entry whose finding another entry takes first is in use, in either order', () => {
    const { tsconfig } = twoCalls()
    const list = ['run', /^ru/]
    for (const order of [list, [...list].reverse()]) {
      expect(said(() => noEval(tsconfig, 'src', order).check())).toMatchObject({
        stale: [],
        others: [],
      })
    }
  })

  it('an entry whose finding a comment or a baseline would take is in use', () => {
    const waived = `// eess-exclude ${ID}: the shell may\nexport function run(): void { eval('1') }\n`
    const { tsconfig, dir } = app({ 'src/a.ts': waived })
    // The exclusion is asked first, so it is the comment that is left over (ADR-028's table).
    const both = said(() => noEval(tsconfig, 'src', ['run']).check())
    expect(both.stale).toEqual([])
    expect(both.others).toEqual([`${ID}@${path.join(dir, 'src/a.ts')}:1`])
  })
})

describe('silent() declares that an entry may match nothing, and says why (ADR-028)', () => {
  it('with a reason, nothing is said of it, and it still excludes what it matches', () => {
    const { tsconfig } = twoCalls()
    const why = 'shared by the workspaces, and only some have one'
    const list = [silent('run', why), silent('Gone.ts', why), silent(/Old$/, why)]
    expect(said(() => noEval(tsconfig, 'src', list).check())).toMatchObject({
      stale: [],
      others: [],
    })
  })

  const reasons: [string, [] | [string]][] = [
    ['none', []],
    ['an empty one', ['']],
    ['spaces', ['  ']],
  ]
  it.each(reasons)(
    'without a reason (%s) it declares nothing, and that is what is said',
    (_, given) => {
      const { tsconfig } = twoCalls()
      const [inUse, unreasoned] = [asBefore('run', ...given), asBefore('Gone.ts', ...given)]
      const rule = noEval(tsconfig, 'src', [inUse, unreasoned])
      expect(said(() => rule.check())).toMatchObject({ stale: ["'Gone.ts'"], others: [] })
      const [found] = rule.violations()
      expect(found?.message).toContain('`silent()` declares that an entry may match nothing')
      expect(found?.message).toContain('states no reason')
      expect(found?.suggestion).toContain('give `silent()` the reason')
    },
  )
})

describe('a rule that did not judge says nothing of its entries (ADR-028 clause 1)', () => {
  it('a selector that matches nothing is the finding, and not the entries it left unread', () => {
    const { tsconfig } = twoCalls()
    const misspelt = noEval(tsconfig, 'srk', ['run'])
    for (const door of [() => misspelt.check(), () => misspelt.warn()]) {
      expect(said(door)).toMatchObject({ stale: [], others: ['**/srk'] })
    }
  })

  it('so does a detector whose folder is not there, and it speaks of its list where one folder is', () => {
    const { tsconfig } = twoCalls()
    const twins = (...folders: string[]) =>
      folders
        .reduce(
          (smell, folder) => smell.inFolder(folder),
          smells.duplicateBodies(project(tsconfig)).minLines(1),
        )
        .excluding('run')
        .rule({ id: ID })
    for (const gone of [['srk/**'], ['srk/**', 'tool/**']]) {
      const { stale, others } = said(() => twins(...gone).check())
      expect({ stale, red: others.length }, gone.join()).toEqual({ stale: [], red: 1 })
    }
    expect(said(() => twins('src/**').check()).stale).toHaveLength(1)
  })

  it('so do exclusions that take every finding, where that is not declared', () => {
    const { tsconfig } = twoCalls()
    const undeclared = functions(project(tsconfig))
      .that()
      .resideInFolder('**/src')
      .should()
      .notContain(call('eval'))
      .excluding('run', 'Gone.ts')
      .rule({ id: ID })
    expect(said(() => undeclared.check())).toMatchObject({ stale: [], others: [ID] })
    expect(said(() => undeclared.check()).stderr).not.toContain('Unused exclusion')
  })
})

describe('two rules of one id, one list (ADR-028 clause 7)', () => {
  const LIST = ['run', 'tool']
  const halves = (tsconfig: string, list: readonly string[] = LIST) => [
    noEval(tsconfig, 'src', list),
    noEval(tsconfig, 'tools', list),
  ]
  /** The doors that see both rules, each over `rules`. */
  const doors: [string, (rules: ReturnType<typeof halves>) => unknown][] = [
    ['checkAll', (rules) => checkAll(rules)],
    [
      "a preset's end",
      (rules) => finishPreset(mergeCollectResults(rules.map((r) => r.violations()))),
    ],
    ['collectViolations', (rules) => collectViolations(...rules)],
  ]

  it.each(doors)('%s: an entry that one of them uses is in use, in either order', (_, end) => {
    const { tsconfig } = twoCalls()
    for (const rules of [halves(tsconfig), halves(tsconfig).reverse()]) {
      expect(said(() => end(rules))).toMatchObject({ stale: [], others: [] })
      resetCommentSuppression()
    }
  })

  it.each(doors)('%s: one that neither uses is said', (_, end) => {
    const { tsconfig } = twoCalls()
    const found = said(() => end(halves(tsconfig, [...LIST, 'Gone.ts'])))
    expect(new Set(found.stale)).toEqual(new Set(["'Gone.ts'"]))
    expect(found.others).toEqual([])
  })

  it('a text and a pattern written alike are two entries', () => {
    const { tsconfig } = twoCalls()
    // `/tool/` as a text matches nothing, though the other rule uses the pattern `/tool/`.
    const rules = [noEval(tsconfig, 'src', ['run', '/tool/']), noEval(tsconfig, 'tools', [])]
    const used = functions(project(tsconfig))
      .that()
      .resideInFolder('**/tools')
      .should()
      .notContain(call('eval'))
      .excluding(/tool/)
      .expectAllExcluded()
      .rule({ id: ID })
    expect(said(() => checkAll([...rules.slice(0, 1), used])).stale).toEqual(["'/tool/'"])
  })

  it('each checked alone says the entries of the other, with the way out', () => {
    const { tsconfig } = twoCalls()
    const [src, tools] = halves(tsconfig)
    expect(said(() => src?.check()).stale).toEqual(["'tool'"])
    expect(said(() => tools?.check()).stale).toEqual(["'run'"])
  })

  it('none is said of an id of which one rule did not judge, whichever is judged first', () => {
    const { tsconfig } = twoCalls()
    const rules = [noEval(tsconfig, 'src', LIST), noEval(tsconfig, 'toolz', LIST)]
    for (const [, end] of doors) {
      for (const order of [rules, [...rules].reverse()]) {
        expect(said(() => end(order))).toMatchObject({ stale: [], others: ['**/toolz'] })
        resetCommentSuppression()
      }
    }
  })

  it("dispatchRule leaves a warning rule's entries to the preset's end", () => {
    const { tsconfig } = twoCalls()
    const run = () =>
      finishPreset(
        mergeCollectResults(
          halves(tsconfig).map((rule) => dispatchRule(rule, ID, 'warn', undefined)),
        ),
      )
    const found = said(run)
    expect(found).toMatchObject({ stale: [], others: [] })
    expect(found.stderr).not.toContain(EXCLUDES_NOTHING)
  })
})

describe('rules of different ids, one list', () => {
  it('each is told of the entries it does not use, for they would excuse its next finding', () => {
    const { tsconfig } = twoCalls()
    const list = ['run', 'tool']
    const rules = [
      noEval(tsconfig, 'src', list, 'demo/a'),
      noEval(tsconfig, 'tools', list, 'demo/b'),
    ]
    expect(said(() => checkAll(rules)).stale).toEqual(["'tool'", "'run'"])
  })
})

describe('nothing but the list clears it (ADR-028 clause 3)', () => {
  it('not another exclusion, not a baseline that holds everything else', () => {
    const { tsconfig, dir } = twoCalls()
    const catchAll = noEval(tsconfig, 'src', ['run', 'Gone.ts', /excludes nothing/, /./])
    expect(said(() => catchAll.check()).stale).toEqual(["'Gone.ts'", '/excludes nothing/'])
    const file = path.join(dir, 'known.json')
    const rule = noEval(tsconfig, 'src', ['Gone.ts'])
    const made = said(() => generateBaseline(rule.violations(), file))
    expect(made.stderr).toContain(EXCLUDES_NOTHING)
    expect(fs.readFileSync(file, 'utf8')).not.toContain('Gone.ts')
  })
})
