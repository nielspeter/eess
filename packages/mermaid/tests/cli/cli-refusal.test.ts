import { describe, it, expect, afterEach } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Finding 6111: where no native library loads, `eess-mermaid check` ends the run as it ends any
 * configuration error, `Error: ` and the refusal's text on stderr, exit 1, and no stack (before, an
 * uncaught exception naming "detectFormat()"). Drives the BUILT command line, with
 * `EESS_BINDING_PATH` naming a library that does not exist.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const tmpDirs: string[] = []

afterEach(() => {
  while (tmpDirs.length > 0) {
    const dir = tmpDirs.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

function project(): string {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'eess-mermaid-refusal-'))
  tmpDirs.push(dir)
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  fs.writeFileSync(path.join(dir, 'a.mmd'), 'classDiagram\n  class A\n')
  fs.writeFileSync(
    path.join(dir, 'mermaid.rules.ts'),
    "import { diagram, classes } from '@nielspeter/eess-mermaid'\n\n" +
      "export default [classes(diagram('a.mmd')).should().haveStereotype('kernel').rule({ id: 'demo/kernel' })]\n",
  )
  const scope = path.join(dir, 'node_modules', '@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-mermaid'))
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

describe('eess-mermaid where no native library loads (finding 6111)', () => {
  it('check prints the refusal as a configuration error, exit 1, no stack', () => {
    const r = runWithoutLibrary(['check', 'mermaid.rules.ts'])
    expect(r.stderr.split('\n')[0]).toMatch(
      /^Error: eess-native found no native library it can use \(no-binary-for-this-platform\): EESS_BINDING_PATH: Cannot find module /,
    )
    expect(r.stderr).toContain('See "The native library" in Getting Started')
    expect(r.stderr).not.toMatch(/^\s+at .+:\d+:\d+/m)
    expect(r.stderr).not.toContain('triggerUncaughtException')
    expect(r.status).toBe(1)
  })

  // Finding 6112: the watch's first run dropped the refusal unprinted and watched on.
  it('check --watch prints the refusal as check does and ends the watch, exit 1', () => {
    const r = runWithoutLibrary(['check', '--watch', 'mermaid.rules.ts'])
    expect(r.stdout).toBe('eess-mermaid — watching for changes\n\n')
    expect(r.stderr.split('\n')[0]).toMatch(
      /^Error: eess-native found no native library it can use \(no-binary-for-this-platform\): EESS_BINDING_PATH: Cannot find module /,
    )
    expect(r.stderr).toContain('See "The native library" in Getting Started')
    expect(r.stderr).not.toMatch(/^\s+at .+:\d+:\d+/m)
    expect(r.status).toBe(1)
  })
})
