import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 0971, the run's own input: a rule file named by a relative path was looked for when its turn
 * came, so a rule file that moves the process (`process.chdir`) moved where the next one was read
 * from. Every rule file is found from the folder the run began in. Driven through the BUILT command
 * line.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const IMPORTS =
  "import path from 'node:path'\n" +
  "import { diagram, classes } from '@nielspeter/eess-mermaid'\n" +
  "const d = diagram(path.join(import.meta.dirname, 'd.mmd'))\n"
/** A rule over the diagram beside its own file: red where a class lacks the stereotype. */
const PLAIN = `${IMPORTS}export default [classes(d).should().haveStereotype('kernel').rule({ id: 'demo/kernel' })]\n`
/** A rule file that moves the process to the folder beside its own as it loads; its rule passes. */
const MOVER =
  `${IMPORTS}process.chdir(path.join(import.meta.dirname, '../b'))\n` +
  "export default [classes(d).that().haveNameMatching(/^Foo$/).should().haveStereotype('kernel').rule({ id: 'demo/mover' })]\n"
const FOO = 'classDiagram\n  class Foo {\n    <<kernel>>\n  }\n'

// The review's own shape: each rule file names its diagram by a relative path, as most do.
const REVIEW_IMPORTS = "import { diagram, classes } from '@nielspeter/eess-mermaid'\n"
const REVIEW_PLAIN = `${REVIEW_IMPORTS}export default [classes(diagram('d.mmd')).should().haveStereotype('kernel').rule({ id: 'demo/kernel' })]\n`
const REVIEW_MOVER =
  `${REVIEW_IMPORTS}const d = diagram('d.mmd')\nprocess.chdir('../b')\n` +
  "export default [classes(d).that().haveNameMatching(/^Foo$/).should().haveStereotype('kernel').rule({ id: 'demo/mover' })]\n"

let top = ''

beforeAll(() => {
  top = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-0971-mermaid-cli-')))
  fs.writeFileSync(path.join(top, 'package.json'), JSON.stringify({ name: 'demo', type: 'module' }))
  for (const [folder, text] of [
    ['a', `${FOO}  class Extra\n`],
    ['b', FOO],
  ]) {
    const at = (file: string): string => path.join(top, folder ?? '', file)
    fs.mkdirSync(at('.'), { recursive: true })
    fs.writeFileSync(at('d.mmd'), text ?? '')
    fs.writeFileSync(at('plain.rules.ts'), PLAIN)
    fs.writeFileSync(at('mover.rules.ts'), MOVER)
    fs.writeFileSync(at('review-plain.rules.ts'), REVIEW_PLAIN)
    fs.writeFileSync(at('review-mover.rules.ts'), REVIEW_MOVER)
    fs.writeFileSync(
      at('eess-mermaid.config.ts'),
      "export default { rules: ['mover.rules.ts', 'plain.rules.ts'] }\n",
    )
  }
  fs.mkdirSync(path.join(top, 'node_modules/@nielspeter'), { recursive: true })
  fs.symlinkSync(
    path.resolve(import.meta.dirname, '../..'),
    path.join(top, 'node_modules/@nielspeter/eess-mermaid'),
  )
})
afterAll(() => {
  fs.rmSync(top, { recursive: true, force: true })
})

/** `eess-mermaid <args>` run in `a`: its exit code and all it wrote. */
function inA(...args: string[]): { status: number | null; out: string } {
  // The terminal's format by name: where the environment says GitHub Actions, `check` picks `github`.
  const format = args[0] === 'check' ? ['--format', 'terminal'] : []
  const r = spawnSync(process.execPath, [BIN, ...args, ...format], {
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
    expect(r.out).toContain('1 of 1 rule across 1 file failing')
    expect(r.status).toBe(1)
  })

  it('check reads the second rule file from where it began, after the first moved the process', () => {
    const r = inA('check', 'mover.rules.ts', 'plain.rules.ts')
    expect(r.out).toContain('Extra')
    expect(r.out).toContain('1 of 2 rules across 2 files failing')
    expect(r.status).toBe(1)
  })

  it("check reads the config's rule files from where it began", () => {
    const r = inA('check')
    expect(r.out).toContain('1 of 2 rules across 2 files failing')
    expect(r.status).toBe(1)
  })
})

describe('the command line stands in the folder the run began in for each rule file (bug 0971)', () => {
  it("the second rule file's diagram('d.mmd') is the run's folder's", () => {
    const r = inA('check', 'review-mover.rules.ts', 'review-plain.rules.ts')
    expect(r.out).toContain('Extra')
    expect(r.out).toContain('1 of 2 rules across 2 files failing')
    expect(r.status).toBe(1)
  })
})
