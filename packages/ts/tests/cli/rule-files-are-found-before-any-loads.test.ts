import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0971, the run's own input: a rule file named by a relative path was looked for when its turn
 * came, so a rule file that moves the process (`process.chdir`) moved where the next one was read
 * from. With a file of the same name in that folder, the run judged that file's rules and exited 0.
 * Every rule file is found from the folder the run began in. Driven through the BUILT command line.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const IMPORTS =
  "import path from 'node:path'\n" +
  "import { project, functions, call } from '@nielspeter/eess-ts'\n" +
  "const p = project(path.join(import.meta.dirname, 'tsconfig.json'))\n"
/** A rule over the folder its own file is in: red where `src/x.ts` calls `eval`. */
const PLAIN = `${IMPORTS}export default [functions(p).should().notContain(call('eval')).rule({ id: 'demo/no-eval' })]\n`
/** A rule file that moves the process to the folder beside its own as it loads; its rule passes. */
const MOVER =
  `${IMPORTS}process.chdir(path.join(import.meta.dirname, '../b'))\n` +
  "export default [functions(p).should().notContain(call('never')).rule({ id: 'demo/mover' })]\n"

let top = ''

/** `a`, whose `src/x.ts` calls `eval`, and `b`, clean, each with a `plain.rules.ts` over itself. */
beforeAll(() => {
  top = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0971-cli-')))
  fs.writeFileSync(path.join(top, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  for (const [folder, body] of [
    ['a', "eval('1')"],
    ['b', 'void 0'],
  ]) {
    const at = (file: string): string => path.join(top, folder ?? '', file)
    fs.mkdirSync(at('src'), { recursive: true })
    fs.writeFileSync(at('tsconfig.json'), JSON.stringify({ include: ['src'] }))
    fs.writeFileSync(at('src/x.ts'), `export function f(): void {\n  ${body ?? ''}\n}\n`)
    fs.writeFileSync(at('plain.rules.ts'), PLAIN)
    fs.writeFileSync(at('mover.rules.ts'), MOVER)
    fs.writeFileSync(
      at('eess-ts.config.ts'),
      "export default { rules: ['mover.rules.ts', 'plain.rules.ts'] }\n",
    )
  }
  fs.mkdirSync(path.join(top, 'node_modules/@nielspeter'), { recursive: true })
  fs.symlinkSync(
    path.resolve(import.meta.dirname, '../..'),
    path.join(top, 'node_modules/@nielspeter/eess-ts'),
  )
})
afterAll(() => {
  fs.rmSync(top, { recursive: true, force: true })
})

/** `eess-ts <args>` run in `a`: its exit code and all it wrote. */
function inA(...args: string[]): { status: number | null; out: string } {
  const r = spawnSync(process.execPath, [BIN, ...args], {
    cwd: path.join(top, 'a'),
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
    timeout: 60_000,
  })
  return { status: r.status, out: `${r.stdout}${r.stderr}` }
}

describe('every rule file is found from the folder the run began in (bug 0971)', () => {
  it('the control: the plain rule file alone fails', () => {
    const r = inA('check', 'plain.rules.ts')
    expect(r.out).toContain('1 of 1 rule failing')
    expect(r.status).toBe(1)
  })

  it('check reads the second rule file from where it began, after the first moved the process', () => {
    const r = inA('check', 'mover.rules.ts', 'plain.rules.ts')
    expect(r.out).toContain("f contains call to 'eval'")
    expect(r.out).toContain('2 rules across 2 files · 1 of 2 rules failing')
    expect(r.status).toBe(1)
  })

  it("check reads the config's rule files from where it began", () => {
    const r = inA('check')
    expect(r.out).toContain('2 rules across 2 files · 1 of 2 rules failing')
    expect(r.status).toBe(1)
  })

  it('check --fix reads them from where it began: the finding is left, with no fix', () => {
    const r = inA('check', '--fix', 'mover.rules.ts', 'plain.rules.ts')
    expect(r.status).toBe(1)
  })

  it('doctor and explain read them from where they began', () => {
    // `b`'s rule files are taken away for these two: read from `b`, the run would name a missing file.
    const kept = path.join(top, 'b-rules')
    fs.mkdirSync(kept)
    fs.renameSync(path.join(top, 'b/plain.rules.ts'), path.join(kept, 'plain.rules.ts'))
    try {
      const doctor = inA('doctor', 'mover.rules.ts', 'plain.rules.ts')
      expect(doctor.out).not.toMatch(/Cannot find module|ERR_MODULE_NOT_FOUND/)
      const explain = inA('explain', 'mover.rules.ts', 'plain.rules.ts')
      expect(explain.out).toContain('demo/no-eval')
      expect(explain.status).toBe(0)
    } finally {
      fs.renameSync(path.join(kept, 'plain.rules.ts'), path.join(top, 'b/plain.rules.ts'))
    }
  })
})
