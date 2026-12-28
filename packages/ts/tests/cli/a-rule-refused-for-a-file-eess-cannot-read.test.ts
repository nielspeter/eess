import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 1133: a rule refused for a file eess could not read was reported as misconfigured, with "Fix the
 * call to <rule> in this rule file", which sends a reader to a rule that has no fault. Such a refusal
 * says what is true: eess's own limit, the file, and what can be done meanwhile. A rule refused for
 * its own fault keeps the words that say so. Driven through the BUILT command line.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const NODE_MODULES = path.resolve(import.meta.dirname, '../../../../node_modules')

// A directive in a namespace inside a function: a form the engine's walk refuses by name
// (tests/native-unbuilt-view.test.ts), so eess builds no view of the file.
const UNREAD =
  'export function outer(): void { namespace N { "use strict"; run() } }\nfunction run() {}\n'

const RULES = `
import { definePredicate, modules, project } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
const importsAFile = definePredicate('import a file of the project', (f) =>
  f.getImportDeclarations().some((d) => d.getModuleSpecifierSourceFile() !== undefined))
export default [
  modules(p).that().resideInFile('**/uses.ts').and().satisfy(importsAFile)
    .should().notImportFrom('**/nowhere/**').rule({ id: 'walk/right' }),
  modules(p).that().resideInFile('**/uses.ts')
    .should().notImportFrom(() => '**/nowhere/**').rule({ id: 'glob/wrong' }),
]
`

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
    "import { outer } from './outer'\nexport const own = outer\n",
  )
  fs.writeFileSync(path.join(dir, 'arch.rules.js'), RULES)
  fs.symlinkSync(
    path.resolve(import.meta.dirname, '../..'),
    path.join(dir, 'node_modules/@nielspeter/eess-ts'),
  )
})
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }))

/** The findings of one check, as `--format json` writes them: each one's message and remedy. */
function check(): { status: number | null; findings: { said: string; remedy: string }[] } {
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

describe('a rule refused for a file eess cannot read', () => {
  it("has a remedy that is true: eess's limit, the file, and what to do meanwhile", () => {
    fs.symlinkSync(path.join(NODE_MODULES, 'ts-morph'), path.join(dir, 'node_modules/ts-morph'))
    const { status, findings } = check()
    expect(status).toBe(1)
    const right = findings.find((f) => f.said.includes('walk/right'))
    expect(right?.said).toContain('walk/right could not be judged, so it enforced nothing')
    expect(right?.said).toContain(
      `the native view of ${path.join(dir, 'src/outer.ts')} is not built`,
    )
    expect(right?.said).not.toContain('misconfigured')
    expect(right?.remedy).toContain('a limit of eess, not a fault of the rule')
    expect(right?.remedy).toContain('follows only the project')
    expect(right?.remedy).not.toContain('Fix the call to')
  })

  it('leaves a rule refused for its own fault the words that say so', () => {
    const { status, findings } = check()
    expect(status).toBe(1)
    const wrong = findings.find((f) => f.said.includes('glob/wrong'))
    expect(wrong?.said).toContain('glob/wrong is misconfigured in this rule file')
    expect(wrong?.said).toContain('(value-not-data)')
    expect(wrong?.remedy).toContain('Fix the call to glob/wrong in this rule file.')
  })
})
