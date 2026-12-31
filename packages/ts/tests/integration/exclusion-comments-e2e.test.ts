import { describe, it, expect, afterEach, vi } from 'vitest'
import path from 'node:path'
// Bound to the source under test, not to `@nielspeter/eess`. During plan 0165's
// baseline the kernel and `packages/ts/src` carry SEPARATE copies of these, so a
// kernel import gives `instanceof` a different class and `commentSuppressions()`
// a different registry than the code writes to — green or red for the wrong
// reason. Phase 2 re-unifies them; until then the package's own source is the
// only honest target.
import { ArchRuleError } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import fs from 'node:fs'
import os from 'node:os'
import { project, functions, call, smells } from '../../src/index.js'
import { functionNotContain } from '../../src/conditions/body-analysis-function.js'

/** Temp fixture roots, removed after each test. */
const created: string[] = []

afterEach(() => {
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined && fs.existsSync(dir)) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/**
 * End-to-end coverage for inline exclusion comments
 * (`// eess-exclude <rule-id>: <reason>`).
 *
 * The mechanism was inert for most conditions: only the few conditions that
 * stamped `ruleId` onto their violations (cross-layer, jsx) were excludable,
 * because `isExcludedByComment` early-returns `false` when a violation has no
 * `ruleId`. The fix stamps the rule's own id (`ctx.metadata.id`) onto un-tagged
 * violations inside `applyFilters` before the comment scan, so exclusion works
 * for every condition.
 *
 * `notContain(call(...))` (body-analysis) is exactly a non-stamping condition:
 * `functionNotContain` builds its violations via a hand-rolled object literal
 * with no `ruleId` field. So these tests exercise the regression through the
 * real public path — a fluent rule with `.rule({ id })` over a fixture project —
 * and would fail on the pre-fix kernel.
 */

const tsconfigPath = path.resolve(import.meta.dirname, '../fixtures/exclusion-e2e/tsconfig.json')

// One id for each fixture that holds a waiver: the fixtures are one project, and a rule checked
// alone reads the waivers of its id in every file of it (ADR-028). `violating-plain.ts` holds none.
const RULE_ID = 'test/no-forbidden-call'
const BLOCK_ID = 'test/no-forbidden-block'
const PLAIN_ID = 'test/no-forbidden-plain'
const OTHER_ID = 'test/some-other-rule'

/** A `notContain(call('forbiddenFn'))` rule scoped to a single fixture file. */
function forbiddenCallRule(file: string, id: string) {
  return functions(project(tsconfigPath))
    .that()
    .resideInFile(`**/${file}`)
    .should()
    .notContain(call('forbiddenFn'))
    .rule({ id })
}

describe('inline exclusion comments — end-to-end (condition → applyFilters → exclusion)', () => {
  it('(a) throws when the forbidden call has no exclusion comment', () => {
    let caught: ArchRuleError | undefined
    try {
      forbiddenCallRule('violating-plain.ts', PLAIN_ID).check()
    } catch (err) {
      caught = err as ArchRuleError
    }
    expect(caught).toBeInstanceOf(ArchRuleError)
    expect(caught!.violations).toHaveLength(1)
    expect(caught!.violations[0]!.ruleId).toBe(PLAIN_ID)
  })

  it('(b) passes when a matching single-line exclude comment sits above the violation', () => {
    // Regression case: notContain() does not stamp ruleId itself, so this only
    // passes because applyFilters stamps RULE_ID before scanning comments.
    expect(() => forbiddenCallRule('excluded-single.ts', RULE_ID).check()).not.toThrow()
  })

  it('(c) still throws when the exclude comment names a DIFFERENT rule id (id-scoped)', () => {
    let caught: ArchRuleError | undefined
    try {
      forbiddenCallRule('excluded-single.ts', OTHER_ID).check()
    } catch (err) {
      caught = err as ArchRuleError
    }
    expect(caught).toBeInstanceOf(ArchRuleError)
    expect(caught!.violations).toHaveLength(1)
    expect(caught!.violations[0]!.ruleId).toBe(OTHER_ID)
  })

  it('(d) a rule with NO id cannot be excluded by comment (the id is load-bearing)', () => {
    // Without .rule({ id }) there is no ctx.metadata.id, so the comment has no
    // id to match against and the violation stands.
    //
    // The comment here used to add "applyFilters never stamps or scans", and
    // bug 0255 made the second half false: it now DOES scan, precisely so it
    // can say why the directive did nothing. What is load-bearing — and what
    // this test pins — is that the violation still fires. Review found this
    // test certifying the old wording on a branch that had changed it, because
    // the fix landed in the kernel's copy of `applyFilters` and not this one.
    expect(() =>
      functions(project(tsconfigPath))
        .that()
        .resideInFile('**/excluded-single.ts')
        .should()
        .notContain(call('forbiddenFn'))
        .check(),
    ).toThrow(ArchRuleError)
  })

  it('(d2) …and eess-ts says WHY the directive did nothing (bug 0255)', () => {
    // The half that was missing from this dialect entirely. Without it an
    // adopter of eess-ts — the dialect most people install — got the same
    // silence bug 0255 was filed about, while the changeset said "eess now
    // prints…". Asserted on stderr because that is the channel, and on the
    // absence of a borrowed id because prescribing one collides two rules.
    const lines: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      lines.push(String(chunk))
      return true
    })
    try {
      expect(() =>
        functions(project(tsconfigPath))
          .that()
          .resideInFile('**/excluded-single.ts')
          .should()
          .notContain(call('forbiddenFn'))
          .check(),
      ).toThrow(ArchRuleError)
    } finally {
      spy.mockRestore()
    }
    const stderr = lines.join('')
    expect(stderr).toMatch(/declares no id/)
    expect(stderr).not.toMatch(/\.rule\(\{ id: '[a-z]/) // no borrowed id prescribed
  })

  it('(d3) …and eess-ts reports a directive that suppressed nothing (bug 0255)', () => {
    // The id-scoped half. `excluded-far.ts` carries a directive that is not
    // immediately above the finding, so it can never reach it — the TypeScript
    // shape of the same fault a markdown table cell produces. It is a finding
    // beside the call's, at the directive's line (ADR-028), and no notice.
    const lines: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      lines.push(String(chunk))
      return true
    })
    try {
      const found = functions(project(tsconfigPath))
        .that()
        .resideInFile('**/excluded-far.ts')
        .should()
        .notContain(call('forbiddenFn'))
        .rule({ id: 'demo/no-forbidden' })
        .violations()
      expect(found.map((v) => v.line)).toEqual([7, 1])
      expect(found[1]?.message).toMatch(/^This waiver waives nothing: 'demo\/no-forbidden'/)
    } finally {
      spy.mockRestore()
    }
    expect(lines.join('')).toEqual('')
  })

  it('(d4) …and a WORKING directive is not falsely reported (the spent-tracking guard)', () => {
    // Deleting the `spent` bookkeeping makes every directive that DOES suppress
    // a finding that it waives nothing: `.check()` would throw here.
    const lines: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      lines.push(String(chunk))
      return true
    })
    try {
      functions(project(tsconfigPath))
        .that()
        .resideInFile('**/excluded-single.ts')
        .should()
        .notContain(call('forbiddenFn'))
        .rule({ id: 'test/no-forbidden-call' })
        .check() // passes: the directive suppresses the only finding
    } finally {
      spy.mockRestore()
    }
    expect(lines.join('')).toEqual('')
  })

  it("(d5) …and another rule's directive is not reported as this rule's problem", () => {
    // `excluded-far.ts` carries a directive for `demo/no-forbidden`. Running a
    // DIFFERENT id over the same file must report nothing about it: the call's
    // finding on line 7, and none on the directive's line.
    const lines: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      lines.push(String(chunk))
      return true
    })
    try {
      const found = functions(project(tsconfigPath))
        .that()
        .resideInFile('**/excluded-far.ts')
        .should()
        .notContain(call('forbiddenFn'))
        .rule({ id: 'some/other-rule' })
        .violations()
      expect(found.map((v) => v.line)).toEqual([7])
    } finally {
      spy.mockRestore()
    }
    expect(lines.join('')).toEqual('')
  })

  it('(d6) an id-less rule is named by its own sentence, through the real DSL', () => {
    // Two gaps in one test, both named by review of the previous commit.
    //
    // First: `eess-ts`'s share of this feature was verified only by AGREEING
    // with the kernel via `engine/applyfilters-parity`. That gate compares the
    // two copies to each other, not to a specification — a bug landed in both
    // at once passes it, which review demonstrated by mutating both identically
    // and watching the gate stay green.
    //
    // Second: every other test for this drives `applyFilters` with a hand-built
    // context, so nothing proved a real chain threads its own description into
    // the diagnostic. This one uses no `.rule({ id })` and no `.because()` — the
    // shape an early adopter actually writes — and asserts the sentence the
    // builder composes for itself.
    const lines: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
      lines.push(String(chunk))
      return true
    })
    try {
      expect(() =>
        functions(project(tsconfigPath))
          .that()
          .resideInFile('**/excluded-single.ts')
          .should()
          .notContain(call('forbiddenFn'))
          .check(),
      ).toThrow(ArchRuleError)
    } finally {
      spy.mockRestore()
    }
    const stderr = lines.join('')
    expect(stderr).toMatch(/declares no id/)
    // The rule's own sentence, not a placeholder — asserted on its content so a
    // regression to `unnamed` or to an empty label fails here.
    //
    // Note the escaped quotes: a `resideInFile` rule's own description quotes
    // its glob, so an ORDINARY rule already contains the delimiter. The escaping
    // added alongside this test is not a hypothetical guard against exotic
    // `.because()` prose — it fires on the first real chain anyone writes, and
    // the first version of this assertion failed because `[^"]*` could not span
    // it.
    expect(stderr).toMatch(/This rule \(".*should not contain call.*"\) declares no id/)
    expect(stderr).toMatch(/\\"\*\*\/excluded-single\.ts\\"/)
    expect(stderr).not.toMatch(/\("unnamed"\)/)
  })

  it('the same regression holds through .satisfy(<non-stamping condition>)', () => {
    // .satisfy() is the generic path the rules-family presets use. Passing a
    // body-analysis (non-stamping) condition through it must be excludable too.
    const passing = functions(project(tsconfigPath))
      .that()
      .resideInFile('**/excluded-single.ts')
      .should()
      .satisfy(functionNotContain(call('forbiddenFn')))
      .rule({ id: RULE_ID })
    expect(() => passing.check()).not.toThrow()

    const throwing = functions(project(tsconfigPath))
      .that()
      .resideInFile('**/violating-plain.ts')
      .should()
      .satisfy(functionNotContain(call('forbiddenFn')))
      .rule({ id: PLAIN_ID })
    expect(() => throwing.check()).toThrow(ArchRuleError)
  })

  describe('block form (eess-exclude-start / -end)', () => {
    it('passes when a matching block fences all the violations', () => {
      expect(() => forbiddenCallRule('excluded-block.ts', BLOCK_ID).check()).not.toThrow()
    })

    it('is id-scoped too — throws for a different id, one violation per fenced call', () => {
      let caught: ArchRuleError | undefined
      try {
        forbiddenCallRule('excluded-block.ts', OTHER_ID).check()
      } catch (err) {
        caught = err as ArchRuleError
      }
      expect(caught).toBeInstanceOf(ArchRuleError)
      expect(caught!.violations).toHaveLength(2)
    })
  })
})

/**
 * Bug 0242's headline claim, asserted on the mechanism rather than on a proxy.
 *
 * Every other test for that fix reads a violation's fields. This one commits the
 * `// eess-exclude` an author would actually write and asks the only question
 * that matters: does it still suppress when the filesystem hands the detector
 * its files in the other order?
 *
 * Before the fix a duplicate was reported at whichever member the walk reached
 * first, so this directive suppressed on one machine and not the other — a green
 * build going red with no change on either side. Added after testing review
 * observed that the record's headline was the one thing nothing tested.
 */
describe('a committed duplicate waiver survives a reversed file walk (bug 0242)', () => {
  const DUP_ID = 'smells/duplicate-waiver'

  const body = (name: string): string =>
    `export function ${name}(items: string[]): number {\n` +
    `  let sum = 0\n` +
    `  for (const each of items) {\n` +
    `    sum = sum + each.length\n` +
    `  }\n` +
    `  return sum\n` +
    `}\n`

  /** A two-file duplicate; `waiveIn` names the file that carries the directive. */
  const build = (waiveIn: 'a' | 'b' | 'none'): string => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0242-waiver-'))
    created.push(dir)
    const directive = `// eess-exclude ${DUP_ID}: duplicate accepted for this test\n`
    fs.writeFileSync(path.join(dir, 'a.ts'), (waiveIn === 'a' ? directive : '') + body('alphaFn'))
    fs.writeFileSync(path.join(dir, 'b.ts'), (waiveIn === 'b' ? directive : '') + body('bravoFn'))
    fs.writeFileSync(
      path.join(dir, 'tsconfig.json'),
      JSON.stringify({
        compilerOptions: { strict: true, target: 'ES2022', module: 'ESNext' },
        include: ['*.ts'],
      }),
    )
    return path.join(dir, 'tsconfig.json')
  }

  const run = (tsconfig: string, reverse: boolean): void => {
    resetCommentSuppression()
    const base = project(tsconfig)
    const walked = reverse
      ? { ...base, getSourceFiles: () => [...base.getSourceFiles()].reverse() }
      : base
    smells.duplicateBodies(walked).minDistinctVocabulary(0).minLines(2).rule({ id: DUP_ID }).check()
  }

  it('CONTROL — with no waiver at all the rule reds in both directions', () => {
    // Without this, a rule that found nothing would satisfy the test above.
    const tsconfig = build('none')
    expect(() => {
      run(tsconfig, false)
    }).toThrow(ArchRuleError)
    expect(() => {
      run(tsconfig, true)
    }).toThrow(ArchRuleError)
  })

  it('CONTROL — a waiver on the NON-anchor file suppresses in neither direction', () => {
    // The converse, and the reason the anchor has to be deterministic at all: a
    // directive is bound to one location, so exactly one of the two files can
    // carry it. If `b.ts` also worked, the anchor would not be deciding anything.
    const tsconfig = build('b')
    expect(() => {
      run(tsconfig, false)
    }).toThrow(ArchRuleError)
    expect(() => {
      run(tsconfig, true)
    }).toThrow(ArchRuleError)
  })
})
