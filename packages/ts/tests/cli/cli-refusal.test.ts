import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Finding 6111: where no native library loads, the command line ends the run as it ends any
 * configuration error, `Error: ` and the refusal's text on stderr, exit 1, and no stack: before,
 * Node printed the refusal as an uncaught exception, with its frame and eess's own stack, which reads
 * as a defect in eess. The refusal names the library, not the request eess happened to ask first
 * ("the run state" for `check`, "orphanExclusions()" for `doctor`). These drive the BUILT command
 * line, with `EESS_BINDING_PATH` naming a library that does not exist, which the binding's loader
 * reads in place of its platform package.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const tmpDirs: string[] = []

function project(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-refusal-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    JSON.stringify({ compilerOptions: { module: 'nodenext', strict: true }, include: ['src'] }),
  )
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(path.join(dir, 'src', 'a.ts'), 'export const a = 1\n')
  fs.writeFileSync(
    path.join(dir, 'arch.rules.ts'),
    "import { project, modules } from '@nielspeter/eess-ts'\n\nconst p = project('tsconfig.json')\n\n" +
      "export default [modules(p).that().resideInFolder('**/src/**').should().notImportFrom('**/nothing/**').rule({ id: 'demo/none' })]\n",
  )
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  return dir
}

function runWithoutLibrary(args: string[]): {
  stdout: string
  stderr: string
  status: number | null
} {
  const r = spawnSync(process.execPath, [BIN, ...args], {
    cwd: project(),
    encoding: 'utf8',
    env: { ...process.env, EESS_BINDING_PATH: path.join(os.tmpdir(), 'no-such-dir', 'x.node') },
    // `check --watch` that drops the refusal watches on until it is killed (finding 6112).
    timeout: 20_000,
  })
  return { stdout: r.stdout, stderr: r.stderr, status: r.status }
}

afterEach(() => {
  while (tmpDirs.length > 0) {
    const dir = tmpDirs.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

describe('the command line where no native library loads (finding 6111)', () => {
  for (const command of ['check', 'doctor', 'explain', 'baseline']) {
    it(`${command} prints the refusal as a configuration error, exit 1, no stack`, () => {
      const r = runWithoutLibrary([
        command,
        'arch.rules.ts',
        ...(command === 'baseline' ? ['--output', os.devNull] : []),
      ])
      const lines = r.stderr.split('\n')
      expect(lines[0]).toMatch(
        /^Error: eess-native found no native library it can use \(no-binary-for-this-platform\): EESS_BINDING_PATH: Cannot find module /,
      )
      expect(lines.slice(1, 5)).toEqual([
        'eess judges rules only with its native library, and no library it can use loaded here.',
        '@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.',
        'Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).',
        'See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library',
      ])
      expect(r.stderr).not.toMatch(/^\s+at .+:\d+:\d+/m)
      expect(r.stderr).not.toContain('triggerUncaughtException')
      expect(r.stderr).not.toContain('declined rule')
      expect(r.status).toBe(1)
    })
  }

  // Finding 6112: the watch's first run dropped the refusal unprinted and watched on, a watch that
  // looked green. No edit to a watched file cures it, so the watch ends as `check` does.
  it('check --watch prints the refusal as check does and ends the watch, exit 1', () => {
    const r = runWithoutLibrary(['check', '--watch', 'arch.rules.ts'])
    expect(r.stdout).toBe('eess-ts — watching for changes\n\n')
    const lines = r.stderr.split('\n')
    expect(lines[0]).toMatch(
      /^Error: eess-native found no native library it can use \(no-binary-for-this-platform\): EESS_BINDING_PATH: Cannot find module /,
    )
    expect(lines.slice(1, 6)).toEqual([
      'eess judges rules only with its native library, and no library it can use loaded here.',
      '@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.',
      'Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).',
      'See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library',
      '',
    ])
    expect(r.status).toBe(1)
  })
})
