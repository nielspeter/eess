/**
 * `checkAll()` over a rule with more violations than one function call takes arguments (eess bug
 * 0667's audit, finding 6117). On Node 24.22.0 `[].push(...a)` throws `RangeError: Maximum call
 * stack size exceeded` from about 116,000 to 125,000 elements; the host handed a run's receipt to
 * the kernel's end of the run with such a spread, so the run crashed where it should report them.
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { isArchRuleError, type ArchViolation, type ConditionContext } from '@nielspeter/eess'
import { checkAll } from '../../src/core/check-all.js'
import { TestRuleBuilder, stubProject, type TestElement } from '../support/test-rule-builder.js'

const MANY = 200_000

afterEach(() => {
  vi.restoreAllMocks()
})

describe('checkAll() over a rule with more violations than a call takes (bug 0667, finding 6117)', () => {
  it('throws every violation, not a RangeError', () => {
    const rule = new TestRuleBuilder(stubProject, [
      { name: 'one', file: '/stub/a.ts', line: 1, exported: true },
    ]).withCondition({
      description: 'report many',
      evaluate: (_elements: TestElement[], context: ConditionContext): ArchViolation[] =>
        Array.from({ length: MANY }, (_, i) => ({
          rule: context.rule,
          element: `element-${i}`,
          file: '/stub/a.ts',
          line: 1,
          message: `element-${i} is one of many`,
        })),
    })
    // The report of 200,000 findings is written; it is not what this test reads.
    vi.spyOn(process.stdout, 'write').mockImplementation(() => true)
    vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
    let thrown: unknown
    try {
      checkAll([rule])
    } catch (error) {
      thrown = error
    }
    vi.restoreAllMocks()
    expect(thrown instanceof RangeError ? thrown.message : undefined).toBeUndefined()
    expect(isArchRuleError(thrown) && thrown.violations.length).toBe(MANY)
  })
})
