import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'

/**
 * `check --watch` ran its rules once and set its watchers after that, so an edit saved meanwhile was
 * seen by no run: its `✓` stood over a file that breaks the rule until the next save (bug 1177).
 *
 * The command itself, in a process of its own. A rule of the first run saves the edit, after the rule
 * it breaks has judged, so no clock decides whether the edit is in time.
 */
const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const EESS = path.resolve(import.meta.dirname, '../../dist/index.js')
let dir = ''

const write = (file: string, text: string): void => fs.writeFileSync(path.join(dir, file), text)

beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-watch-first-')))
  fs.mkdirSync(path.join(dir, 'src'))
  write('package.json', '{"type":"module"}')
  write(
    'tsconfig.json',
    '{"compilerOptions":{"module":"esnext","moduleResolution":"bundler","types":[]},"include":["src"]}',
  )
  write('src/a.ts', 'export class Good {}\n')
})

afterEach(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

/** The rule file: a rule on the names, and one whose first run saves `text` over `file`. */
const rules = (file: string, text: string): string =>
  `import { writeFileSync } from 'node:fs'
import { classes, defineCondition, project } from ${JSON.stringify(EESS)}
const saves = defineCondition('is saved meanwhile', () => {
  if (!globalThis.saved) writeFileSync(${JSON.stringify(file)}, ${JSON.stringify(text)})
  globalThis.saved = true
  return []
})
const p = project('tsconfig.json')
export default [
  classes(p).should().haveNameMatching(/^Good$/).rule({ id: 'watch/good' }),
  classes(p).should().satisfy(saves).rule({ id: 'watch/saves' }),
]
`

/**
 * What `check --watch` has written once `text` is in it, or by its end or 25 s without it. Its stdout and
 * its stderr are one file, so what is read stands in the order it was written in, however late it is read.
 */
async function watched(text: string, ...more: string[]): Promise<string> {
  // `--format terminal`: on CI the default is GitHub's, which writes nothing for a clean run.
  const args = [BIN, 'check', 'arch.rules.mjs', '--watch', '--format', 'terminal', ...more]
  const file = path.join(dir, 'said.txt')
  const both = fs.openSync(file, 'a')
  const child = spawn(process.execPath, args, {
    cwd: dir,
    env: { ...process.env, NO_COLOR: '1' },
    stdio: ['ignore', both, both],
  })
  fs.closeSync(both)
  const said = (): string => fs.readFileSync(file, 'utf8')
  try {
    for (let waited = 0; waited < 25_000 && child.exitCode === null; waited += 25) {
      if (said().includes(text)) break
      await new Promise((done) => setTimeout(done, 25))
    }
    return said()
  } finally {
    child.kill()
  }
}

describe('check --watch, and an edit saved while its first run goes on (bug 1177)', () => {
  it('runs again and reports what the edit broke', { timeout: 60_000 }, async () => {
    write('arch.rules.mjs', rules('src/a.ts', 'export class Bad {}\n'))
    const said = await watched('1 of 2 rules failing')
    expect(said).toContain('Change detected: ')
    const [first, second] = said.split('Change detected: ')
    expect(first).toContain('2 rules across 1 file · 0 failing')
    expect(second).toMatch(/^a\.ts\n/)
    expect(second).toContain('Bad does not have a name matching /^Good$/')
    expect(second).toContain('1 of 2 rules failing')
  })

  it('and where the rule file itself was saved', { timeout: 60_000 }, async () => {
    const text = rules('src/a.ts', '').replace('/^Good$/', '/^Better$/')
    write('arch.rules.mjs', rules('arch.rules.mjs', text))
    const said = await watched('1 of 2 rules failing')
    expect(said).toContain('Change detected: arch.rules.mjs\n')
    expect(said).toContain('Good does not have a name matching /^Better$/')
  })

  it('names the change nowhere before one was made', { timeout: 60_000 }, async () => {
    write('arch.rules.mjs', rules('outside.txt', 'watched by nobody'))
    expect(await watched('Watching for changes...')).toMatch(
      /^eess-ts — watching for changes\n\n\s*✓ eess-ts — 2 rules across 1 file · 0 failing \([^)]+\)\n {2}every rule looked at everything: 1 of 1 classes\n\nWatching for changes\.\.\.\n$/,
    )
  })
})

describe('check --watch, and a first run that ends in an error (bug 1177)', () => {
  it('prints the error, as it does in every later run', { timeout: 60_000 }, async () => {
    write('arch.rules.mjs', rules('outside.txt', 'watched by nobody'))
    write('accepted.json', '{ this is no baseline')
    const said = await watched('Watching for changes...', '--baseline', 'accepted.json')
    expect(said).toMatch(/JSON/)
    expect(said).not.toContain('✓')
  })
})

describe('check --watch, and Ctrl-C while its first run goes on (bug 1177)', () => {
  // The watch's own handler would wait for the run, which holds the event loop until it has judged.
  it('ends at once', { timeout: 60_000 }, async () => {
    write(
      'arch.rules.mjs',
      `import { writeFileSync } from 'node:fs'
writeFileSync('running.txt', '')
for (const until = Date.now() + 20_000; Date.now() < until; );
export default []
`,
    )
    const child = spawn(process.execPath, [BIN, 'check', 'arch.rules.mjs', '--watch'], {
      cwd: dir,
      stdio: 'ignore',
    })
    const ended = new Promise((done) =>
      child.once('exit', (code, signal) => done({ code, signal })),
    )
    while (!fs.existsSync(path.join(dir, 'running.txt')))
      await new Promise((done) => setTimeout(done, 25))
    child.kill('SIGINT')
    expect(await ended).toEqual({ code: null, signal: 'SIGINT' })
  })
})
