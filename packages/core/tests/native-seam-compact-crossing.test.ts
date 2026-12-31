/**
 * A rule's findings cross the seam compactly (finding 6184): a condition's plain findings are
 * answered as their count, and a terminal's as the columns of the members it reads, which it asks
 * for. Every answer must be the one the findings handed whole give. Each case below is judged twice:
 * as written, and with one member added that the engine does not read and that makes no finding
 * plain (an object), which hands every finding whole at both crossings. The two answers (the
 * findings `violations()` returns, what `check()` throws and writes, what `warn()` writes) must be
 * equal, and the first must have crossed compactly where its findings are plain.
 */
import { createRequire } from 'node:module'
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest'
import {
  collectResult,
  RuleBuilder,
  type ArchViolation,
  type CollectResult,
  type Condition,
  type ConditionContext,
} from '../src/index.js'
import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-compact-')))
const waived = join(dir, 'waived.ts')
writeFileSync(waived, 'const a = 1\n// eess-exclude my/rule: accepted here\nconst b = 2\n')
const plainFile = join(dir, 'plain.ts')
writeFileSync(plainFile, 'const a = 1\nconst b = 2\nconst c = 3\n')

/** What crossed: whether a condition answered a count, and whether a terminal asked for columns. */
const crossed = { plain: 0, whole: 0, asked: 0, handed: 0 }
const binding: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
const engine: unknown = Reflect.get(Object(binding), 'Engine')
const proto: unknown = Reflect.get(Object(engine), 'prototype')
for (const method of ['judge', 'judgeWith']) {
  const original: unknown = Reflect.get(Object(proto), method)
  if (typeof original !== 'function') continue
  Reflect.set(Object(proto), method, function (this: unknown, body: string, host?: unknown) {
    if (body.includes('"op":"terminal"')) {
      if (body.includes('"ask":true')) crossed.asked++
      else crossed.handed++
    }
    const watched =
      typeof host === 'function'
        ? (call: string): unknown => {
            const answer: unknown = Reflect.apply(host, undefined, [call])
            if (typeof answer === 'string' && answer.startsWith('{"plain":')) crossed.plain++
            else if (typeof answer === 'string' && answer.startsWith('{"violations":'))
              crossed.whole++
            return answer
          }
        : host
    const out: unknown = Reflect.apply(
      original,
      this,
      host === undefined ? [body] : [body, watched],
    )
    return out
  })
}

class Widgets extends RuleBuilder<number, object> {
  protected getElements(): number[] {
    return [1, 2, 3]
  }
}

type Make = (rule: string) => Record<string, unknown>[]

/** A condition returning `make`'s findings, each with `extra` added where given. */
function condition(make: Make, extra?: () => object): Condition<number> {
  return {
    description: 'be found',
    evaluate: (_e: number[], context: ConditionContext): ArchViolation[] =>
      make(context.rule)
        .map((f) => (extra === undefined ? f : { ...f, extra: extra() }))
        .map(asFound),
  }
}
function asFound(f: Record<string, unknown>): ArchViolation
function asFound(f: Record<string, unknown>): unknown {
  return f
}

/** A finding as compared: its members the engine reads, `extra` left out. */
function seen(v: ArchViolation): Record<string, unknown> {
  const out: Record<string, unknown> = { ...v }
  delete out['extra']
  return out
}

/** Each terminal of a rule over `make`'s findings: what it returns, throws and writes. */
function judged(make: Make, extra?: () => object): unknown {
  const writes: string[] = []
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    writes.push(String(chunk))
    return true
  })
  const rule = () =>
    new Widgets({})
      .should()
      .satisfy(condition(make, extra))
      .rule({ id: 'my/rule', suggestion: 'fix it', docs: 'https://d' })
      .because('it matters')
  const out: Record<string, unknown> = {}
  try {
    out['violations'] = rule().violations().map(seen)
    out['excluded'] = rule().excluding('E1', /^E2/).violations().map(seen)
    try {
      rule().check()
      out['check'] = 'passed'
    } catch (error) {
      out['check'] = {
        message: error instanceof Error ? error.message : String(error),
        violations: arrayOf(Reflect.get(Object(error), 'violations')).map(seen),
      }
    }
    try {
      rule().check({ format: 'json' })
    } catch (error) {
      out['json'] = error instanceof Error ? error.constructor.name : String(error)
    }
    rule().warn()
  } catch (error) {
    out['threw'] = error instanceof Error ? `${error.constructor.name}: ${error.message}` : error
  } finally {
    spy.mockRestore()
  }
  out['writes'] = writes
  return out
}
function arrayOf(v: unknown): ArchViolation[] {
  return Array.isArray(v) ? v.map(asFound) : []
}

const finding = (rule: string, element: string, more: Record<string, unknown> = {}) => ({
  rule,
  element,
  file: plainFile,
  line: 1,
  message: `${element} is found`,
  ...more,
})

const cases: [string, Make, boolean][] = [
  ['plain findings', (r) => [finding(r, 'E0'), finding(r, 'E1'), finding(r, 'E22')], true],
  ['a finding given twice', (r) => [finding(r, 'E0'), finding(r, 'E0')], true],
  [
    'missing and undefined members',
    (r) => [{ rule: r, element: 'E3' }, finding(r, 'E4', { file: undefined, line: undefined })],
    true,
  ],
  [
    'every optional member, null among them',
    (r) => [
      finding(r, 'E5', {
        ruleId: 'their/rule',
        because: null,
        suggestion: 'own',
        docs: undefined,
        codeFrame: '> 1',
        identity: 'id',
        measured: Number.NaN,
        measuredUnit: 'ms',
        severity: 'warn',
        relatedFiles: [waived],
        bypassFilters: false,
        note: 'a member eess does not read',
      }),
      finding(r, 'E6', { measured: 2.5, severity: null }),
    ],
    true,
  ],
  ['a waived line', (r) => [finding(r, 'E7', { file: waived, line: 3 }), finding(r, 'E8')], true],
  ['no findings', () => [], true],
  // Not plain: handed whole either way.
  [
    'a member the host holds',
    (r) => [finding(r, 'E9', { element: { toString: () => 'E9' } })],
    false,
  ],
  [
    'a finding that bypasses the filters',
    (r) => [finding(r, 'E10', { bypassFilters: true })],
    false,
  ],
  ['a lone half of a surrogate pair', (r) => [finding(r, 'E\ud80011')], false],
  ['a line that is no line', (r) => [finding(r, 'E12', { line: -1 })], false],
]

/**
 * A rule whose condition's findings are read where it returns them: each member's getter counts
 * its reads, and `describeRule()`, where the builder overrides it, renames a finding the
 * condition returned, as a caller's code may between the condition and the terminal.
 */
function counted(renames: boolean): { reads: number; violations: string[]; check: string[] } {
  const seen = { reads: 0 }
  const kept: Record<string, unknown>[] = []
  const make = (rule: string, element: string): Record<string, unknown> => {
    const f: Record<string, unknown> = { rule, file: plainFile, line: 1, message: 'is found' }
    let name = element
    Object.defineProperty(f, 'element', {
      enumerable: true,
      get: () => (seen.reads++, name),
      set: (v: string) => (name = v),
    })
    kept.push(f)
    return f
  }
  const found: Condition<number> = {
    description: 'be found',
    evaluate: (_e: number[], context: ConditionContext): ArchViolation[] =>
      [make(context.rule, 'E0'), make(context.rule, 'E1')].map(asFound),
  }
  class Renames extends Widgets {
    override describeRule() {
      for (const f of kept) f['element'] = 'renamed'
      return super.describeRule()
    }
  }
  const rule = () => (renames ? new Renames({}) : new Widgets({})).should().satisfy(found)
  const violations = rule()
    .violations()
    .map((v) => v.element)
  seen.reads = 0
  const writes: string[] = []
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    writes.push(String(chunk))
    return true
  })
  try {
    rule().check()
  } catch {
    // What it throws is its report's: compared below.
  } finally {
    spy.mockRestore()
  }
  return {
    reads: seen.reads,
    violations,
    check: writes.join('').match(/— \S+$/gmu) ?? [],
  }
}

describe('a rule’s findings read once where its condition returns them (finding 6184)', () => {
  it('reads each member once where nothing of the caller’s runs before the terminal', () => {
    const once = counted(false)
    expect(once.reads).toBe(2)
    expect(once.violations).toEqual(['E0', 'E1'])
    expect(once.check).toEqual(['— E0', '— E1'])
  })

  it('reads them again at the terminal after a describeRule() of the caller’s', () => {
    const again = counted(true)
    // Read where the condition returned them, and again at the terminal, before its request; the
    // caller's `describeRule()` runs inside the request where stock's `applyFilters` calls it,
    // after the filters read the findings and before the report does: the findings it renames are
    // returned renamed, and reported as the terminal read them (finding 6202).
    expect(again.reads).toBe(4)
    expect(again.violations).toEqual(['renamed', 'renamed'])
    expect(again.check).toEqual(['— E0', '— E1'])
  })
})

/** What `check()` reports of a rule whose own receipt renames its finding when `key` of its evidence is read. */
function reportedOf(key: string): string[] {
  class Own extends Widgets {
    protected override collectViolations(): CollectResult {
      const one = { rule: 'r', element: 'E0', file: plainFile, line: 1, message: 'is found' }
      const renames = { get: () => void (one.element = 'renamed') }
      return Object.defineProperty(collectResult([one], { examined: 1 }), key, renames)
    }
  }
  const writes: string[] = []
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    writes.push(String(chunk))
    return true
  })
  try {
    expect(() => {
      new Own({})
        .should()
        .satisfy(condition(() => []))
        .check()
    }).toThrow()
  } finally {
    spy.mockRestore()
  }
  return writes.join('').match(/— \S+$/gmu) ?? []
}

describe('a receipt whose evidence runs code of the caller’s where it is read', () => {
  it.each([
    'sourceEmpty',
    'declaredEmpty',
    'notRun',
    'deadGlob',
    'undecided',
    'declaredMissing',
    'looked',
  ])('is reported as that left its findings: %s', (key) => {
    expect(reportedOf(key)).toEqual(['— renamed'])
  })
})

afterAll(() => rmSync(dir, { recursive: true, force: true }))

afterEach(() => {
  crossed.plain = crossed.whole = crossed.asked = crossed.handed = 0
})

describe('the compact crossing of a rule’s findings (finding 6184)', () => {
  for (const [name, make, plain] of cases) {
    it(`answers ${name} as the findings handed whole do`, () => {
      const compact = judged(make)
      const counts = { ...crossed }
      crossed.plain = crossed.whole = crossed.asked = crossed.handed = 0
      const whole = judged(make, () => ({}))
      expect(compact).toEqual(whole)
      // No finding to add a member to: both cross as a count.
      const some = make('r').length > 0
      if (some) expect(crossed.plain).toBe(0)
      if (plain) {
        expect(counts.plain).toBeGreaterThan(0)
        expect(counts.whole).toBe(0)
        if (some) expect(counts.asked).toBeGreaterThan(0)
      } else {
        expect(counts.plain).toBe(0)
      }
    })
  }
})
