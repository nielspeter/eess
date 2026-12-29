import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bugs 1175, 1174 and 1176: a waiver's comment that a mask hid. Where it hid the end of one region and the
 * start of the next of the same rule, the two were read as one, and a finding between them, which
 * nobody had waived, was waived: exit 0. Driven through the BUILT command line; `bad(2)` is the one
 * call no waiver stands over.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const START = 'eess-exclude-start x/no-bad'
const END = 'eess-exclude-end'

/** Each file, and why a mark of its regions was not read. */
const JOINED: Record<string, [file: string, ...lines: string[]]> = {
  'a glob in a line comment': [
    'a.ts',
    `// ${START}: the first`,
    'bad(1) // as src/*.ts does',
    `// ${END}`,
    'bad(2)',
    `// ${START}: the second`,
    'bad(3) /* c */',
    `// ${END}`,
  ],
  'a glob in a line comment, and the second region in braces': [
    'a.tsx',
    'export function P() {',
    `  // ${START}: the first`,
    '  bad(1) // as src/*.ts does',
    `  // ${END}`,
    '  bad(2)',
    '  return (',
    '    <main>',
    `      {/* ${START}: the second */}`,
    '      <i>{bad(3)}</i>',
    `      {/* ${END} */}`,
    '    </main>',
    '  )',
    '}',
  ],
  'a closing tag before the marks': [
    'a.tsx',
    `// ${START}: the first`,
    `const a = <i>{bad(1)}</i> // ${END}`,
    'bad(2)',
    `const b = <i>x</i> // ${START}: the second`,
    'bad(3)',
    `// ${END}`,
    'export { a, b }',
  ],
  'a tag that closes itself before the marks': [
    'a.jsx',
    `// ${START}: the first`,
    `const a = <i a={bad(1)} /> // ${END}`,
    'bad(2)',
    `const b = <i a="1" /> // ${START}: the second`,
    'bad(3)',
    `// ${END}`,
    'export { a, b }',
  ],
  'the hole of a template': [
    'a.ts',
    `// ${START}: the first`,
    'const a = `${',
    `  bad(1) // ${END}`,
    '}`',
    'bad(2)',
    'const b = `${',
    `  // ${START}: the second`,
    '  bad(3)',
    '}`',
    `// ${END}`,
    'export { a, b }',
  ],
}

let dir = ''
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1175-')))
  fs.mkdirSync(path.join(dir, 'src'))
  fs.mkdirSync(path.join(dir, 'node_modules/@nielspeter'), { recursive: true })
  fs.symlinkSync(
    path.resolve(import.meta.dirname, '../..'),
    path.join(dir, 'node_modules/@nielspeter/eess-ts'),
  )
  fs.writeFileSync(path.join(dir, 'package.json'), '{ "type": "module" }')
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    '{ "compilerOptions": { "allowJs": true, "jsx": "preserve" }, "include": ["src"] }',
  )
  fs.writeFileSync(
    path.join(dir, 'arch.rules.js'),
    "import { call, modules, project } from '@nielspeter/eess-ts'\n" +
      "export default [modules(project('tsconfig.json')).should().notContain(call('bad')).rule({ id: 'x/no-bad' })]\n",
  )
})
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }))

/** The lines `eess-ts check` fails over `lines`, and its exit code. */
function checked(file: string, lines: readonly string[]): { exit: number | null; lines: number[] } {
  fs.writeFileSync(path.join(dir, 'src', file), `${lines.join('\n')}\n`)
  const run = spawnSync('node', [BIN, 'check', 'arch.rules.js', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf-8',
  })
  const said: unknown = JSON.parse(run.stdout)
  const found =
    typeof said === 'object' && said !== null && 'violations' in said ? said.violations : []
  const isAt = (v: unknown): v is { line: number } =>
    typeof v === 'object' && v !== null && 'line' in v && typeof v.line === 'number'
  const at = Array.isArray(found) ? found.filter(isAt).map((v) => v.line) : []
  return { exit: run.status, lines: at }
}

describe('a region ends where its end is written (bugs 1175, 1174 and 1176)', () => {
  it.each(Object.entries(JOINED))('behind %s', (_why, [file, ...lines]) => {
    const between = lines.findIndex((line) => line.trim() === 'bad(2)') + 1
    expect(checked(file, lines)).toEqual({ exit: 1, lines: [between] })
  })

  it('and a waiver of one line is read behind each', () => {
    const waiver = '// eess-exclude x/no-bad: why'
    for (const [file, ...lines] of [
      ['a.ts', '// as src/*.ts does', waiver, 'bad(1) /* c */'],
      ['b.tsx', `export const a = <i>x</i> ${waiver}`, 'bad(1)'],
      ['c.tsx', `export const a = <i a={1} /> ${waiver}`, 'bad(1)'],
      ['d.ts', `export const half = [4].length / 2 ${waiver}`, 'bad(1)'],
      ['e.tsx', 'export const a = <i a={`x ${', `  ${waiver}`, '  bad(1)', '}`} />'],
      ['f.ts', 'export type R = `/api/${string}/*`', waiver, 'bad(1)'],
    ] as const) {
      expect(checked(file, lines), file).toEqual({ exit: 0, lines: [] })
      fs.rmSync(path.join(dir, 'src', file))
    }
  })
})
