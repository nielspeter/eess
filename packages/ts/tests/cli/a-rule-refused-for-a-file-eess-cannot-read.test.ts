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
  it('says whose limit it is, and how to keep a function that walks imports from the file', () => {
    const { said, remedy } = refusal(FOLLOWS_AN_IMPORT)
    expect(said).toContain('walk/right could not be judged')
    expect(said).toContain(notViewed())
    expect(remedy).toContain('a limit of eess, not a fault of the rule')
    expect(remedy).toContain('follows only the project and no installed package')
    expect(remedy).toContain('Please report it')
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
    fs.writeFileSync(path.join(dir, 'src/outer.ts'), 'export const outer = (1 +\n')
    // Its project is refused, whatever the rule reads (bug 1163).
    const { said, remedy } = refusal(FOLLOWS_AN_IMPORT)
    expect(said).toContain(`${path.join(dir, 'src/outer.ts')}:2: `)
    expect(remedy).toMatch(/^mend what stands there\./)
    expect(remedy).toContain(`by \`exclude\` in ${path.join(dir, 'tsconfig.json')}`)
  })

  it('says to mend the file, where the parser finds an error and reads on', () => {
    // eess's own rules judge such a file; of one with an error in it it builds no view.
    fs.writeFileSync(path.join(dir, 'src/outer.ts'), 'export const outer = 1\nreturn 1\n')
    const { said, remedy } = refusal(FOLLOWS_AN_IMPORT)
    expect(said).toContain(`${notViewed()}: the file does not parse`)
    expect(remedy).toContain('mend the syntax error in the file named above')
    expect(remedy).not.toContain('a limit of eess')
  })

  it('says to add ts-morph, where the file is handed by the ts-morph that is not there', () => {
    fs.unlinkSync(path.join(dir, 'node_modules/ts-morph'))
    const { said, remedy } = refusal(
      "modules(p).that().satisfy(definePredicate('be a file', () => true))" +
        ".should().notImportFrom('**/nowhere/**').rule({ id: 'every/file' })",
    )
    expect(said).toContain('no ts-morph resolves from')
    expect(remedy).toBe("add `ts-morph` to your project's devDependencies.")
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
