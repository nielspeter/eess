import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bugs 0815 and 0817 through the BUILT `eess-ts check`, where an agent meets them: the terminal
 * output it reads, and the remedy it follows.
 *
 * Every run passes `--format terminal`: `auto` is `github` under CI.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const OTHER = 'demo/no-other-call'
const RULE = 'demo/no-forbidden-call'

const created: string[] = []

afterEach(() => {
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** A project whose `src/a.ts` has `first` on line 1 and, on line 2, a function calling both functions. */
function app(first: string, rules: string): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-cli-waiver-names-')))
  created.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(
    path.join(dir, 'src/a.ts'),
    `${first}\nexport function f(): void { forbiddenFn(); otherFn() }\n` +
      'declare function forbiddenFn(): void\ndeclare function otherFn(): void\n',
  )
  fs.writeFileSync(
    path.join(dir, 'arch.rules.ts'),
    "import { fileURLToPath } from 'node:url'\n" +
      "import { project, functions, call } from '@nielspeter/eess-ts'\n\n" +
      "const p = project(fileURLToPath(new URL('./tsconfig.json', import.meta.url)))\n\n" +
      rules,
  )
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  return dir
}

function check(cwd: string): { status: number | null; out: string } {
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.ts', '--format', 'terminal'], {
    cwd,
    encoding: 'utf8',
  })
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

const bans = (name: string, id: string): string =>
  `functions(p).should().notContain(call('${name}')).rule({ id: '${id}' })`

describe('eess-ts check: a reasonless waiver is a finding of the rule it names (bug 0815)', () => {
  it("tells no other rule to rewrite the waiver in that rule's id", () => {
    const dir = app(
      `// eess-exclude ${OTHER}`,
      `export default [${bans('forbiddenFn', RULE)}, ${bans('otherFn', OTHER)}]\n`,
    )
    const r = check(dir)
    expect(r.status).toBe(1)
    expect(r.out).toContain(`Add a reason: // eess-exclude ${OTHER}: <why>`)
    expect(r.out).not.toContain(`eess-exclude ${RULE}`)
    // The named rule's reasonless finding (its own on line 2 waived), and this rule's on line 2.
    expect(r.out.match(/states no reason/g)).toHaveLength(1)
    expect(r.out).toContain('Architecture Violation [2 of 2]')
  })

  it("a rule alone under another rule's reasonless waiver fails on its own finding only", () => {
    // The enforcement review's measurement: under this rule alone, two findings, and its remedy,
    // followed as written, rewrote the waiver into this rule's and passed the build.
    const dir = app(`// eess-exclude ${OTHER}`, `export default [${bans('forbiddenFn', RULE)}]\n`)
    const r = check(dir)
    expect(r.status).toBe(1)
    expect(r.out).not.toMatch(/states no reason/)
    expect(r.out).toContain('src/a.ts:2')
  })
})

describe('eess-ts check: a reasonless waiver that waives nothing is said to waive nothing (bug 0837)', () => {
  it('is one finding, to remove the comment, and is not said to suppress a real finding', () => {
    // The waiver is above a clean line, in a file where its rule has a finding further down.
    const dir = app(
      `// eess-exclude ${RULE}\nexport const clean = 1`,
      `export default [${bans('forbiddenFn', RULE)}]\n`,
    )
    const r = check(dir)
    expect(r.status).toBe(1)
    expect(r.out).not.toMatch(/states no reason|silently suppressing/)
    expect(r.out.match(/This waiver waives nothing: /g)).toHaveLength(1)
    expect(r.out).toContain('src/a.ts:1')
    expect(r.out).toContain('Fix: Remove the comment')
    expect(r.out).toContain('Architecture Violation [2 of 2]')
  })
})

describe('eess-ts check, check --fix and baseline: two rules of one id (ADR-028)', () => {
  it('a waiver that one of them uses is in use for the run', () => {
    // The first rule finds nothing: alone, it would say of the second's waiver that it waives nothing.
    const dir = app(
      `// eess-exclude ${RULE}: the one call the app may make`,
      `export default [${bans('neverCalled', RULE)}, ${bans('forbiddenFn', RULE)}]\n`,
    )
    const r = check(dir)
    expect(r.out).not.toMatch(/waives nothing/)
    expect(r.status).toBe(0)
    // The two other commands that end a run: nothing of the comment is left to mend by hand.
    for (const [command, refused] of [
      [['baseline', 'arch.rules.ts'], /could NOT be baselined/],
      [['check', 'arch.rules.ts', '--fix'], /no automatic fix remain/],
    ] as const) {
      const ended = spawnSync(process.execPath, [BIN, ...command], { cwd: dir, encoding: 'utf8' })
      expect(`${ended.stdout}${ended.stderr}`).not.toMatch(refused)
      expect(ended.status, command.join(' ')).toBe(0)
    }
  })
})

describe('eess-ts check, check --fix and baseline: a rule of the id that did not judge (ADR-028)', () => {
  const USED = `// eess-exclude ${RULE}: the one call the app may make`
  const throwing =
    "functions(p).should().satisfy({ description: 'be readable', " +
    `evaluate: () => { throw new Error('no registry') } }).rule({ id: '${RULE}' })`

  it.each([
    ['its condition threw', throwing],
    [
      'its selector is misspelt',
      `functions(p).that().resideInFile('**/typo.ts').should().notContain(call('forbiddenFn')).rule({ id: '${RULE}' })`,
    ],
  ])('no waiver of the id is said to waive nothing: %s', (_why, holder) => {
    const dir = app(USED, `export default [${bans('neverCalled', RULE)}, ${holder}]\n`)
    const r = check(dir)
    // Red for its real reason, and the remedy names no comment to delete.
    expect(r.status).toBe(1)
    expect(r.out).not.toMatch(/waives nothing|Remove the comment/)
    for (const command of [
      ['baseline', 'arch.rules.ts'],
      ['check', 'arch.rules.ts', '--fix'],
    ]) {
      const ended = spawnSync(process.execPath, [BIN, ...command], { cwd: dir, encoding: 'utf8' })
      expect(`${ended.stdout}${ended.stderr}`, command.join(' ')).not.toMatch(/waives nothing/)
      expect(ended.status, command.join(' ')).not.toBe(0)
    }
  })

  it('nor where a rule file of the run did not load, whose rules are not known', () => {
    const dir = app(USED, `export default [${bans('neverCalled', RULE)}]\n`)
    fs.writeFileSync(path.join(dir, 'other.rules.ts'), "throw new Error('no registry')\n")
    const both = ['check', 'arch.rules.ts', 'other.rules.ts', '--format', 'terminal']
    const r = spawnSync(process.execPath, [BIN, ...both], { cwd: dir, encoding: 'utf8' })
    expect(r.status).toBe(1)
    expect(`${r.stdout}${r.stderr}`).toContain('could not be evaluated')
    expect(`${r.stdout}${r.stderr}`).not.toMatch(/waives nothing/)
  })
})

describe('eess-ts baseline: what it lists of a waiver that waives nothing (ADR-028)', () => {
  it('says the line of each and what to do, so that no two rows are the same', () => {
    const left = `// eess-exclude ${RULE}: it was called here once`
    const dir = app(
      `${left}\nexport const a = 1\n${left}\nexport const b = 1`,
      `export default [${bans('neverCalled', RULE)}]\n`,
    )
    const ended = spawnSync(process.execPath, [BIN, 'baseline', 'arch.rules.ts'], {
      cwd: dir,
      encoding: 'utf8',
    })
    expect(ended.status).toBe(1)
    const rows = ended.stdout.split('\n').filter((l) => l.startsWith('  - '))
    expect(rows).toHaveLength(2)
    expect(new Set(rows).size).toBe(2)
    expect(rows[0]).toContain('src/a.ts:1: ')
    expect(rows[1]).toContain('src/a.ts:3: ')
    expect(ended.stdout.match(/ {4}Fix: Remove the comment/g)).toHaveLength(2)
  })
})

describe('eess-ts check: a waiver over an unsuppressable finding is refused, not stale (bug 0817)', () => {
  it('says the waiver is refused and why, and not that it may be stale', () => {
    const dir = app(
      `// eess-exclude ${RULE}: the owner is given at run time`,
      'export default [\n' +
        '  functions(p).should().satisfy({\n' +
        "    description: 'have a readable owner',\n" +
        '    evaluate: (elements, ctx) =>\n' +
        '      elements.map((f) => ({\n' +
        "        rule: ctx.rule, element: f.getName() ?? 'f', file: f.getSourceFile().getFilePath(),\n" +
        "        line: f.getStartLineNumber(), message: 'the owner of f could not be read',\n" +
        '        bypassFilters: true,\n' +
        '      })),\n' +
        `  }).rule({ id: '${RULE}' }),\n` +
        ']\n',
    )
    const r = check(dir)
    expect(r.status).toBe(1)
    expect(r.out).toContain('the owner of f could not be read')
    expect(r.out).not.toMatch(/waives nothing/)
    expect(r.out).toContain(
      `Exclusion comment for '${RULE}' at ${path.join(dir, 'src/a.ts')}:1 covers a finding no waiver can suppress`,
    )
  })
})
