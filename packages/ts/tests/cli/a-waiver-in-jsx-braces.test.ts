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
  message: string
  suggestion: string | null
}
const isFound = (v: unknown): v is Found =>
  typeof v === 'object' &&
  v !== null &&
  'ruleId' in v &&
  'file' in v &&
  'message' in v &&
  'suggestion' in v
/** Whether it is said of a comment that is read as a waiver and waives nothing (ADR-028). */
const leftOver = (v: Found): boolean => v.message.startsWith('This waiver waives nothing')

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
/** The rules that judge a file of `extension`: `jsxElements()` reads no `.js` file. */
const judging = (extension: string): string[] =>
  extension === 'js' ? ['x/no-bad'] : ['x/no-bad', 'x/no-button']
/** Each form in a file of its own, its waiver naming the rules that judge it: one of another waives nothing. */
const named = (forms: Record<string, string>, extension: string): Record<string, string> =>
  Object.fromEntries(
    Object.entries(forms).map(([form, text]) => [
      `${form.replaceAll(' ', '-')}.${extension}`,
      text.replaceAll('x/no-bad, x/no-button', judging(extension).join(', ')),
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
    const rules = judging(extension)
    const where = (of: Found[]) => of.map((v) => `${path.basename(v.file)} ${v.ruleId}`).sort()
    expect(where(found.filter((v) => !leftOver(v)))).toEqual(
      Object.keys(files)
        .flatMap((file) => rules.map((rule) => `${file} ${rule}`))
        .sort(),
    )
    // The one that is a waiver, over a line with no finding, is told so. The others are none, and no word is said of them.
    expect(where(found.filter(leftOver))).toEqual(
      rules.map((rule) => `two-lines-above.${extension} ${rule}`),
    )
  })

  it('one that waives nothing is told what to do, and each way out is green', () => {
    const waiver = '{/* eess-exclude x/no-button: legacy */}'
    const { status, found } = check({
      'page.tsx': page(waiver, '<p>one</p>', '<button />'),
    })
    expect(status).toBe(1)
    expect(found.filter((v) => !leftOver(v)).map((v) => v.ruleId)).toEqual(['x/no-button'])
    expect(found.filter(leftOver).map((v) => v.suggestion ?? '')).toEqual([
      expect.stringMatching(
        /^Remove the comment; or, if it is one line away from what it is to waive, move it\. .*write an entry in the `\.excluding\(…\)` of the rule that has the finding, in place of the comment\./,
      ),
    ])
    // Moved over what it is to waive.
    expect(check({ 'page.tsx': page('<p>one</p>', waiver, '<button />') }).status).toBe(0)
    // Removed, braces and all, with the finding mended.
    expect(check({ 'page.tsx': page('<p>one</p>') }).status).toBe(0)
    // An entry in its place, which takes the rule's one finding: the rule says so (bug 0233).
    const rules = path.join(dir, 'arch.rules.js')
    const told = fs.readFileSync(rules, 'utf8')
    const entry = ".excluding(/page\\.tsx/).expectAllExcluded().rule({ id: 'x/no-button' })"
    fs.writeFileSync(rules, told.replace(".rule({ id: 'x/no-button' })", entry))
    expect(check({ 'page.tsx': page('<p>one</p>', '<button />') }).status).toBe(0)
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
