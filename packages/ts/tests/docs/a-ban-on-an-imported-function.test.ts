/**
 * The table of docs/body-analysis.md, "Ban a Function That Is Imported": each row is run, by each matcher that
 * heads a column, and says what the page says of it. The rows that a matcher passes over are run as well, so the
 * page goes red on the day one is found.
 */
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { SyntaxKind } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { call, functions, modules, project } from '../../src/index.js'
import type { ArchProject, ExpressionMatcher } from '../../src/index.js'
import { repoRoot } from '../roots.js'

const named = (name: string): ExpressionMatcher => ({
  description: `the name '${name}'`,
  syntaxKinds: [SyntaxKind.Identifier, SyntaxKind.StringLiteral],
  matches: (node) => node.getText().replace(/^['"]|['"]$/g, '') === name,
})

const page = readFileSync(join(repoRoot, 'docs/body-analysis.md'), 'utf8')
const section = page.split('### Ban a Function That Is Imported\n')[1]?.split('\n### ')[0] ?? ''
/** The cells of each row of the section's one table, its heading first. */
const table = section
  .split('\n')
  .filter((line) => line.startsWith('|') && !/^\|[\s|-]+$/.test(line))
  .map((line) =>
    line
      .split('|')
      .slice(1, -1)
      .map((cell) => cell.trim().replace(/^`([^`]*)`$/, '$1')),
  )
const [heading = [], ...rows] = table

const COLUMNS: Record<string, (p: ArchProject) => { violations(): { file: string }[] }> = {
  "call('exec')": (p) => modules(p).should().notContain(call('exec')),
  'call(/\\bexec$/)': (p) =>
    modules(p)
      .should()
      .notContain(call(/\bexec$/)),
  "named('exec')": (p) => modules(p).should().notContain(named('exec')),
  'with `importFrom`': (p) =>
    modules(p).that().importFrom('node:child_process').should().notContain(named('exec')),
}

let dir = ''
let p: ArchProject
/** The file of a row: `./shell.js` of one row is the file of the row above it, which hands the function on. */
const fileOf = (at: number): string =>
  rows[at + 1]?.[0]?.includes("'./shell.js'") === true ? 'shell.ts' : `row-${String(at)}.ts`
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-page-'))
  mkdirSync(join(dir, 'src'))
  const compilerOptions = { module: 'nodenext', target: 'es2022', types: [] }
  writeFileSync(join(dir, 'package.json'), '{ "type": "module" }')
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ compilerOptions, include: ['src'] }))
  rows.forEach(([code = ''], at) => writeFileSync(join(dir, 'src', fileOf(at)), `${code}\n`))
  p = project(join(dir, 'tsconfig.json'))
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

const found = (rule: { violations(): { file: string }[] }, at: number): string =>
  rule.violations().some((v) => v.file.endsWith(`/src/${fileOf(at)}`)) ? 'finds' : 'passes'

describe('docs/body-analysis.md: a ban on a function that is imported', () => {
  it('has the table, and a column for each matcher that is run', () => {
    expect(heading.slice(1)).toEqual(Object.keys(COLUMNS))
    expect(rows.length).toBeGreaterThan(9)
    expect(rows.map((_, at) => fileOf(at))).toContain('shell.ts')
  })

  it.each(rows.map((row, at) => ({ at, code: row[0] ?? '', says: row.slice(1) })))(
    '$code',
    ({ at, says }) => {
      expect(Object.values(COLUMNS).map((rule) => found(rule(p), at))).toEqual(says)
    },
  )

  it('gives the matcher that is run here', () => {
    const own = readFileSync(import.meta.filename, 'utf8')
    const matcher = /^const named = [^]*?^\}\)$/m.exec(own)?.[0] ?? 'none'
    expect(section).toContain(matcher)
  })

  it("is refused over functions(), which a matcher of one's own is no part of", () => {
    expect(() => functions(p).should().notContain(named('exec')).violations()).toThrow('declined')
  })

  it('fails where no file imports the module, until that is declared, and again when one does', () => {
    const says = (module: string, declared: boolean): string => {
      const rule = modules(p).that().importFrom(module).should().notContain(named('Script'))
      return (declared ? rule.expectEmpty() : rule)
        .violations()
        .map((v) => v.message)
        .join('\n')
    }
    expect(says('node:vm', false)).toContain('examined 0 subjects')
    expect(says('node:vm', true)).toBe('')
    expect(says('node:child_process', false)).toBe('')
    expect(says('node:child_process', true)).not.toBe('')
  })

  it('and call() does not see the function through its module', () => {
    writeFileSync(join(dir, 'src/read.ts'), "import fs from 'node:fs'; fs.readFileSync('a')\n")
    const q = project(join(dir, 'tsconfig.json'))
    const files = (m: ExpressionMatcher) =>
      modules(q).that().resideInFile('**/read.ts').should().notContain(m).violations().length
    expect(files(call('readFileSync'))).toBe(0)
    expect(files(named('readFileSync'))).toBe(1)
  })
})
