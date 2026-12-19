import { describe, it, expect, afterEach, vi } from 'vitest'
import path from 'node:path'
import fs from 'node:fs'
import os from 'node:os'
import { ArchRuleError, type ArchViolation } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import { project, functions, call } from '../../src/index.js'

/**
 * A defect of the kernel's waiver filters, through eess-ts's `.check()`.
 *
 * Bug 0815: a waiver with no reason that names rule A failed every other rule with a finding in
 * its file, under that rule's id, and its Fix told the author to write `// eess-exclude <B>: <why>`.
 * Followed as written (ADR-009 rule 2), that turned the waiver of A into a waiver of B, which then
 * excused B's real finding: the build went green. A reasonless waiver is a finding of the rule it
 * names, and of no other.
 */

const created: string[] = []

afterEach(() => {
  resetCommentSuppression()
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

const OTHER = 'demo/no-other-call'
const RULE = 'demo/no-forbidden-call'

/** A project of one file, `a.ts`, whose line 1 is `first` and whose line 2 calls both functions. */
function build(first: string): { tsconfig: string; file: string } {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-waiver-names-')))
  created.push(dir)
  const file = path.join(dir, 'a.ts')
  fs.writeFileSync(
    file,
    `${first}\nexport function f(): void { forbiddenFn(); otherFn() }\n` +
      'declare function forbiddenFn(): void\ndeclare function otherFn(): void\n',
  )
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['*.ts'] }),
  )
  return { tsconfig: path.join(dir, 'tsconfig.json'), file }
}

/** A rule that bans calls to `name`, by id. */
function bans(tsconfig: string, name: string, id: string) {
  return functions(project(tsconfig))
    .that()
    .haveNameMatching(/^f$/)
    .should()
    .notContain(call(name))
    .rule({ id })
}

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
    const { tsconfig } = build(`// eess-exclude ${OTHER}`)
    const { found } = checked(() => {
      bans(tsconfig, 'forbiddenFn', RULE).check()
    })
    // This rule's own finding on line 2, and nothing on the waiver's line.
    expect(found.map((v) => v.line)).toEqual([2])
    expect(found.some((v) => /states no reason/.test(v.message))).toBe(false)
    expect(found.some((v) => (v.suggestion ?? '').includes(`eess-exclude ${RULE}`))).toBe(false)
  })

  it('the rule the waiver names reports it, with a Fix in its own id that clears it when followed', () => {
    const { tsconfig, file } = build(`// eess-exclude ${OTHER}`)
    const { found } = checked(() => {
      bans(tsconfig, 'otherFn', OTHER).check()
    })
    const reasonless = found.filter((v) => /states no reason/.test(v.message))
    expect(reasonless.map((v) => `${v.ruleId ?? ''} ${String(v.line)}`)).toEqual([`${OTHER} 1`])
    expect(reasonless[0]?.suggestion).toContain(`Add a reason: // eess-exclude ${OTHER}: <why>`)
    // The remedy, followed as written (ADR-009 rule 2): the named rule passes, and the other rule
    // still fails with its own finding.
    fs.writeFileSync(
      file,
      fs
        .readFileSync(file, 'utf8')
        .replace(`// eess-exclude ${OTHER}`, `// eess-exclude ${OTHER}: a test`),
    )
    expect(checked(() => bans(tsconfig, 'otherFn', OTHER).check()).found).toEqual([])
    expect(
      checked(() => bans(tsconfig, 'forbiddenFn', RULE).check()).found.map((v) => v.line),
    ).toEqual([2])
  })
})
