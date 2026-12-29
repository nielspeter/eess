import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

/**
 * `check --watch` set its watchers after its first run, so an edit saved meanwhile was seen by no run
 * (bug 1177; eess-ts's test of the same name). A rule of the first run saves the edit, after the rule it
 * breaks has judged, so no clock decides whether the edit is in time.
 */
const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const EESS = path.resolve(import.meta.dirname, '../../dist/index.js')
let dir = ''

beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-watch-first-')))
  fs.mkdirSync(path.join(dir, 'src'))
  const write = (file: string, text: string): void => fs.writeFileSync(path.join(dir, file), text)
  write('package.json', '{"type":"module"}')
  write('src/a.mmd', 'classDiagram\n  class Good\n')
  write(
    'mermaid.rules.mjs',
    `import { writeFileSync } from 'node:fs'
import { classes, defineCondition, diagram } from ${JSON.stringify(EESS)}
const saves = defineCondition('is saved meanwhile', () => {
  if (!globalThis.saved) writeFileSync('src/a.mmd', 'classDiagram\\n  class Bad\\n')
  globalThis.saved = true
  return []
})
const d = diagram('src/a.mmd')
export default [
  classes(d).that().haveNameMatching(/^Bad$/).should().notExist().rule({ id: 'watch/no-bad' }),
  classes(d).should().satisfy(saves).rule({ id: 'watch/saves' }),
]
`,
  )
})

afterEach(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

describe('check --watch, and an edit saved while its first run goes on (bug 1177)', () => {
  it('runs again and reports what the edit broke', { timeout: 60_000 }, async () => {
    // `--format terminal`: on CI the default is GitHub's, which writes nothing for a clean run.
    const args = [BIN, 'check', 'mermaid.rules.mjs', '--watch', '--format', 'terminal']
    // Its stdout and its stderr are one file: what is read stands in the order it was written in.
    const file = path.join(dir, 'said.txt')
    const both = fs.openSync(file, 'a')
    const child = spawn(process.execPath, args, {
      cwd: dir,
      env: { ...process.env, NO_COLOR: '1' },
      stdio: ['ignore', both, both],
    })
    fs.closeSync(both)
    let said = ''
    try {
      for (let waited = 0; waited < 25_000 && child.exitCode === null; waited += 25) {
        said = fs.readFileSync(file, 'utf8')
        if (said.includes('1 of 2 rules across 1 file failing')) break
        await new Promise((done) => setTimeout(done, 25))
      }
    } finally {
      child.kill()
    }
    expect(said).toContain('Change detected: ')
    const [first, second] = said.split('Change detected: ')
    expect(first).toContain('2 rules across 1 file · 0 failing')
    expect(second).toMatch(/^a\.mmd\n/)
    expect(second).toContain('watch/no-bad')
    expect(second).toContain('1 of 2 rules across 1 file failing')
  })
})
