import { afterEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * ADR-028 clauses 6 and 7 through the BUILT `eess-mermaid check` (bug 1124): this run reports each
 * rule as it comes, so what one of them says of its list waits for the run's end, which alone knows
 * what every rule of the id used.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const SAID = 'This exclusion excludes nothing: '

const created: string[] = []

afterEach(() => {
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** `check` over these rule files, each an array of rules over the classes `Mail` and `Order`, of which neither has a base. */
function check(files: Readonly<Record<string, string>>, format = 'terminal') {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-mermaid-excludes-')))
  created.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), '{"type":"module"}')
  for (const [name, rules] of Object.entries(files)) {
    fs.writeFileSync(
      path.join(dir, name),
      "import { classes, diagram } from '@nielspeter/eess-mermaid'\n" +
        "const d = diagram('classDiagram\\nclass Mail\\nclass Order')\n" +
        'const over = (name: RegExp, ...list: string[]) =>\n' +
        "  classes(d).that().haveNameMatching(name).should().extend('Base').excluding(...list)" +
        ".expectAllExcluded().rule({ id: 'shop/base' })\n" +
        `export default [${rules}]\n`,
    )
  }
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-mermaid'))
  const args = [BIN, 'check', ...Object.keys(files), '--format', format]
  const r = spawnSync(process.execPath, args, { cwd: dir, encoding: 'utf8' })
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

/** The entries said to exclude nothing, in order. */
const said = (out: string) =>
  [...out.matchAll(/^ {2}This exclusion excludes nothing: (\S+)/gm)].map((m) => m[1])

describe('eess-mermaid check: an entry of .excluding() that matches no finding (bug 1124)', () => {
  it('is an error at the end of the run, by the rule file, and its rule is counted as failing', () => {
    const r = check({ 'a.rules.ts': "over(/^Mail/, 'Mail', 'Gone')" })
    expect(said(r.out)).toEqual(["'Gone'"])
    expect(r.out).toContain('a.rules.ts:1')
    expect(r.out).toContain('1 of 1 rule across 1 file failing')
    expect(r.status).toBe(1)
  })

  it('one that another rule of its id uses is in use, whichever is judged first', () => {
    const list = "'Mail', 'Order'"
    const halves = [`over(/^Mail/, ${list})`, `over(/^Order/, ${list})`]
    for (const rules of [halves, [...halves].reverse()]) {
      const r = check({ 'a.rules.ts': rules.join(', ') })
      expect(r.out).not.toContain(SAID)
      expect(r.out).toContain('2 rules across 1 file · 0 failing')
      expect(r.status).toBe(0)
    }
  })

  it('beside a finding of its rule, which is reported as it comes, the rule fails once', () => {
    const r = check({ 'a.rules.ts': "over(/^Mail/, 'Gone'), over(/^Order/, 'Order')" })
    expect(r.out.indexOf('Mail does not extend')).toBeLessThan(r.out.indexOf(SAID))
    expect(said(r.out)).toEqual(["'Gone'"])
    expect(r.out).toContain('1 of 2 rules across 1 file failing')
  })

  it('none is said beside a rule file that gave no rules, whose ids are not known', () => {
    const r = check({ 'a.rules.ts': "over(/^Mail/, 'Mail', 'Order')", 'b.rules.ts': '' })
    expect(r.out).not.toContain(SAID)
    expect(r.out).toContain('contributed no rules')
    expect(r.status).toBe(1)
  })

  it('as JSON it is an error of the last document', () => {
    const r = check({ 'a.rules.ts': "over(/^Mail/, 'Mail', 'Gone')" }, 'json')
    expect(r.status).toBe(1)
    const report: unknown = JSON.parse(r.out)
    expect(report).toMatchObject({
      summary: { errors: 1 },
      violations: [{ element: "'Gone'", kind: 'configuration', severity: 'error' }],
    })
  })
})
