import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { classes, project, type ArchProject } from '../../src/index.js'

/**
 * Bug 0905: a pattern with a loop in a loop was matched otherwise than JavaScript matches it. It
 * matched names it does not match, so a rule judged the wrong classes and an exclusion waived
 * another finding; or it never ended. The engine's own comparison with Node, over hundreds of such
 * patterns, is `native/crates/eess-kernel-native/tests/js_loops.rs`; these drive a rule.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')

let dir = ''
let p: ArchProject

beforeAll(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0905-')))
  fs.writeFileSync(path.join(dir, 'package.json'), JSON.stringify({ type: 'module' }))
  fs.writeFileSync(path.join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  fs.mkdirSync(path.join(dir, 'src'))
  fs.writeFileSync(
    path.join(dir, 'src/a.ts'),
    'export class aaaa {}\nexport class aaaaa {}\nexport class aaaac {}\n',
  )
  const scope = path.join(dir, 'node_modules/@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.resolve(import.meta.dirname, '../..'), path.join(scope, 'eess-ts'))
  p = project(path.join(dir, 'tsconfig.json'))
})

afterAll(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

describe('a loop in a loop in a name pattern (bug 0905)', () => {
  it('selects the names the pattern matches and no other', () => {
    // At most twice two: `aaaa` and not `aaaaa`.
    const pattern = /^(?:(?:aa|a)?){2}$/
    const named = classes(p).that().haveNameMatching(pattern).should().notExist().violations()
    expect(named.map((v) => v.element)).toEqual(
      ['aaaa', 'aaaaa', 'aaaac'].filter((name) => pattern.test(name)),
    )
    expect(named).toHaveLength(1)
  })

  it('ends where the pattern matches nothing', () => {
    // In a process of its own, stopped after 20 s: a call that never returns cannot be timed here.
    fs.writeFileSync(
      path.join(dir, 'arch.rules.ts'),
      "import { project, classes } from '@nielspeter/eess-ts'\n\n" +
        "const p = project('tsconfig.json')\n\n" +
        'export default [classes(p).should().haveNameMatching(/(?:(a|)?)*b/)]\n',
    )
    const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.ts', '--format', 'json'], {
      cwd: dir,
      encoding: 'utf8',
      timeout: 20_000,
      killSignal: 'SIGKILL',
    })
    expect(r.signal).toBeNull()
    expect(r.status).toBe(1)
    const named = [...r.stdout.matchAll(/"element": *"(\w+)"/g)].map((found) => found[1])
    expect(named).toEqual(['aaaa', 'aaaaa', 'aaaac'])
  }, 30_000)
})
