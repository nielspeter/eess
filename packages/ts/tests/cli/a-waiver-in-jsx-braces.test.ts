import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

/**
 * Bug 1171: a waiver between two JSX tags is written `{/* eess-exclude … *\/}`, the one comment JSX has
 * there. eess read `// …` alone, so such a waiver waived nothing, and no word was said of it. Driven
 * through the BUILT command line, one file a form.
 */

const BIN = path.resolve(import.meta.dirname, '../../dist/cli/bin.js')
const BOTH = 'eess-exclude x/no-bad, x/no-button: why'
const BUTTON = '<button onClick={() => bad()} />'
/** A page whose `<main>` holds `lines`. */
const page = (...lines: string[]): string =>
  `export const Page = () => (\n  <main>\n    ${lines.join('\n    ')}\n  </main>\n)\n`

const READ: Record<string, string> = {
  'before an element': page(`{/* ${BOTH} */}`, BUTTON),
  'between two elements': page('<p>one</p>', `{/* ${BOTH} */}`, BUTTON, '<p>two</p>'),
  'beside text with quotes': page("<p>Don't: it's `one</p>", `{/* ${BOTH} */}`, BUTTON),
  'behind a closing tag': page(`<p>one</p> {/* ${BOTH} */}`, BUTTON),
  'behind a tag that closes itself': page(`<p id={'a'} /> {/* ${BOTH} */}`, BUTTON),
  'on a line of its own in the comment': page('{/*', `  ${BOTH}`, '*/}', BUTTON),
  'with a reason over two lines': page(`{/* ${BOTH},`, 'and more of it */}', BUTTON),
  'a region': page(
    `{/* ${BOTH.replace('exclude', 'exclude-start')} */}`,
    '<p>one</p>',
    BUTTON,
    '{/* eess-exclude-end */}',
  ),
}
const NOT_READ: Record<string, string> = {
  'no waiver': page(BUTTON),
  'two lines above': page(`{/* ${BOTH} */}`, '<p>one</p>', BUTTON),
  'text on the page': page(`// ${BOTH}`, BUTTON),
  'a comment that speaks of one': page(`{/* write ${BOTH} */}`, BUTTON),
  'a string': page(`{'{/* ${BOTH} */}'}`, BUTTON),
  'a rule of another id': page('{/* eess-exclude x/other: why */}', BUTTON),
}

let dir = ''
beforeEach(() => {
  dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1171-')))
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
    "import { call, functions, jsxElements, project } from '@nielspeter/eess-ts'\n" +
      "const p = project('tsconfig.json')\n" +
      'export default [\n' +
      "  functions(p).should().notContain(call('bad')).rule({ id: 'x/no-bad' }),\n" +
      "  jsxElements(p).that().areHtmlElements('button').should().notExist().rule({ id: 'x/no-button' }),\n" +
      ']\n',
  )
})
afterEach(() => fs.rmSync(dir, { recursive: true, force: true }))

interface Found {
  ruleId: string
  file: string
  suggestion: string | null
}
const isFound = (v: unknown): v is Found =>
  typeof v === 'object' && v !== null && 'ruleId' in v && 'file' in v && 'suggestion' in v

/** What `eess-ts check` finds in `files`, each written under its name: the rules by file, in order. */
function check(files: Record<string, string>): { status: number | null; found: Found[] } {
  for (const [name, text] of Object.entries(files)) {
    fs.writeFileSync(path.join(dir, 'src', name), text)
  }
  const r = spawnSync(process.execPath, [BIN, 'check', 'arch.rules.js', '--format', 'json'], {
    cwd: dir,
    encoding: 'utf8',
  })
  const report: unknown = JSON.parse(r.stdout)
  const violations =
    typeof report === 'object' && report !== null && 'violations' in report ? report.violations : []
  if (!Array.isArray(violations) || !violations.every(isFound)) throw new Error(r.stdout)
  return { status: r.status, found: violations }
}
const named = (forms: Record<string, string>, extension: string): Record<string, string> =>
  Object.fromEntries(
    Object.entries(forms).map(([form, text]) => [
      `${form.replaceAll(' ', '-')}.${extension}`,
      text,
    ]),
  )

describe('eess-ts: a waiver in the braces of JSX (bug 1171)', () => {
  it.each(['tsx', 'jsx', 'js'])('waives the line after its comment, in a .%s file', (extension) => {
    expect(check(named(READ, extension))).toEqual({ status: 0, found: [] })
  })

  it.each(['tsx', 'jsx', 'js'])('and nothing else is one, in a .%s file', (extension) => {
    const files = named(NOT_READ, extension)
    const { status, found } = check(files)
    expect(status).toBe(1)
    // `jsxElements()` reads no `.js` file.
    const rules = extension === 'js' ? ['x/no-bad'] : ['x/no-bad', 'x/no-button']
    const where = found.map((v) => `${path.basename(v.file)} ${v.ruleId}`).sort()
    expect(where).toEqual(
      Object.keys(files)
        .flatMap((file) => rules.map((rule) => `${file} ${rule}`))
        .sort(),
    )
  })

  it('one with no reason is told to write it in braces, and is green when that is done', () => {
    const bare = page('{/* eess-exclude x/no-button */}', '<button />')
    const { status, found } = check({ 'page.tsx': bare })
    expect(status).toBe(1)
    const fix = '{/* eess-exclude x/no-button: <why> */}'
    expect(found.map((v) => v.suggestion ?? '')).toEqual([
      expect.stringContaining(`Add a reason: ${fix}.`),
    ])
    const mended = bare.replace('{/* eess-exclude x/no-button */}', fix.replace('<why>', 'legacy'))
    expect(check({ 'page.tsx': mended }).status).toBe(0)
  })
})
