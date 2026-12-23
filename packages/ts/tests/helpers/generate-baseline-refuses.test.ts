import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {
  call,
  classes,
  collectViolations,
  functions,
  generateBaseline,
  project,
} from '../../src/index.js'

/**
 * Bug 0638: `generateBaseline` left out every configuration finding (a rule that could not judge)
 * and returned as if the rules had passed, so a script that writes a baseline with it reported
 * success over a rule that enforces nothing. It is the route `docs/core-concepts.md` shows beside
 * the command; the command always listed such findings and exited 1.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')

let dir = ''
let printed: string[] = []

/** The folder's project: one function that calls `eval`, and no class. */
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0638-')))
  fs.writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(
    path.join(dir, 'src/a.ts'),
    'export function run(s: string): unknown {\n  return eval(s)\n}\n',
  )
  printed = []
  vi.spyOn(process.stderr, 'write').mockImplementation((chunk) => {
    printed.push(String(chunk))
    return true
  })
})

afterEach(() => {
  vi.restoreAllMocks()
  fs.rmSync(dir, { recursive: true, force: true })
})

/** A rule with one violation, and one that examines nothing: no class extends `Base`. */
function rules() {
  const p = project(path.join(dir, 'tsconfig.json'))
  return {
    violated: functions(p).should().notContain(call('eval')).rule({ id: 'demo/no-eval' }),
    dead: classes(p)
      .that()
      .extend('Base')
      .should()
      .notContain(call('eval'))
      .rule({ id: 'demo/dead' }),
  }
}

const entries = (file: string): unknown => JSON.parse(fs.readFileSync(file, 'utf-8'))

describe('generateBaseline over a rule that could not judge (bug 0638)', () => {
  it('writes what can be accepted, prints the configuration finding, and returns it', () => {
    const { violated, dead } = rules()
    const out = path.join(dir, 'baseline.json')
    const found = collectViolations(violated, dead)
    const delta = generateBaseline(found, out)
    expect(delta).toMatchObject({ after: 1, added: 1 })
    // The caller's own finding, not a copy.
    expect(delta.refused).toHaveLength(1)
    expect(delta.refused?.[0]).toBe(found.find((v) => v.ruleId === 'demo/dead'))
    expect(printed.join('')).toMatch(/^not baselined, .*\[demo\/dead\]: .*examined 0 subjects/)
    expect(printed.join('')).toContain('Fix: ')
    expect(entries(out)).toMatchObject({ count: 1 })
  })

  it('names nothing refused and prints nothing where every finding can be accepted', () => {
    const delta = generateBaseline(
      collectViolations(rules().violated),
      path.join(dir, 'baseline.json'),
    )
    expect(delta).toMatchObject({ added: 1 })
    expect('refused' in delta).toBe(false)
    expect(printed).toEqual([])
  })
})

describe('eess-ts baseline over a rule that could not judge', () => {
  it('lists it once, writes the rest, and exits 1', () => {
    fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ type: 'module' }))
    fs.writeFileSync(
      path.join(dir, 'arch.rules.ts'),
      "import { project, classes, functions, call } from '@nielspeter/eess-ts'\n\n" +
        "const p = project('tsconfig.json')\n\n" +
        'export default [\n' +
        "  functions(p).should().notContain(call('eval')),\n" +
        "  classes(p).that().extend('Base').should().notContain(call('eval')),\n" +
        ']\n',
    )
    const scope = path.join(dir, 'node_modules/@nielspeter')
    fs.mkdirSync(scope, { recursive: true })
    fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
    const r = spawnSync(
      process.execPath,
      [BIN, 'baseline', 'arch.rules.ts', '--output', 'b.json'],
      {
        cwd: dir,
        encoding: 'utf8',
      },
    )
    expect(`${r.stdout}${r.stderr}`.split('examined 0 subjects')).toHaveLength(2)
    expect(r.stdout).toContain('1 finding(s) could NOT be baselined')
    expect(entries(path.join(dir, 'b.json'))).toMatchObject({ count: 1 })
    expect(r.status).toBe(1)
  })
})
