import { describe, expect, it, vi } from 'vitest'
import { ArchRuleError } from '@nielspeter/eess'
import { corpus, pointers, type ArchViolation } from '../src/index.js'
import { tree } from './helpers/tree.js'

// Bug 0815 through eess-md's `.check()`, which reaches the kernel's waiver filters.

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
