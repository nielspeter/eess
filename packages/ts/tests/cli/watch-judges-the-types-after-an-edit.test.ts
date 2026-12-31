import { spawn } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'

/**
 * `check --watch` judged a type by the program of its first run: a rule on what a function returns
 * said `✓` over the edit that broke it, while the same command run anew reported it (bug 1172).
 *
 * The command itself, in a process of its own. The rule file holds the type it was handed, and by it
 * the program, so the garbage collector does not decide what the second run reads; and the files are
 * two seconds old before the first run, since the program of one just written is made again whatever
 * changed.
 */
const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const EESS = path.resolve(import.meta.dirname, '../../dist/index.js')
let dir = ''

beforeAll(async () => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-watch-types-')))
  fs.mkdirSync(path.join(dir, 'src'))
  const write = (file: string, text: string): void => fs.writeFileSync(path.join(dir, file), text)
  write('package.json', '{"type":"module"}')
  write(
    'tsconfig.json',
    '{"compilerOptions":{"module":"esnext","moduleResolution":"bundler","types":[]},"include":["src"]}',
  )
  write('src/a.ts', "import { b } from './b.js'\nexport function a() { return b }\n")
  write('src/b.ts', 'export const b: number = 1\n')
  write(
    'arch.rules.mjs',
    `import { defineCondition, functions, matching, project } from ${JSON.stringify(EESS)}
globalThis.held ??= []
const holds = defineCondition('is held', (fns) => {
  for (const f of fns) globalThis.held.push(f.getReturnType())
  return []
})
export default [
  functions(project('tsconfig.json')).should().satisfy(holds).rule({ id: 'watch/holds' }),
  functions(project('tsconfig.json'))
    .should()
    .haveReturnTypeMatching(matching(/^number$/))
    .rule({ id: 'watch/returns-a-number' }),
]
`,
  )
  await new Promise((done) => setTimeout(done, 2100))
})

afterAll(() => {
  fs.rmSync(dir, { recursive: true, force: true })
})

describe('check --watch, and a type that comes from the file edited (bug 1172)', () => {
  it('reports the rule the edit broke', { timeout: 60_000 }, async () => {
    // `--format terminal`: on CI the default is GitHub's, which writes nothing for a clean run.
    const args = [BIN, 'check', 'arch.rules.mjs', '--watch', '--format', 'terminal']
    const child = spawn(process.execPath, args, {
      cwd: dir,
      env: { ...process.env, NO_COLOR: '1' },
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    let said = ''
    /** What it has written once `text` is in it `times` times; what it wrote until it ended or 25 s passed, else. */
    const until = (text: string, times: number): Promise<string> =>
      new Promise((done) => {
        const over = (): void => {
          clearTimeout(timer)
          clearInterval(poll)
          done(said)
        }
        const timer = setTimeout(over, 25_000)
        const poll = setInterval(() => {
          if (said.split(text).length > times || child.exitCode !== null) over()
        }, 25)
      })
    for (const stream of [child.stdout, child.stderr])
      stream.setEncoding('utf8').on('data', (text: string) => {
        said += text
      })
    try {
      const first = await until('Watching for changes...', 1)
      expect(first).toContain('2 rules across 1 file · 0 failing')
      said = ''
      // Saved until it is seen: the command says that it watches just before it does.
      const save = (): void =>
        fs.writeFileSync(path.join(dir, 'src/b.ts'), "export const b: string = 'two'\n")
      save()
      const again = setInterval(() => {
        if (said.includes('Change detected')) clearInterval(again)
        else save()
      }, 1000)
      const second = await until('Watching for changes...', 1).finally(() => clearInterval(again))
      expect(second).toContain('Change detected: b.ts')
      expect(second).toContain("a has return type 'string'")
      expect(second).toContain('1 of 2 rules failing')
    } finally {
      child.kill()
    }
  })
})
