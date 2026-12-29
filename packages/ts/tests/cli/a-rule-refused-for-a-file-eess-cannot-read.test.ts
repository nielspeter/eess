import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 1133: a rule refused for a file eess could not read was reported as misconfigured, with "Fix the
 * call to <rule> in this rule file", which sends a reader to a rule that has no fault. Such a refusal
 * says what is true: whose fault it is, the file, and what can be done. A rule refused for its own
 * fault keeps the words that say so. Driven through the BUILT command line.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const NODE_MODULES = path.resolve(import.meta.dirname, '../../../../node_modules')

// A directive in a namespace inside a function: a form the engine's walk refuses by name
// (tests/native-unbuilt-view.test.ts), so eess builds no view of the file.
const UNREAD =
  'export function outer(): void { namespace N { "use strict"; run() } }\n' +
  'function run() {}\nexport class C { m() { run() } }\n'

/** An installed package whose declarations hold the form, and a file of the project that imports it. */
function installUnread(
  text = 'export namespace N { "use strict"; }\nexport declare const outer: 1\n',
): string {
  const at = path.join(dir, 'node_modules/unread')
  fs.mkdirSync(at)
  fs.writeFileSync(
    path.join(at, 'package.json'),
    JSON.stringify({ name: 'unread', version: '1.0.0', types: 'index.d.ts' }),
  )
  fs.writeFileSync(path.join(at, 'index.d.ts'), text)
  fs.writeFileSync(
    path.join(dir, 'src/uses.ts'),
    "import { outer } from 'unread'\nexport const own = outer\n",
  )
  fs.unlinkSync(path.join(dir, 'src/outer.ts'))
  return `the native view of ${path.join(at, 'index.d.ts')} is not built`
}

/** A rule file: `rules`, each a rule in the words of eess-ts. */
const ruleFile = (...rules: string[]): string =>
  "import { calls, classes, definePredicate, modules, project, smells } from '@nielspeter/eess-ts'\n" +
  "const p = project('tsconfig.json')\n" +
  "const importsAFile = definePredicate('import a file of the project', (f) =>\n" +
  '  f.getImportDeclarations().some((d) => d.getModuleSpecifierSourceFile() !== undefined))\n' +
  "const evil = { description: 'evil', syntaxKinds: [80], matches: (n) => n.getText() === 'evil' }\n" +
  `export default [\n${rules.join(',\n')}\n]\n`

const FOLLOWS_AN_IMPORT =
  "modules(p).that().resideInFile('**/uses.ts').and().satisfy(importsAFile)" +
  ".should().notImportFrom('**/nowhere/**').rule({ id: 'walk/right' })"

let dir = ''
/** What the last check wrote on stderr. */
let told = ''
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1133-')))
  fs.mkdirSync(path.join(dir, 'src'))
  fs.mkdirSync(path.join(dir, 'node_modules/@nielspeter'), { recursive: true })
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  fs.writeFileSync(path.join(dir, 'src/outer.ts'), UNREAD)
  fs.writeFileSync(
    path.join(dir, 'src/uses.ts'),
    "import { outer } from './outer'\nexport const own = outer\nown()\n",
  )
  fs.symlinkSync(
    path.resolve(import.meta.dirname, '../..'),
    path.join(dir, 'node_modules/@nielspeter/eess-ts'),
  )
  fs.symlinkSync(path.join(NODE_MODULES, 'ts-morph'), path.join(dir, 'node_modules/ts-morph'))
})
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }))

interface Finding {
  said: string
  remedy: string
}

/** The findings of one check of `rules`, as `--format json` writes them: each one's message and remedy. */
function check(...rules: string[]): { status: number | null; findings: Finding[] } {
  fs.writeFileSync(path.join(dir, 'arch.rules.js'), ruleFile(...rules))
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.js', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
  })
  told = r.stderr
  const report: unknown = JSON.parse(r.stdout)
  const violations =
    typeof report === 'object' && report !== null && 'violations' in report
      ? report.violations
      : undefined
  const text = (v: unknown, key: string): string => {
    const value: unknown = typeof v === 'object' && v !== null ? Reflect.get(v, key) : undefined
    return typeof value === 'string' ? value : ''
  }
  return {
    status: r.status,
    findings: (Array.isArray(violations) ? violations : []).map((v: unknown) => ({
      said: text(v, 'message'),
      remedy: text(v, 'suggestion'),
    })),
  }
}

/** The one finding of a check of `rules`, a refusal that blames no rule. */
function refusal(...rules: string[]): Finding {
  const { status, findings } = check(...rules)
  expect(status).toBe(1)
  expect(findings).toHaveLength(1)
  const { said, remedy } = findings[0] ?? { said: '', remedy: '' }
  expect(said).toContain('could not be judged, so it enforced nothing in this run')
  expect(said).not.toContain('misconfigured')
  expect(remedy).not.toContain('Fix the call to')
  return { said, remedy }
}

const notViewed = (): string => `the native view of ${path.join(dir, 'src/outer.ts')} is not built`

describe('a rule refused for a file eess cannot read', () => {
  it('says whose limit it is, and how to keep a function that walks imports from an installed file', () => {
    const notRead = installUnread()
    const { said, remedy } = refusal(FOLLOWS_AN_IMPORT)
    expect(said).toContain('walk/right could not be judged')
    expect(said).toContain(notRead)
    expect(remedy).toContain('a limit of eess, not a fault of the rule')
    expect(remedy).toContain('follows only the project and no installed package')
    expect(remedy).toContain('Please report it')
  })

  it("judges a function that walks to a file of the project, whose every file is then ts-morph's own", () => {
    expect(check(FOLLOWS_AN_IMPORT)).toEqual({ status: 0, findings: [] })
    const breach = FOLLOWS_AN_IMPORT.replace('**/nowhere/**', '**/outer*')
    expect(check(breach).findings.map((f) => f.said)).toEqual([expect.stringContaining('outer')])
    expect(told).toContain(
      `[eess] eess builds no view of ${path.join(dir, 'src/outer.ts')} (a directive in a module block), ` +
        `so the functions you write yourself over ${path.join(dir, 'tsconfig.json')} are handed ts-morph's own nodes`,
    )
    expect(told).toContain('Nothing need be done')
    expect(told.split('[eess]')).toHaveLength(2)
  })

  it.each([
    ['a call', "calls(p).should().notHaveArgumentContaining(evil).rule({ id: 'own/files' })"],
    ['a class', "classes(p).should().notContain(evil).rule({ id: 'own/files' })"],
  ])('says to leave the file out, where the rule itself selects %s in it', (_, rule) => {
    const { said, remedy } = refusal(rule)
    expect(said).toContain(notViewed())
    expect(remedy).toContain('a limit of eess, not a fault of the rule')
    expect(remedy).toContain('leave the file out of what the rule selects')
    expect(remedy).not.toContain('import')
  })

  it("says the same of eess's own rule over function bodies, which it cannot read either", () => {
    const { said, remedy } = refusal(
      "smells.duplicateBodies(p).minLines(1).rule({ id: 'own/bodies' })",
    )
    expect(said).toContain(`a directive in a module block (${path.join(dir, 'src/outer.ts')}:1)`)
    expect(remedy).toContain('a limit of eess, not a fault of the rule')
    expect(remedy).toContain('leave the file out of what the rule selects')
  })

  it('is judged once the file is left out, as it is told', () => {
    const left =
      "calls(p).that().resideInFile('**/uses.ts').should().notHaveArgumentContaining(evil)"
    expect(check(`${left}.rule({ id: 'own/files' })`)).toEqual({ status: 0, findings: [] })
    fs.writeFileSync(
      path.join(dir, 'src/two.ts'),
      'export function two(): number {\n  return 2\n}\n',
    )
    const bodies = "smells.duplicateBodies(p).minLines(1).ignorePaths('**/outer.ts')"
    expect(check(`${bodies}.rule({ id: 'own/bodies' })`)).toEqual({ status: 0, findings: [] })
  })

  it('says to mend the file, where the file has a syntax error', () => {
    const notRead = installUnread('export const outer = (1 +\n')
    const { said, remedy } = refusal(FOLLOWS_AN_IMPORT)
    expect(said).toContain(`${notRead}: the file does not parse`)
    expect(remedy).toContain('mend the syntax error in the file named above')
    expect(remedy).not.toContain('a limit of eess')
  })

  it.each([
    ['that file', 'modules(p)'],
    ['another file', "modules(p).that().resideInFile('**/uses.ts').and()"],
  ])('says to add ts-morph, where %s is handed by the ts-morph that is not there', (_, from) => {
    fs.unlinkSync(path.join(dir, 'node_modules/ts-morph'))
    const that = from.endsWith('and()') ? from : `${from}.that()`
    const { said, remedy } = refusal(
      `${that}.satisfy(definePredicate('be a file', () => true))` +
        ".should().notImportFrom('**/nowhere/**').rule({ id: 'every/file' })",
    )
    expect(said).toContain('no ts-morph resolves from')
    expect(remedy).toBe("add `ts-morph` to your project's devDependencies.")
    expect(told).not.toContain("ts-morph's own nodes")
  })

  it('lists the files by their paths with no ts-morph, and refuses to read one', () => {
    fs.unlinkSync(path.join(dir, 'node_modules/ts-morph'))
    const listing = (read: string): string =>
      `modules(p).that().resideInFile(p.getSourceFiles().map((f) => ${read})[1])` +
      ".should().notImportFrom('**/nowhere/**').rule({ id: 'by/path' })"
    expect(check(listing('f.getFilePath()'))).toEqual({ status: 0, findings: [] })
    expect(check(listing('f.getFullText()')).status).toBe(1)
  })

  it('leaves a rule refused for its own fault the words that say so', () => {
    const { status, findings } = check(
      "modules(p).should().notImportFrom(() => '**/nowhere/**').rule({ id: 'glob/wrong' })",
    )
    expect(status).toBe(1)
    expect(findings[0]?.said).toContain('glob/wrong is misconfigured in this rule file')
    expect(findings[0]?.said).toContain('(value-not-data)')
    expect(findings[0]?.remedy).toContain('Fix the call to glob/wrong in this rule file.')
  })
})
