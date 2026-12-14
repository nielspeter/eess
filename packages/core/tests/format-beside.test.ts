// Bug 0710: a formatter's report is handed beside the engine's answer line, named by its length in
// UTF-16 code units. A report holding astral characters (two units each) and a line break is read
// back whole: the texts are eess 1.0.1's, which escaped the report into the line.
import { describe, expect, it } from 'vitest'
import { formatViolationsGitHub, formatViolationsPlain } from '../src/index.js'
import type { ArchViolation } from '../src/index.js'

const found: ArchViolation[] = [
  { rule: 'r', element: 'e😀', file: 'src/a.ts', line: 2, message: 'a 😀 message\nover two lines' },
  { rule: 'r', element: 'é', file: 'src/b.ts', line: 3, message: 'plain' },
]

describe("a formatter's report handed beside the answer (bug 0710)", () => {
  it('reads a report with astral characters back whole', () => {
    expect(formatViolationsPlain(found)).toBe(
      'Architecture violations (2 found)\n\n  [1/2] e😀: a 😀 message\nover two lines (src/a.ts:2)\n\n  [2/2] é: plain (src/b.ts:3)',
    )
    expect(formatViolationsPlain(found, 'why 😀')).toBe(
      'Architecture violations (2 found)\nReason: why 😀\n\n  [1/2] e😀: a 😀 message\nover two lines (src/a.ts:2)\n\n  [2/2] é: plain (src/b.ts:3)',
    )
  })

  it('reads a GitHub report back whole, to its last character', () => {
    expect(formatViolationsGitHub(found)).toBe(
      '::error file=src/a.ts,line=2,title=Architecture Violation%3A r::a 😀 message%0Aover two lines\n::error file=src/b.ts,line=3,title=Architecture Violation%3A r::plain',
    )
  })
})
