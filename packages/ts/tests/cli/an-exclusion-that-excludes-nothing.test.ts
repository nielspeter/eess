import { afterEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * ADR-028 clause 6 (bug 1124) through the BUILT `eess-ts`: `check`, `check --fix` and `baseline`,
 * where an agent meets a list left over, and the remedy it follows.
 *
 * Every run passes `--format`: `auto` is `github` under CI.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const SAID = 'This exclusion excludes nothing: '
const RULE = 'demo/no-forbidden-call'

const created: string[] = []

afterEach(() => {
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** A project in which `a` (in `src/a.ts`) and `b` (in `src/b.ts`) call `forbiddenFn`, and these rule files. */
function app(ruleFiles: Readonly<Record<string, string>>): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-cli-excludes-')))
  created.push(dir)
  fs.mkdirSync(path.join(dir, 'src'))
  const files = {
    'package.json': JSON.stringify({ type: 'module' }),
    'tsconfig.json': JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
    'src/lib.ts': 'export function forbiddenFn(): void {}\n',
    'src/a.ts':
      "import { forbiddenFn } from './lib.js'\nexport function a(): void { forbiddenFn() }\n",
    'src/b.ts':
      "import { forbiddenFn } from './lib.js'\nexport function b(): void { forbiddenFn() }\n",
    ...Object.fromEntries(
      Object.entries(ruleFiles).map(([name, rules]) => [
        name,
        "import { fileURLToPath } from 'node:url'\n" +
          "import { project, functions, call, silent } from '@nielspeter/eess-ts'\n\n" +
          "const p = project(fileURLToPath(new URL('./tsconfig.json', import.meta.url)))\n" +
          rules,
      ]),
    ),
  }
  for (const [name, text] of Object.entries(files)) fs.writeFileSync(path.join(dir, name), text)
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  return dir
}

function eessTs(cwd: string, ...args: string[]): { status: number | null; out: string } {
  const r = spawnSync(process.execPath, [BIN, ...args], { cwd, encoding: 'utf8' })
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

/** The rule over one file, its list as written. */
const over = (file: string, list: string, id = RULE): string =>
  `functions(p).that().resideInFile('**/${file}.ts').should().notContain(call('forbiddenFn'))` +
  `.excluding(${list}).expectAllExcluded().rule({ id: '${id}' })`

const FORMATS = ['terminal', 'json', 'github'] as const

describe('eess-ts: an entry of .excluding() that matches no finding (bug 1124)', () => {
  it.each(FORMATS)('check fails and names the entry and the rule file, as %s', (format) => {
    const dir = app({ 'arch.rules.ts': `export default [${over('a', "'a', 'Gone.tsx'")}]\n` })
    const r = eessTs(dir, 'check', 'arch.rules.ts', '--format', format)
    expect(r.status).toBe(1)
    expect(r.out).toContain(`${SAID}'Gone.tsx'`)
    expect(r.out).toContain('arch.rules.ts')
    expect(r.out).not.toContain('Unused exclusion')
    // Done as it says, the run is green with no code changed.
    const mended = app({ 'arch.rules.ts': `export default [${over('a', "'a'")}]\n` })
    expect(eessTs(mended, 'check', 'arch.rules.ts', '--format', format).status).toBe(0)
  })

  it('a silent() entry with its reason passes, and one without says that the reason is missing', () => {
    const list = (reason: string) => `'a', silent('Gone.tsx'${reason})`
    const dir = app({
      'with.rules.ts': `export default [${over('a', list(", 'only some workspaces have it'"))}]\n`,
      'without.rules.ts': `export default [${over('a', list(''))}]\n`,
    })
    expect(eessTs(dir, 'check', 'with.rules.ts', '--format', 'terminal').status).toBe(0)
    const without = eessTs(dir, 'check', 'without.rules.ts', '--format', 'terminal')
    expect(without.status).toBe(1)
    expect(without.out).toContain('states no reason')
  })

  it('two rules of one id, in two rule files: an entry that one of them uses is in use', () => {
    const list = "'a', 'b'"
    const dir = app({
      'a.rules.ts': `export default [${over('a', list)}]\n`,
      'b.rules.ts': `export default [${over('b', list)}]\n`,
    })
    for (const files of [
      ['a.rules.ts', 'b.rules.ts'],
      ['b.rules.ts', 'a.rules.ts'],
    ]) {
      const r = eessTs(dir, 'check', ...files, '--format', 'terminal')
      expect(r.out).not.toContain(SAID)
      expect(r.out).toContain('2 rules across 2 files · 0 failing')
      expect(r.status).toBe(0)
      // The two other commands that end a run.
      expect(eessTs(dir, 'baseline', ...files).status).toBe(0)
      expect(eessTs(dir, 'check', ...files, '--fix').status).toBe(0)
    }
    // One of the two alone cannot know: red, and the remedy does not say to delete what the other uses.
    const alone = eessTs(dir, 'check', 'a.rules.ts', '--format', 'terminal')
    expect(alone.status).toBe(1)
    expect(alone.out).toContain(`If another rule shares the id '${RULE}'`)
  })

  it('a rule whose entry the run found in use is not counted as failing, also where two say the same', () => {
    // Of one id over one list: two rules find nothing of it, a third uses it, in a later file, an earlier one or the same.
    // Beside them one rule that fails.
    const [clean, uses] = [over('lib', "'a'"), over('a', "'a'")]
    const fails = over('b', "'b.ts'", 'demo/another').replace('.expectAllExcluded()', '')
    for (const files of [
      [[clean, clean, fails], [uses]],
      [[uses], [clean, clean, fails]],
      [[clean, clean, uses, fails]],
    ]) {
      const named = files.map((rules, i): [string, string] => [
        `${String(i)}.rules.ts`,
        `export default [${rules.join(', ')}]\n`,
      ])
      const dir = app(Object.fromEntries(named))
      const r = eessTs(dir, 'check', ...named.map(([file]) => file), '--format', 'terminal')
      expect(r.out).toContain('1 of 4 rules failing')
      expect(r.out.match(/This exclusion excludes nothing: \S+/g)).toEqual([`${SAID}'b.ts'`])
    }
  })

  it('a rule file that did not load: nothing is said of any entry', () => {
    const dir = app({
      'a.rules.ts': `export default [${over('a', "'a', 'b'")}]\n`,
      'broken.rules.ts': "throw new Error('no registry')\n",
    })
    for (const args of [
      ['check', 'a.rules.ts', 'broken.rules.ts', '--format', 'terminal'],
      ['baseline', 'a.rules.ts', 'broken.rules.ts'],
    ]) {
      const r = eessTs(dir, ...args)
      expect(r.status).toBe(1)
      expect(r.out).not.toContain(SAID)
      expect(r.out).toContain('no registry')
    }
  })

  it('…but a rule with no id shares it with none, so its entry is said all the same', () => {
    const noId = over('a', "'a', 'b'").replace(/\.rule\(.*\)$/, '')
    const dir = app({
      'a.rules.ts': `export default [${noId}]\n`,
      'broken.rules.ts': "throw new Error('no registry')\n",
    })
    const r = eessTs(dir, 'check', 'a.rules.ts', 'broken.rules.ts', '--format', 'terminal')
    expect(r.out).toContain(`${SAID}'b'`)
  })

  it('a rule file that stopped at its own .check() for an entry names the entry', () => {
    const dir = app({ 'arch.rules.ts': `${over('a', "'a', 'Gone.tsx'")}.check()\n` })
    const r = eessTs(dir, 'check', 'arch.rules.ts', '--format', 'terminal')
    expect(r.status).toBe(1)
    expect(r.out).toContain(`${SAID}'Gone.tsx'`)
  })

  it('baseline lists it apart, with the rule file and what to do, and holds none', () => {
    const dir = app({
      'arch.rules.ts': `export default [${over('a', "'a', 'Gone.tsx', /Old/")}]\n`,
    })
    const r = eessTs(dir, 'baseline', 'arch.rules.ts')
    expect(r.status).toBe(1)
    expect(r.out).toContain('2 exclusion(s) could NOT be baselined')
    expect(r.out).toMatch(/ {2}- arch\.rules\.ts: demo\/no-forbidden-call: .*'Gone\.tsx'/)
    expect(r.out.match(/ {4}Fix: Take it out of this rule's exclusions/g)).toHaveLength(2)
    expect(r.out).not.toContain('a rule whose verdict cannot be checked')
    // The run is as red with the baseline as without it.
    const files = fs.readdirSync(dir).filter((f) => f.endsWith('.json') && f.includes('baseline'))
    expect(files).toHaveLength(1)
    const args = ['--baseline', files[0] ?? '', '--format', 'terminal']
    expect(eessTs(dir, 'check', 'arch.rules.ts', ...args).status).toBe(1)
  })

  it('a diff-aware run of a change elsewhere does not remove it', () => {
    const dir = app({ 'arch.rules.ts': `export default [${over('a', "'a', 'Gone.tsx'")}]\n` })
    const git = (...args: string[]) =>
      spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { cwd: dir })
    fs.writeFileSync(path.join(dir, '.gitignore'), 'node_modules\n')
    git('init', '-q', '-b', 'main')
    git('add', '-A')
    git('commit', '-q', '-m', 'one')
    git('checkout', '-q', '-b', 'work')
    fs.appendFileSync(path.join(dir, 'src/b.ts'), 'export const x = 1\n')
    git('add', '-A')
    git('commit', '-q', '-m', 'two')
    const args = ['--changed', '--base', 'main', '--format', 'terminal']
    const r = eessTs(dir, 'check', 'arch.rules.ts', ...args)
    expect(r.out).not.toContain('all violations reported')
    expect(r.out).toContain(`${SAID}'Gone.tsx'`)
    expect(r.status).toBe(1)
  })
})
