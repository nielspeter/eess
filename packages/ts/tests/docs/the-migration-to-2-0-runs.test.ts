/**
 * docs/migrating-to-2.0.md: its rule files are run by `eess-ts check` over the projects it tells of, and each line it
 * shows of a run is one that the run says. Its Python half is run by `packages/py/tests/test_docs.py`.
 */
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { repoRoot } from '../roots.js'

const page = fs.readFileSync(path.join(repoRoot, 'docs/migrating-to-2.0.md'), 'utf8')
const BIN = path.join(repoRoot, 'packages/ts/dist/cli/bin.js')
const TSC = path.join(repoRoot, 'node_modules/typescript/bin/tsc')

const section = (heading: string): string =>
  page.split(`\n## ${heading}\n`)[1]?.split('\n## ')[0] ?? ''
const fences = (text: string, language: string): string[] =>
  [...text.matchAll(new RegExp(`^\`\`\`${language}\\n([\\s\\S]*?)^\`\`\`$`, 'gm'))].map(
    (m) => m[1] ?? '',
  )
/** The one fence of `language` in `text` that begins with `mark`. */
function only(text: string, language: string, mark: string): string {
  const [found, ...more] = fences(text, language).filter((fence) =>
    fence.trimStart().startsWith(mark),
  )
  if (found === undefined || more.length > 0) throw new Error(`not one ${language} with ${mark}`)
  return found
}

let dir = ''
beforeAll(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-page-2-')))
  write('package.json', '{ "type": "module" }')
  const scope = path.join(dir, 'node_modules/@nielspeter')
  fs.mkdirSync(scope, { recursive: true })
  fs.symlinkSync(path.join(repoRoot, 'packages/ts'), path.join(scope, 'eess-ts'))
})
afterAll(() => fs.rmSync(dir, { recursive: true, force: true }))

function write(file: string, text: string): void {
  fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true })
  fs.writeFileSync(path.join(dir, file), text)
}
function tsconfig(file: string, include: string[]): void {
  const compilerOptions = {
    module: 'nodenext',
    target: 'es2024',
    strict: true,
    skipLibCheck: true,
    types: [],
  }
  write(file, JSON.stringify({ compilerOptions, include }))
}
function run(
  cwd: string,
  script: string,
  ...args: string[]
): { status: number | null; said: string } {
  const ran = spawnSync(process.execPath, [script, ...args], {
    cwd: path.join(dir, cwd),
    encoding: 'utf8',
    env: { ...process.env, NO_COLOR: '1' },
  })
  return { status: ran.status, said: ran.stdout + ran.stderr }
}
// The format is said: on GitHub's runners a run without one writes annotations.
const check = (cwd: string, rules: string) => run(cwd, BIN, 'check', rules, '--format', 'terminal')
const typed = () => run('', TSC, '--noEmit', '-p', 'tsconfig.rules.json')

/** Each line that the page shows is a line of the run, and where the page cuts it with `…`, a part of one. */
function expectSaid(shown: string, said: string): void {
  const timed = (text: string): string => text.replace(/\(\d+(\.\d+)?m?s\)/, '(T)')
  const lines = said.split('\n').map(timed)
  for (const line of shown.split('\n').filter((l) => l !== '')) {
    const part = timed(line).replace(/ ?…$/, '')
    const there = line.endsWith('…') ? lines.some((l) => l.includes(part)) : lines.includes(part)
    expect(there, `the run does not say: ${line}\n\n${said}`).toBe(true)
  }
}

describe('docs/migrating-to-2.0.md: what the errors look like', () => {
  const text = section('What the errors look like')
  const [ours = ''] = text.split('\nThe same in Python:\n')
  const rules = only(text, 'ts', '// arch.rules.ts')
  const mended = rules.replace(/^ +\.excluding\(.*\n/m, only(text, 'ts', '.excluding('))
  const comment = only(text, 'ts', '// eess-exclude')
  const orders =
    "import { orders } from '../service.js'\nexport const page = (): string => orders().join()\n"

  beforeAll(() => {
    tsconfig('tsconfig.json', ['src'])
    tsconfig('tsconfig.rules.json', ['arch.rules.ts'])
    write('src/db/orders.ts', 'export const allOrders = (): string[] => []\n')
    write(
      'src/service.ts',
      "import { allOrders } from './db/orders.js'\nexport const orders = (): string[] => allOrders()\n",
    )
    write('src/web/orders.ts', comment + orders)
    write(
      'src/web/report.ts',
      "import { orders } from '../service.js'\nexport const report = (): number => orders().length\n",
    )
    write(
      'src/web/admin.ts',
      "import { allOrders } from '../db/orders.js'\nexport const admin = (): string[] => allOrders()\n",
    )
    write('arch.rules.ts', rules)
  })

  it('says the two errors as the page shows them, and nothing of the entry that is in use', () => {
    const ran = check('', 'arch.rules.ts')
    expect(ran.status).toBe(1)
    expectSaid(only(ours, 'text', 'This exclusion excludes nothing'), ran.said)
    expect(ran.said).not.toContain('admin')
  })

  it('has the type checker ask for the reason', () => {
    const ran = typed()
    expect(ran.status).not.toBe(0)
    expect(ran.said.trim()).toBe(only(ours, 'text', 'arch.rules.ts(').trim())
  })

  it('is green without the comment and the entry, and with a plain entry', () => {
    write('arch.rules.ts', mended.replace(', silent }', ' }'))
    write('src/web/orders.ts', orders)
    expect(typed()).toEqual({ status: 0, said: '' })
    expect(check('', 'arch.rules.ts').status).toBe(0)
  })

  it('shows by the number it examined that the rule looks at too little', () => {
    const moved = section('The entry is right, and the rule looks at too little')
    const chain = only(moved, 'ts', 'modules(p)').replace(/^/gm, '  ').trimEnd()
    const narrow = rules
      .replace(/^ {2}modules\(p\)[\s\S]*?\n(?= {4}\.expectAllExcluded)/m, `${chain}\n`)
      .replace(', silent }', ' }')
    fs.rmSync(path.join(dir, 'src/web/admin.ts'))
    write(
      'src/web/admin/page.ts',
      "import { allOrders } from '../../db/orders.js'\nexport const admin = (): string[] => allOrders()\n",
    )
    write('arch.rules.ts', narrow)
    const ran = check('', 'arch.rules.ts')
    expect(ran.status).toBe(1)
    expectSaid(only(moved, 'text', 'Either the rule'), ran.said)

    // Without the entry, over the same selection, nothing is said of the page that reads the database.
    write('arch.rules.ts', narrow.replace(/^ +\.excluding\(.*\n +\.expectAllExcluded\(\)\n/m, ''))
    expect(check('', 'arch.rules.ts').status).toBe(0)

    write(
      'arch.rules.ts',
      narrow.replace("resideInFile('src/web/*.ts')", "resideInFolder('src/web/**')"),
    )
    const wide = check('', 'arch.rules.ts')
    expect(wide.status).toBe(0)
    expect(wide.said).toContain('looked at 3 of 5 modules')
  })
})

describe('docs/migrating-to-2.0.md: one list for several packages', () => {
  const text = section('One list for several packages')
  const each = only(text, 'ts', '// each.rules.ts')

  beforeAll(() => {
    for (const name of ['api', 'web']) {
      tsconfig(`${name}/tsconfig.json`, ['src'])
      write(`${name}/src/main.ts`, 'export const start = (): void => {}\n')
    }
    write(
      'api/src/worker.ts',
      "import { DatabaseSync } from 'node:sqlite'\nexport { DatabaseSync }\n",
    )
    write('each.rules.ts', each)
    write('all.rules.ts', only(text, 'ts', '// all.rules.ts'))
  })

  it('is red where the package has no worker', () => {
    expect(check('api', '../each.rules.ts').status).toBe(0)
    const web = check('web', '../each.rules.ts')
    expect(web.status).toBe(1)
    expectSaid(only(text, 'text', 'This exclusion excludes nothing'), web.said)
  })

  it('is green in one run over both, until neither has a worker', () => {
    expect(check('', 'all.rules.ts').status).toBe(0)
    const worker = path.join(dir, 'api/src/worker.ts')
    const held = fs.readFileSync(worker, 'utf8')
    fs.rmSync(worker)
    const gone = check('', 'all.rules.ts')
    write('api/src/worker.ts', held)
    expect(gone.status).toBe(1)
    expect(gone.said).toContain('This exclusion excludes nothing: /\\/worker\\.ts$/')
  })

  it('is green in each where the entry is declared, and the type checker takes the reason', () => {
    const declared = each
      .replace(/^ +\.excluding\(.*\n/m, only(text, 'ts', '.excluding(silent('))
      .replace('project }', 'project, silent }')
    write('each.rules.ts', declared)
    expect(check('api', '../each.rules.ts').status).toBe(0)
    expect(check('web', '../each.rules.ts').status).toBe(0)
    tsconfig('tsconfig.rules.json', ['each.rules.ts'])
    expect(typed()).toEqual({ status: 0, said: '' })
  })
})
