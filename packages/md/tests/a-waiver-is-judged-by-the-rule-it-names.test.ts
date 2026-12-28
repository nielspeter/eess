import { describe, expect, it, vi } from 'vitest'
import path from 'node:path'
import { ArchRuleError } from '@nielspeter/eess'
import { corpus, docs, pointers, predicateHaveField, type ArchViolation } from '../src/index.js'
import { tree } from './helpers/tree.js'

// Bugs 0815 and 0817 through eess-md's `.check()`, which reaches the kernel's waiver filters.

/** What `.check()` threw (none: `[]`), and what it wrote to stderr. */
function checked(run: () => void): { found: ArchViolation[]; stderr: string } {
  const lines: string[] = []
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    lines.push(String(chunk))
    return true
  })
  try {
    run()
    return { found: [], stderr: lines.join('') }
  } catch (err) {
    if (!(err instanceof ArchRuleError)) throw err
    return { found: err.violations, stderr: lines.join('') }
  } finally {
    spy.mockRestore()
  }
}

describe('a reasonless waiver is a finding of the rule it names (bug 0815)', () => {
  it("a reasonless waiver of another rule is no finding of this rule's", () => {
    const cwd = tree({
      'docs/a.md': '# A\n\n<!-- eess-exclude demo/other -->\nSee `src/missing.ts:1`.\n',
    })
    const { found } = checked(() => {
      pointers(corpus({ cwd, roots: ['docs/**'] }))
        .that()
        .areLive()
        .should()
        .resolve()
        .rule({ id: 'demo/pointers' })
        .check()
    })
    // The rule's own finding on line 4, and none on the waiver's line naming this rule.
    expect(found.map((v) => v.line)).toEqual([4])
    expect(found.some((v) => (v.suggestion ?? '').includes('eess-exclude demo/pointers'))).toBe(
      false,
    )
  })
})

describe('a waiver over a finding no waiver may suppress is refused, not stale (bug 0817)', () => {
  it('a waiver over a cause is said to be refused, and is not called stale', () => {
    const cwd = tree({
      'bugs/conflict.md':
        '# C\n\n<!-- eess-exclude demo/closed: the record is moved by hand -->\n**Status:** done\n**Status:** open\n',
    })
    const done = predicateHaveField({ label: 'Status', forms: ['bold'], oneOf: /^done$/ })
    const { found, stderr } = checked(() => {
      docs(corpus({ cwd, roots: ['**/*.md'] }))
        .that()
        .satisfy(done)
        .should()
        .notExist()
        .rule({ id: 'demo/closed' })
        .check()
    })
    // The cause still fails the rule (ADR-021): no waiver suppresses it. And it is the only
    // finding: the waiver is refused, not one that waives nothing (ADR-028 clause 5).
    expect(found.map((v) => `${String(v.line)} ${v.message}`)).toEqual([
      "4 Status is given twice (line 4 'done', line 5 'open'); keep one",
    ])
    expect(stderr).toContain(
      `Exclusion comment for 'demo/closed' at ${path.join(cwd, 'bugs/conflict.md')}:3 covers a finding no waiver can suppress`,
    )
  })
})
