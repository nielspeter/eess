import { describe, it, expect } from 'vitest'
import { dedupeConfigFindings } from '../src/dedupe-config-findings.js'
import type { ArchViolation } from '../src/violation.js'

const config = (over: Partial<ArchViolation> = {}): ArchViolation => ({
  rule: 'preset/x',
  ruleId: 'preset/x',
  // The offending GLOB — the thing the author actually wrote, which is what the
  // key's third part is for. This used to be `'preset/x'`, the rule id again,
  // which is the one shape that must NEVER collapse; every collapse assertion
  // below was passing over a fixture that did not represent the case it named.
  element: '**/src/not-built-yet/**',
  file: 'rules.ts',
  line: 0,
  message: 'construct nothing',
  suggestion: 'construct nothing',
  bypassFilters: true,
  ...over,
})

const ordinary = (over: Partial<ArchViolation> = {}): ArchViolation => ({
  rule: 'r',
  element: 'Thing',
  file: 'src/thing.ts',
  line: 3,
  message: 'a real problem',
  ...over,
})

describe('dedupeConfigFindings', () => {
  it('passes ordinary (non-bypassFilters) violations through untouched, never collapsed', () => {
    const violations = [ordinary({ element: 'A' }), ordinary({ element: 'A' })]
    expect(dedupeConfigFindings(violations)).toHaveLength(2)
  })

  it('collapses N identical-shaped config findings to 1, with a count note appended', () => {
    const violations = [config(), config(), config()]
    const result = dedupeConfigFindings(violations)
    expect(result).toHaveLength(1)
    expect(result[0]!.message).toContain('Reported 3 times')
    expect(result[0]!.suggestion).toContain('Reported 3 times')
  })

  // Bug 0461: the note is the collapse's, so it says only what the collapse knows. "This one option
  // generated N rules that cannot enforce anything" was true of a preset's dead glob alone, and the
  // collapse merges every configuration finding: an unread box mark, an undecided subject, an
  // instrument that ran out, each reported by rules that enforce everything else.
  it('the note says how many times the key was reported, never that they were generated, dead or one edit', () => {
    const [only] = dedupeConfigFindings([config(), config()])
    expect(only?.message).toBe(
      'construct nothing Reported 2 times in this run under this rule id and subject; listed once.',
    )
    expect(only?.suggestion).toBe(only?.message)
  })

  it('keeps a single config finding unchanged — no note when there is nothing to affect', () => {
    const result = dedupeConfigFindings([config()])
    expect(result).toHaveLength(1)
    expect(result[0]!.message).toBe('construct nothing')
  })

  it('does not collapse across different rule files (bug 0099 class)', () => {
    const violations = [config({ file: 'a.rules.ts' }), config({ file: 'b.rules.ts' })]
    expect(dedupeConfigFindings(violations)).toHaveLength(2)
  })

  it('does not collapse across different rule ids', () => {
    const violations = [
      config({ ruleId: 'preset/x' }),
      config({ ruleId: 'preset/y', rule: 'preset/y' }),
    ]
    expect(dedupeConfigFindings(violations)).toHaveLength(2)
  })

  it('never collapses when the identity is the "unnamed" sentinel — a missing key means keep it', () => {
    const violations = [
      config({ rule: 'unnamed', ruleId: undefined, element: 'unnamed' }),
      config({ rule: 'unnamed', ruleId: undefined, element: 'unnamed' }),
    ]
    expect(dedupeConfigFindings(violations)).toHaveLength(2)
  })

  it('CONTROL: a non-emitter finding whose element repeats its id still collapses', () => {
    // The guard is keyed on the emitter id SET, not on the `element === identity`
    // shape. A first cut used the shape and was too broad: a real rule with a real
    // narrowing and no glob to name looks identical, and two instances of it
    // genuinely are one edit. `packages/ts`'s `the-floor.test.ts` reds on that
    // over `smells.duplicateBodies(p).minLines(500)`; this is the same control,
    // held locally so the kernel unit does not depend on a dialect to state it.
    const violations = [
      config({ ruleId: 'x/no-dup', rule: 'x/no-dup', element: 'x/no-dup' }),
      config({ ruleId: 'x/no-dup', rule: 'x/no-dup', element: 'x/no-dup' }),
    ]
    expect(dedupeConfigFindings(violations)).toHaveLength(1)
  })

  it('preserves declaration order, keeping the first occurrence', () => {
    const first = config({ message: 'first seen' })
    const second = config({ message: 'second seen' })
    const result = dedupeConfigFindings([first, second])
    expect(result[0]!.message).toContain('first seen')
  })

  // Bug 0782: a rule keeps each cause of its own apart, by its line and its words, and the run's
  // collapse merged them again and said that one was a repeat of the other.
  it.each([
    ['line', { line: 4 }],
    ['message', { message: 'constructs nothing either' }],
    ['remedy', { suggestion: 'construct something' }],
    ['remedy, which one of them lacks', { suggestion: undefined }],
  ])('two findings that differ in their %s are both listed, neither with a note', (_, over) => {
    const both = [config(), config(over)]
    expect(dedupeConfigFindings(both)).toEqual(both)
  })

  // The review of #446, its B1: the place of a kept finding was looked for by less than it is kept
  // apart by, so where one was told again before another differed, the other was lost and the first
  // was listed twice. Every order of the two, for each part of the key.
  it.each([
    ['line', { line: 4 }],
    ['message', { message: 'constructs nothing either' }],
    ['line and message', { line: 4, message: 'constructs nothing either' }],
    ['remedy', { suggestion: 'construct something' }],
    ['remedy, which one of them lacks', { suggestion: undefined }],
  ])(
    'two that differ in their %s are each listed as they are, whatever is told again',
    (_, over) => {
      const [a, b] = [config(), config(over)]
      const twice = (v: ArchViolation): ArchViolation => {
        const note = ' Reported 2 times in this run under this rule id and subject; listed once.'
        const { suggestion } = v
        return {
          ...v,
          message: v.message + note,
          suggestion: suggestion === undefined ? undefined : suggestion + note,
        }
      }
      expect(dedupeConfigFindings([a, a, b])).toEqual([twice(a), b])
      expect(dedupeConfigFindings([a, a, b, b])).toEqual([twice(a), twice(b)])
      expect(dedupeConfigFindings([b, b, a])).toEqual([twice(b), a])
      expect(dedupeConfigFindings([a, b, a])).toEqual([twice(a), b])
      expect(dedupeConfigFindings([a, b, b])).toEqual([a, twice(b)])
      expect(dedupeConfigFindings([a, b, a, b])).toEqual([twice(a), twice(b)])
    },
  )

  it('leaves an undefined suggestion undefined rather than appending to nothing', () => {
    const violations = [config({ suggestion: undefined }), config({ suggestion: undefined })]
    const result = dedupeConfigFindings(violations)
    expect(result[0]!.suggestion).toBeUndefined()
  })
})
