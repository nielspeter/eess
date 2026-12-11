/**
 * A builder's `describeRule()` is the caller's to override, so how often a terminal calls it is
 * observable (finding 6202). Stock eess 8595143 calls it lazily: `applyFilters` reads the rule's
 * `describe()` once where its waiver scan runs (anything left after the exclusions), once more
 * where an id-less rule's files hold waivers, and a vacuity finding's `facts.describeRule()` once
 * as it is made. Each count below is the one stock makes for the same rule, measured on 8595143
 * (the session's scratch `described3.mjs`); the native terminals ask the host for it where those
 * reads are, and nowhere else.
 */
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterAll, describe, expect, it, vi } from 'vitest'
import {
  RuleBuilder,
  type ArchViolation,
  type Condition,
  type ConditionContext,
  type RuleDescription,
} from '../src/index.js'

const dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-describe-')))
const waived = join(dir, 'waived.ts')
writeFileSync(waived, 'const a = 1\n// eess-exclude other/rule: elsewhere\nconst b = 2\n')
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const calls = { describeRule: 0 }

interface Elements {
  readonly els: readonly number[]
}

class Counted extends RuleBuilder<number, Elements> {
  protected getElements(): number[] {
    return [...this.project.els]
  }
  override describeRule(): RuleDescription {
    calls.describeRule++
    return super.describeRule()
  }
}

function found(file: string): Condition<number> {
  return {
    description: 'be found',
    evaluate: (els: number[], context: ConditionContext): ArchViolation[] =>
      els.map((x) => ({ rule: context.rule, element: `E${x}`, file, line: 1, message: 'm' })),
  }
}

const rule = (els: readonly number[] = [1, 2], file = '') =>
  new Counted({ els }).should().satisfy(found(file))

/** How often `run` calls the builder's `describeRule()`, whatever it throws or writes. */
function counted(run: () => unknown): number {
  calls.describeRule = 0
  const out = vi.spyOn(process.stdout, 'write').mockImplementation(() => true)
  const err = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
  try {
    run()
  } catch {
    // A check throws what it found: only the calls are counted here.
  } finally {
    out.mockRestore()
    err.mockRestore()
  }
  return calls.describeRule
}

describe('a terminal calls describeRule() as often as stock (finding 6202)', () => {
  const cases: [string, () => unknown, number][] = [
    ['violations()', () => rule().violations(), 1],
    ['check()', () => rule().check(), 1],
    ['warn()', () => rule().warn(), 1],
    ["check({ format: 'json' })", () => rule().check({ format: 'json' }), 1],
    ['a rule with an id', () => rule().rule({ id: 'my/id' }).violations(), 1],
    ['a rule that found nothing', () => rule([]).violations(), 2],
    [
      'a rule that examined nothing',
      () =>
        new Counted({ els: [] })
          .that()
          .satisfy({ description: 'none', test: () => false })
          .should()
          .satisfy(found(''))
          .violations(),
      2,
    ],
    ['an id-less rule over a file that holds a waiver', () => rule([1], waived).violations(), 2],
  ]
  for (const [name, run, stock] of cases) {
    it(`calls it ${String(stock)} time(s) for ${name}`, () => {
      expect(counted(run)).toBe(stock)
    })
  }
})
