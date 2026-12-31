import { afterEach, describe, expect, it } from 'vitest'
import { spawn, spawnSync } from 'node:child_process'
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

/** A folder with these files, in which `@nielspeter/eess-mermaid` is this package. */
function folder(files: Readonly<Record<string, string>>): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-mermaid-excludes-')))
  created.push(dir)
  for (const [name, text] of Object.entries({ 'package.json': '{"type":"module"}', ...files })) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    fs.writeFileSync(path.join(dir, name), text)
  }
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-mermaid'))
  return dir
}

/** `check` over these rule files, each an array of rules over the classes `Mail` and `Order`, of which neither has a base. */
function check(files: Readonly<Record<string, string>>, format = 'terminal') {
  const dir = folder(
    Object.fromEntries(
      Object.entries(files).map(([name, rules]) => [
        name,
        "import { classes, diagram } from '@nielspeter/eess-mermaid'\n" +
          "const d = diagram('classDiagram\\nclass Mail\\nclass Order')\n" +
          'const over = (name: RegExp, ...list: string[]) =>\n' +
          "  classes(d).that().haveNameMatching(name).should().extend('Base').excluding(...list)" +
          ".expectAllExcluded().rule({ id: 'shop/base' })\n" +
          `export default [${rules}]\n`,
      ]),
    ),
  )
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

/**
 * A watch: the runs of one process. `edit` writes the diagram again and again until its run has been
 * said, for the watch begins a moment after it says so; what is waited for is the run's summary line.
 */
async function watched(dir: string, edit: () => void): Promise<string[]> {
  const args = [BIN, 'check', '--watch', 'a.rules.ts', '--format', 'terminal']
  const child = spawn(process.execPath, args, { cwd: dir })
  let out = ''
  child.stdout.on('data', (chunk) => (out += String(chunk)))
  child.stderr.on('data', (chunk) => (out += String(chunk)))
  /** Each run's output, up to its summary line. */
  const runs = () => [...out.matchAll(/[\s\S]*?^[✓✗] eess-mermaid — .*$/gm)].map((m) => m[0])
  const until = async (count: number, again: () => void) => {
    for (let tries = 0; tries < 20 && runs().length < count; tries++) {
      again()
      await new Promise((resolve) => setTimeout(resolve, 1000))
    }
  }
  try {
    await until(1, () => undefined)
    await until(2, edit)
    return runs()
  } finally {
    child.kill()
  }
}

describe('eess-mermaid check --watch: each run is a run of its own (ADR-028 clause 7)', () => {
  it('an entry that is spent once the diagram is mended is an error of the run that sees it', async () => {
    const dir = folder({
      'src/shop.mmd': 'classDiagram\nclass Mail\n',
      'a.rules.ts':
        "import { readFileSync } from 'node:fs'\n" +
        "import { classes, diagram } from '@nielspeter/eess-mermaid'\n" +
        'export default [\n' +
        "  classes(diagram(readFileSync('src/shop.mmd', 'utf8'))).that().haveNameMatching(/^Mail/)" +
        ".should().extend('Base').excluding('Mail').expectAllExcluded().rule({ id: 'shop/base' }),\n" +
        ']\n',
    })
    const mended = 'classDiagram\nclass Base\nclass Mail\nBase <|-- Mail\n'
    const [first, second] = await watched(dir, () => {
      fs.writeFileSync(path.join(dir, 'src/shop.mmd'), mended)
    })
    expect(first).toContain('1 rule across 1 file · 0 failing')
    // As a `check` begun now says it.
    expect(said(second ?? '')).toEqual(["'Mail'"])
    expect(second).toContain('1 of 1 rule across 1 file failing')
  }, 60_000)
})
