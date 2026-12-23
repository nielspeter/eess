import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0812: git writes a changed file's name in quotes, with escapes, where it holds a byte outside
 * ASCII, a `"`, a `\` or a control character, and the kernel's filter took the quoted text as the
 * path. `check --changed` then dropped every finding in such a file and exited 0. These drive the
 * BUILT CLI in a repository with git's default configuration: `core.quotePath` is set there, so the
 * developer's own setting cannot hide the defect.
 *
 * Every run passes `--format terminal`: `auto` is `github` under CI, which prints nothing on a
 * clean run (see `esm-sibling-import.test.ts`).
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')

/** The environment without git's own variables, so a hook that runs the suite cannot point git elsewhere. */
const ENV = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')))

const CALLS_EVAL = 'export function run(s: string): unknown {\n  return eval(s)\n}\n'

let top = ''

function git(...args: string[]): void {
  const committer = ['user.name=eess-test', 'user.email=eess-test@example.invalid']
  const config = [...committer, 'commit.gpgsign=false', 'core.hooksPath=/dev/null']
  execFileSync('git', [...config.flatMap((c) => ['-c', c]), ...args], {
    cwd: top,
    stdio: 'pipe',
    env: ENV,
  })
}

/** `check --changed` on a branch that adds the one file `name`, which calls `eval`. */
function checkedWith(name: string): { status: number | null; out: string } {
  git('checkout', '-q', '-B', 'feature', 'main')
  fs.writeFileSync(path.join(top, 'src', name), CALLS_EVAL)
  git('add', '-A')
  git('commit', '-q', '-m', 'feature')
  const r = spawnSync(
    process.execPath,
    [BIN, 'check', 'arch.rules.ts', '--changed', '--base', 'main', '--format', 'terminal'],
    { cwd: top, encoding: 'utf8', env: ENV },
  )
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

beforeAll(() => {
  // `main` holds `old.ts`, which already calls `eval`: a run that filtered nothing would name it.
  top = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-changed-quoted-')))
  fs.mkdirSync(path.join(top, 'src'))
  fs.writeFileSync(path.join(top, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(path.join(top, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  fs.writeFileSync(path.join(top, '.gitignore'), 'node_modules\n')
  fs.writeFileSync(path.join(top, 'src/old.ts'), CALLS_EVAL)
  fs.writeFileSync(
    path.join(top, 'arch.rules.ts'),
    "import { project, functions, call } from '@nielspeter/eess-ts'\n\n" +
      "export default [functions(project('tsconfig.json')).should().notContain(call('eval'))]\n",
  )
  const scope = path.join(top, 'node_modules/@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  git('init', '-q', '-b', 'main')
  git('config', 'core.quotePath', 'true')
  git('add', '-A')
  git('commit', '-q', '-m', 'main')
})

afterAll(() => {
  if (top !== '') fs.rmSync(top, { recursive: true, force: true })
})

describe('check --changed over a file whose name git quotes (bug 0812)', () => {
  it.each(['café.ts', 'a"b.ts', 'a\\b.ts'])('keeps the finding in a changed %s', (name) => {
    const r = checkedWith(name)
    expect(r.out).toContain(`src/${name}:2`)
    expect(r.out).not.toContain('src/old.ts')
    expect(r.status).toBe(1)
  })
})
