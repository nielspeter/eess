import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0811: `check --changed` run from a folder below the repository's top level kept no
 * finding and exited 0. git names each changed file from the top level wherever it runs, and the
 * kernel's filter read those names from the working directory, so no changed file was ever one of
 * the run's. These drive the BUILT CLI in an npm workspace, where an adopter meets it: a rule file
 * in `packages/app`, run from there and from the top.
 *
 * Every run passes `--format terminal`: `auto` is `github` under CI, which prints nothing on a
 * clean run (see `esm-sibling-import.test.ts`).
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')

/** The environment without git's own variables, so a hook that runs the suite cannot point git elsewhere. */
function envWithoutGit(): NodeJS.ProcessEnv {
  return Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_')))
}

let top = ''
let outside = ''
let tree = ''
let hooks = ''

/** git's options for a commit of the test's own. */
const COMMITTER = [
  '-c',
  'user.name=eess-test',
  '-c',
  'user.email=eess-test@example.invalid',
  '-c',
  'commit.gpgsign=false',
]

function git(...args: string[]): void {
  execFileSync('git', [...COMMITTER, '-c', 'core.hooksPath=/dev/null', ...args], {
    cwd: top,
    stdio: 'pipe',
    env: envWithoutGit(),
  })
}

function write(at: string, text: string): void {
  fs.mkdirSync(path.dirname(at), { recursive: true })
  fs.writeFileSync(at, text)
}

/** The rule file and its project, in `dir`: no function calls `eval`. */
function app(dir: string): void {
  write(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { strict: true }, include: ['src'] }),
  )
  write(
    path.join(dir, 'arch.rules.ts'),
    "import { fileURLToPath } from 'node:url'\n" +
      "import { project, functions, call } from '@nielspeter/eess-ts'\n\n" +
      "const p = project(fileURLToPath(new URL('./tsconfig.json', import.meta.url)))\n\n" +
      "export default [functions(p).should().notContain(call('eval')).because('no eval')]\n",
  )
  write(
    path.join(dir, 'src/old.ts'),
    'export function old(s: string): unknown {\n  return eval(s)\n}\n',
  )
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
}

function check(cwd: string, rules: string): { status: number | null; out: string } {
  const r = spawnSync(
    process.execPath,
    [BIN, 'check', rules, '--changed', '--base', 'main', '--format', 'terminal'],
    { cwd, encoding: 'utf8', env: envWithoutGit() },
  )
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

beforeAll(() => {
  // An npm workspace: `main` holds `old.ts`, which already calls `eval`; the branch `feature`,
  // checked out, adds `bad.ts`, which calls it too. Only `bad.ts` changed since `main`.
  top = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-changed-below-')))
  write(
    path.join(top, 'package.json'),
    JSON.stringify({ name: 'demo', private: true, type: 'module', workspaces: ['packages/*'] }),
  )
  write(
    path.join(top, 'packages/app/package.json'),
    JSON.stringify({ name: 'app', private: true, type: 'module' }),
  )
  write(path.join(top, '.gitignore'), 'node_modules\n')
  app(path.join(top, 'packages/app'))
  git('init', '-q', '-b', 'main')
  git('add', '-A')
  git('commit', '-q', '-m', 'main')
  git('checkout', '-q', '-b', 'feature')
  write(
    path.join(top, 'packages/app/src/bad.ts'),
    'export function bad(s: string): unknown {\n  return eval(s)\n}\n',
  )
  git('add', '-A')
  git('commit', '-q', '-m', 'feature')

  // The same project in a folder no repository holds.
  outside = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-changed-outside-')))
  app(outside)
})

afterAll(() => {
  for (const dir of [tree, hooks, top, outside]) {
    if (dir !== '') fs.rmSync(dir, { recursive: true, force: true })
  }
})

describe('check --changed below the repository top level (bug 0811)', () => {
  it('reports the finding in a changed file when run from a workspace package folder', () => {
    const r = check(path.join(top, 'packages/app'), 'arch.rules.ts')
    expect(r.out).toContain('src/bad.ts:2')
    expect(r.out).not.toContain('src/old.ts')
    expect(r.status).toBe(1)
  })

  it('reports the same finding when run from the repository top level', () => {
    const r = check(top, 'packages/app/arch.rules.ts')
    expect(r.out).toContain('packages/app/src/bad.ts:2')
    expect(r.out).not.toContain('src/old.ts')
    expect(r.status).toBe(1)
  })

  it('keeps the finding from a package folder when git is configured to diff relative to it', () => {
    // `diff.relative` makes git name files from the working directory, and leave out the rest.
    git('config', 'diff.relative', 'true')
    try {
      const r = check(path.join(top, 'packages/app'), 'arch.rules.ts')
      expect(r.out).toContain('src/bad.ts:2')
      expect(r.out).not.toContain('src/old.ts')
      expect(r.status).toBe(1)
    } finally {
      git('config', '--unset', 'diff.relative')
    }
  })

  it('a pre-commit hook in a linked worktree that checks from a package folder refuses the commit', () => {
    // git runs a linked worktree's hooks with `GIT_DIR` set and no `GIT_WORK_TREE`, and then reads
    // the working directory as the top level: the hook's `cd packages/app` moves it.
    tree = `${top}-tree`
    hooks = `${top}-hooks`
    git('worktree', 'add', '-q', '-b', 'hooked', tree, 'feature')
    const scope = path.join(tree, 'packages/app/node_modules/@nielspeter')
    fs.mkdirSync(scope, { recursive: true })
    fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
    write(
      path.join(hooks, 'pre-commit'),
      '#!/bin/sh\ncd packages/app && exec ' +
        `"${process.execPath}" "${BIN}" check arch.rules.ts --changed --base main --format terminal\n`,
    )
    fs.chmodSync(path.join(hooks, 'pre-commit'), 0o755)
    write(path.join(tree, 'notes.txt'), 'notes\n')
    execFileSync('git', ['add', 'notes.txt'], { cwd: tree, stdio: 'pipe', env: envWithoutGit() })
    const r = spawnSync(
      'git',
      [...COMMITTER, '-c', `core.hooksPath=${hooks}`, 'commit', '-q', '-m', 'notes'],
      { cwd: tree, encoding: 'utf8', env: envWithoutGit() },
    )
    const out = `${r.stdout}${r.stderr}`
    expect(out).toContain('src/bad.ts:2')
    expect(out).not.toContain('src/old.ts')
    expect(r.status).not.toBe(0)
  })

  it('outside any repository reports every finding and says git could not answer', () => {
    // A ceiling at the folder's parent: no repository above it is ever found, wherever the
    // system's temporary folder lies.
    const r = spawnSync(
      process.execPath,
      [BIN, 'check', 'arch.rules.ts', '--changed', '--base', 'main', '--format', 'terminal'],
      {
        cwd: outside,
        encoding: 'utf8',
        env: { ...envWithoutGit(), GIT_CEILING_DIRECTORIES: path.dirname(outside) },
      },
    )
    const out = `${r.stdout}${r.stderr}`
    expect(out).toContain("Could not run git diff against 'main'")
    expect(out).toContain('All violations will be reported')
    expect(out).toContain('src/old.ts:2')
    expect(r.status).toBe(1)
  })
})
