/**
 * What a run of the BUILT `eess-mermaid check` says at its end of how many classes of the diagram each rule looked at (plan
 * 1285). Its reports are of one rule each, as they come, so the lines for a person stand after the summary, and a document in
 * JSON holds its own rule's entry.
 */
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

const BIN = resolve(import.meta.dirname, '../../dist/cli/bin.js')
let dir: string

beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-mermaid-1285-'))
  writeFileSync(join(dir, 'package.json'), '{ "name": "demo", "type": "module" }')
  writeFileSync(
    join(dir, 'a.mmd'),
    'classDiagram\n  class Store\n  class Cache\n  class Queue\n  <<abstract>> Queue\n',
  )
  mkdirSync(join(dir, 'node_modules/@nielspeter'), { recursive: true })
  symlinkSync(
    resolve(import.meta.dirname, '../..'),
    join(dir, 'node_modules/@nielspeter/eess-mermaid'),
  )
})
afterAll(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** The run over `rules`, each written after `classes(d)`. */
function check(
  rules: readonly string[],
  format: string,
): { out: string; err: string; status: number | null } {
  writeFileSync(
    join(dir, 'mermaid.rules.ts'),
    `import { diagram, classes, collectResult } from '@nielspeter/eess-mermaid'
const d = diagram('a.mmd')
export default [${rules.map((rule) => (rule.startsWith('{') ? rule : `classes(d)${rule}`)).join(', ')}]
`,
  )
  const ran = spawnSync(process.execPath, [BIN, 'check', 'mermaid.rules.ts', '--format', format], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  return { out: ran.stdout, err: ran.stderr, status: ran.status }
}

const abstract = `.that().haveNameEndingWith('Queue').should().haveStereotype('abstract').rule({ id: 'd/abstract' })`
const every = (condition: string): string => `.should().${condition}.rule({ id: 'd/every' })`

describe('a run of eess-mermaid says how much each rule looked at', () => {
  it('after its summary line, on the terminal', () => {
    const ran = check([abstract, every("notExtendStereotype('x')")], 'terminal')
    expect(ran.status, ran.err).toBe(0)
    expect(ran.err).toMatch(
      /✓ eess-mermaid — 2 rules across 1 file · 0 failing \(.*\)\n {2}what each rule looked at:\n {4}1 of 3 diagram classes: `d\/abstract`\n {4}all 3 diagram classes: `d\/every`\n$/,
    )
    expect(ran.out).toBe('')
  })

  it("in GitHub's log", () => {
    const ran = check([abstract], 'github')
    expect(ran.status, ran.err).toBe(0)
    expect(ran.out).toBe('  `d/abstract` looked at 1 of 3 diagram classes\n')
  })

  it('and a rule that does not say it is counted', () => {
    const own = '{ violations: () => collectResult([], { examined: 1 }) }'
    expect(check([abstract, own], 'terminal').err).toContain(
      '  `d/abstract` looked at 1 of 3 diagram classes (1 other rule does not say)\n',
    )
  })

  it('in JSON a failing rule has its entry in its own document, and a passing one writes none', () => {
    const ran = check([abstract, every("haveStereotype('abstract')")], 'json')
    expect(ran.status).toBe(1)
    const document: unknown = JSON.parse(ran.out)
    expect(document).toMatchObject({
      rules: [{ ruleId: 'd/every', examined: 3, of: 3, unit: 'diagram classes' }],
    })
    expect(check([abstract], 'json')).toMatchObject({ out: '', status: 0 })
  })
})
