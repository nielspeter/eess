// The prototype seam's `violationOf` (finding 4326): an eess-md finding has exactly the keys the
// engine's answer has, so a key its constructor never writes stays out; an answer that names its
// keys (`keys`, findings 4496 and 4501) is written with exactly those, in that order; an answer
// without them keeps step 6's form.
import { describe, expect, it } from 'vitest'
import { violationOf } from '../src/native-seam.js'

describe('violationOf', () => {
  it('writes an eess-md key exactly when the answer has it, null as undefined', () => {
    const unread = violationOf(
      {
        rule: 'md/undeclared-box-mark',
        ruleId: 'md/undeclared-box-mark',
        element: 'e',
        file: '/f.md',
        line: 3,
        message: 'm',
        suggestion: 's',
        severity: null,
        bypassFilters: true,
      },
      true,
    )
    expect(Object.keys(unread)).toEqual([
      'rule',
      'ruleId',
      'element',
      'file',
      'line',
      'message',
      'suggestion',
      'bypassFilters',
    ])
    const made = violationOf(
      {
        rule: 'r',
        ruleId: null,
        element: 'e',
        file: 'f',
        line: 1,
        message: 'm',
        because: null,
        suggestion: null,
        docs: null,
        fix: null,
        codeFrame: 'c',
      },
      true,
    )
    expect(Object.keys(made)).toEqual([
      'rule',
      'ruleId',
      'element',
      'file',
      'line',
      'message',
      'because',
      'suggestion',
      'docs',
      'fix',
      'codeFrame',
    ])
    expect(made.docs).toBeUndefined()
  })
  it('writes exactly the keys an answer names, in that order, null as undefined (findings 4496, 4501)', () => {
    // eess-ts's `createCallViolation` with the identity spread on, then the stamp and the severity.
    const v = violationOf({
      rule: 'r',
      element: 'e',
      file: 'f',
      line: 1,
      message: 'm',
      because: null,
      identity: 'i',
      ruleId: 'x/y',
      suggestion: null,
      docs: null,
      severity: 'error',
      keys: [
        'rule',
        'element',
        'file',
        'line',
        'message',
        'because',
        'identity',
        'ruleId',
        'suggestion',
        'docs',
        'severity',
      ],
    })
    expect(Object.keys(v)).toEqual([
      'rule',
      'element',
      'file',
      'line',
      'message',
      'because',
      'identity',
      'ruleId',
      'suggestion',
      'docs',
      'severity',
    ])
    expect(v.because).toBeUndefined()
    // An adopter's condition's finding through eess-md's callback: its own keys and no others.
    const own = violationOf(
      {
        rule: 'r',
        ruleId: 'x/t',
        element: 'e',
        file: 'f',
        line: 1,
        message: 'm',
        keys: ['rule', 'ruleId', 'element', 'file', 'line', 'message'],
        bypassFilters: false,
      },
      true,
    )
    expect(Object.keys(own)).toEqual(['rule', 'ruleId', 'element', 'file', 'line', 'message'])
  })
  it("keeps an eess-ts finding's five optional keys, as step 6 built them", () => {
    const v = violationOf({
      rule: 'r',
      element: 'e',
      file: 'f',
      line: 1,
      message: 'm',
      severity: 'warn',
    })
    expect(Object.keys(v)).toEqual([
      'rule',
      'ruleId',
      'element',
      'file',
      'line',
      'message',
      'because',
      'suggestion',
      'docs',
      'codeFrame',
      'severity',
    ])
  })
})
