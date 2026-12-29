import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {
  call,
  checkAll,
  collectViolations,
  functions,
  generateBaseline,
  isArchConfigError,
  project,
  workspace,
} from '../../src/index.js'
import { recommended } from '../../src/presets/index.js'

/**
 * Bug 0910: a source file the project holds and eess-ts could not read was read as a file with no
 * code, so every rule passed over it, exit 0. The project is refused instead: by the file, what the
 * system says, and a remedy that fits. The commands are driven through the BUILT CLI, and the calls a
 * script makes through the public entry point.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const CALLS_EVAL = 'export function run(s: string): unknown {\n  return eval(s)\n}\n'
const RULES =
  "import { project, functions, call } from '@nielspeter/eess-ts'\n\n" +
  "const p = project('tsconfig.json')\n\n" +
  "export default [functions(p).should().notContain(call('eval')).rule({ id: 'demo/no-eval' })]\n"

let dir = ''
const at = (file: string): string => path.join(dir, file)

/** A project whose one readable file breaks no rule. */
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0910-')))
  fs.mkdirSync(at('src'))
  fs.writeFileSync(at('package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(at('tsconfig.json'), JSON.stringify({ include: ['src'] }))
  fs.writeFileSync(at('src/good.ts'), 'export function good(): number {\n  return 1\n}\n')
  fs.writeFileSync(at('arch.rules.ts'), RULES)
  fs.mkdirSync(at('node_modules/@nielspeter'), { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), at('node_modules/@nielspeter/eess-ts'))
})

afterEach(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

function eessTs(...args: string[]): { status: number | null; stdout: string; out: string } {
  const r = spawnSync(process.execPath, [BIN, ...args], { cwd: dir, encoding: 'utf8' })
  return { status: r.status, stdout: r.stdout, out: `${r.stdout}${r.stderr}` }
}

/** `src/locked.ts`, which calls `eval` and which this user may not read. */
function lockOne(): string {
  fs.writeFileSync(at('src/locked.ts'), CALLS_EVAL)
  fs.chmodSync(at('src/locked.ts'), 0o000)
  return at('src/locked.ts')
}

/** What every refusal here is named by, and what it leaves out: another engine would read no more. */
function namesItsReason(said: string, where?: string): void {
  expect(said, where).toContain('(source-file-not-read): ')
  expect(said, where).not.toContain('rule-kind-not-ported')
  expect(said, where).not.toContain('JavaScript engine')
}

/** Root reads a file whatever its mode, so there is no file it may not read to test with. */
const ROOT = process.getuid?.() === 0

it.skipIf(process.env['CI'] === undefined)('is run in CI by a user permissions bind', () => {
  expect(ROOT, 'as root the tests below are skipped, so nothing would hold bug 0910').toBe(false)
})

describe.skipIf(ROOT)('a source file this user may not read (skipped for root)', () => {
  const reason = (file: string): string => `EACCES: permission denied, open '${file}'`

  it('fails the check and names the file, the reason and what to do', () => {
    const file = lockOne()
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.status).toBe(1)
    expect(r.out).toContain(reason(file))
    expect(r.out.replace(/\s+/g, ' ')).toContain(
      'Fix: give the user who runs eess-ts permission to read the file',
    )
    namesItsReason(r.out)
    // The rule file is not at fault, and an edit to it cures nothing.
    expect(r.out).not.toContain('misconfigured')
    expect(r.out).not.toContain('Fix the call to')
  })

  it('fails in the other formats too', () => {
    const file = lockOne()
    const json = eessTs('check', 'arch.rules.ts', '--format', 'json')
    expect(json.status).toBe(1)
    const said: unknown = JSON.parse(json.stdout)
    expect(said).toMatchObject({
      summary: { errors: 1 },
      violations: [{ kind: 'configuration', element: 'demo/no-eval' }],
    })
    expect(json.stdout).toContain(reason(file))
    expect(json.stdout).toMatch(/"suggestion":\s*"give the user who runs eess-ts permission/)
    const github = eessTs('check', 'arch.rules.ts', '--format', 'github')
    expect(github.status).toBe(1)
    expect(github.stdout).toMatch(/^::error /)
    expect(github.stdout).toContain(reason(file))
  })

  it('is reported by doctor', () => {
    const file = lockOne()
    const r = eessTs('doctor', 'arch.rules.ts')
    expect(r.status).toBe(1)
    expect(r.out).toContain(reason(file))
    namesItsReason(r.out)
  })

  it('is kept by --changed, though the file is not one of the changed ones', () => {
    const git = (...args: string[]): void => {
      const env = Object.fromEntries(
        Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')),
      )
      const who = ['-c', 'user.name=eess-test', '-c', 'user.email=eess-test@example.invalid']
      const quiet = ['-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null']
      execFileSync('git', [...who, ...quiet, ...args], { cwd: dir, stdio: 'pipe', env })
    }
    fs.writeFileSync(at('.gitignore'), 'node_modules\n')
    fs.writeFileSync(at('src/locked.ts'), CALLS_EVAL)
    git('init', '-q', '-b', 'main')
    git('add', '-A')
    git('commit', '-q', '-m', 'main')
    git('checkout', '-q', '-b', 'feature')
    fs.chmodSync(at('src/locked.ts'), 0o000)
    const nothing = eessTs('check', 'arch.rules.ts', '--changed', '--base', 'main')
    expect(nothing.status, 'with nothing changed').toBe(1)
    expect(nothing.out).toContain(reason(at('src/locked.ts')))
    fs.chmodSync(at('src/locked.ts'), 0o644)
    fs.writeFileSync(at('src/new.ts'), 'export const added = 1\n')
    git('add', '-A')
    git('commit', '-q', '-m', 'feature')
    const r = eessTs('check', 'arch.rules.ts', '--changed', '--base', 'main')
    // Read, it holds a finding `--changed` leaves out: green.
    expect(r.status).toBe(0)
    const file = lockOne()
    const locked = eessTs('check', 'arch.rules.ts', '--changed', '--base', 'main')
    expect(locked.status).toBe(1)
    expect(locked.out).toContain(reason(file))
  })

  it('makes no baseline, and is said', () => {
    const file = lockOne()
    const made = eessTs('baseline', 'arch.rules.ts', '--output', 'b.json')
    expect(made.status).toBe(1)
    expect(made.out).toContain('Baseline NOT written. No rule was judged')
    expect(made.out).toContain(reason(file))
    expect(fs.existsSync(at('b.json'))).toBe(false)
  })

  // Bug 1163: `Baseline updated: 1 → 0 entries`, and what the adopter had accepted was gone.
  it.each([
    ['may not be opened', () => lockOne()],
    ['is half written', () => fs.writeFileSync(at('src/half.ts'), 'const = 1\n')],
  ])('leaves a baseline as it was where a file %s', (_, breakOne) => {
    fs.writeFileSync(at('src/old.ts'), CALLS_EVAL)
    expect(eessTs('baseline', 'arch.rules.ts', '--output', 'b.json').out).toContain('1 entry')
    const accepted = fs.readFileSync(at('b.json'), 'utf8')
    breakOne()
    const made = eessTs('baseline', 'arch.rules.ts', '--output', 'b.json')
    expect(made.status).toBe(1)
    expect(made.out).toContain('Baseline NOT written: b.json is as it was, 1 entry.')
    expect(made.out).toContain('source-file-not-read')
    expect(made.out).toContain('    Fix: ')
    expect(fs.readFileSync(at('b.json'), 'utf8')).toBe(accepted)
  })

  it('is waived by no exclusion, in the rule or in a comment', () => {
    const file = lockOne()
    fs.writeFileSync(
      at('arch.rules.ts'),
      '// eess-exclude demo/no-eval: a waiver of the rule\n' +
        RULES.replace(
          ".rule({ id: 'demo/no-eval' })",
          ".rule({ id: 'demo/no-eval' }).excluding(/./)",
        ),
    )
    const r = eessTs('check', 'arch.rules.ts')
    expect(r.status).toBe(1)
    expect(r.out).toContain(reason(file))
  })

  it('is thrown by every call a script makes, and no baseline is written', () => {
    const file = lockOne()
    const p = project(at('tsconfig.json'))
    const rule = () => functions(p).should().notContain(call('eval')).rule({ id: 'demo/no-eval' })
    const calls: Record<string, () => unknown> = {
      check: () => rule().check(),
      'check as JSON': () => rule().check({ format: 'json' }),
      warn: () => rule().warn(),
      violations: () => rule().violations(),
      checkAll: () => checkAll([rule()]),
      collectViolations: () => collectViolations(rule()),
      generateBaseline: () => generateBaseline(collectViolations(rule()), at('script.json')),
      'a preset': () => recommended(p),
      'a preset that warns': () => recommended(p, { report: 'warn' }),
      'a preset that returns': () => recommended(p, { report: 'return' }),
    }
    for (const [name, made] of Object.entries(calls)) {
      let thrown: unknown
      try {
        made()
      } catch (error) {
        thrown = error
      }
      expect(isArchConfigError(thrown), name).toBe(true)
      expect(String(thrown), name).toContain(reason(file))
      expect(String(thrown), name).toContain('\nFix: ')
      namesItsReason(String(thrown), name)
    }
    expect(fs.existsSync(at('script.json'))).toBe(false)
  })

  it('refuses a workspace whose second tsconfig holds the file, and names that tsconfig', () => {
    const file = lockOne()
    fs.mkdirSync(at('first'))
    fs.writeFileSync(at('first/tsconfig.json'), JSON.stringify({ include: ['*.ts'] }))
    fs.writeFileSync(at('first/a.ts'), 'export const a = 1\n')
    const p = workspace([at('first/tsconfig.json'), at('tsconfig.json')])
    const rule = functions(p).should().notContain(call('eval')).rule({ id: 'demo/no-eval' })
    let thrown: unknown
    try {
      rule.check()
    } catch (error) {
      thrown = error
    }
    expect(isArchConfigError(thrown)).toBe(true)
    expect(String(thrown)).toContain(
      `(source-file-not-read): ${at('tsconfig.json')}: this project holds a source file that cannot be read`,
    )
    expect(String(thrown)).toContain(reason(file))
  })

  it('fails where only imports reach the file, and counts it once (bug 0945)', () => {
    fs.mkdirSync(at('lib'))
    fs.writeFileSync(at('lib/reached.ts'), CALLS_EVAL)
    // Nothing reports such an import, so `tsc` accepts this project; no rule can judge the file.
    for (const file of ['src/one.ts', 'src/two.ts'])
      fs.writeFileSync(at(file), "import '../lib/reached.js'\n")
    expect(eessTs('check', 'arch.rules.ts', '--format', 'terminal').out).toContain('reached.ts:2')
    fs.chmodSync(at('lib/reached.ts'), 0o000)
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.status).toBe(1)
    expect(r.out).toContain(`${reason(at('lib/reached.ts'))}\n`)
  })

  it("is no matter in a package: no rule judges a package's file", () => {
    fs.mkdirSync(at('node_modules/dep'))
    fs.writeFileSync(
      at('node_modules/dep/package.json'),
      JSON.stringify({ name: 'dep', version: '1.0.0', types: './index.d.ts' }),
    )
    fs.writeFileSync(at('node_modules/dep/index.d.ts'), 'export declare const d: number\n')
    fs.chmodSync(at('node_modules/dep/index.d.ts'), 0o000)
    fs.writeFileSync(at('src/uses.ts'), "import { d } from 'dep'\nexport const e = d\n")
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.out).toContain('0 failing')
    expect(r.status).toBe(0)
  })

  it('reads the project once the file may be read', () => {
    const file = lockOne()
    expect(eessTs('check', 'arch.rules.ts').status).toBe(1)
    fs.chmodSync(file, 0o644)
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.out).toContain('src/locked.ts:2')
    expect(r.out).not.toContain('EACCES')
  })

  it('is no matter where the project does not hold the file', () => {
    lockOne()
    fs.writeFileSync(
      at('tsconfig.json'),
      JSON.stringify({ include: ['src'], exclude: ['src/locked.ts'] }),
    )
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.out).toContain('0 failing')
    expect(r.status).toBe(0)
  })
})

describe('a source file that is not there under the name eess-ts has for it', () => {
  /** A file name that is not UTF-8, where the file system takes one: macOS refuses it. */
  const takesAnyName = ((): boolean => {
    const probe = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0910-name-'))
    try {
      fs.writeFileSync(Buffer.concat([Buffer.from(`${probe}/caf`), Buffer.from([0xe9])]), '')
      return true
    } catch {
      return false
    } finally {
      fs.rmSync(probe, { recursive: true, force: true })
    }
  })()

  it.skipIf(!takesAnyName)(
    'fails on a name that is not UTF-8 (skipped where the file system takes none)',
    () => {
      const name = Buffer.concat([
        Buffer.from(at('src/caf')),
        Buffer.from([0xe9, 0x2e, 0x74, 0x73]),
      ])
      fs.writeFileSync(name, CALLS_EVAL)
      const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
      expect(r.status).toBe(1)
      expect(r.out).toContain(`ENOENT: no such file or directory, open '${at('src/caf\uFFFD.ts')}'`)
      expect(r.out).toContain('Fix: rename the file. Its name is not UTF-8')
    },
  )

  it('fails on a file the tsconfig names and the disk does not hold', () => {
    fs.writeFileSync(
      at('tsconfig.json'),
      JSON.stringify({ include: ['src'], files: ['src/gone.ts'] }),
    )
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.status).toBe(1)
    expect(r.out).toContain(`ENOENT: no such file or directory, open '${at('src/gone.ts')}'`)
    expect(r.out.replace(/\s+/g, ' ')).toContain(`\`files\` in ${at('tsconfig.json')}`)
  })

  it('fails on a folder and on a link to itself the tsconfig names, each with its remedy', () => {
    fs.mkdirSync(at('src/folder.ts'))
    fs.symlinkSync('loop.ts', at('src/loop.ts'))
    const named: [name: string, reason: string, fix: string][] = [
      ['folder', 'EISDIR: illegal operation on a directory, read', "name the folder's files"],
      ['loop', 'ELOOP: too many symbolic links encountered, open', 'clear what the system reports'],
    ]
    for (const [name, why, fix] of named) {
      fs.writeFileSync(
        at('tsconfig.json'),
        JSON.stringify({ include: ['src/good.ts'], files: [`src/${name}.ts`] }),
      )
      const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
      expect(r.status, name).toBe(1)
      expect(r.out).toContain(`${why} '${at(`src/${name}.ts`)}'`)
      expect(r.out.replace(/\s+/g, ' ')).toContain(`Fix: ${fix}`)
    }
  })

  it('is no matter where only an import names the file', () => {
    fs.writeFileSync(at('src/uses.ts'), "import '../lib/gone.js'\n")
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.out).toContain('0 failing')
    expect(r.status).toBe(0)
  })

  it('reads a name with no extension as the file TypeScript finds for it', () => {
    fs.writeFileSync(at('src/found.ts'), CALLS_EVAL)
    fs.writeFileSync(at('tsconfig.json'), JSON.stringify({ files: ['src/found', 'src/good.ts'] }))
    const r = eessTs('check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.out).toContain('src/found.ts:2')
    expect(r.status).toBe(1)
  })
})
