import { afterEach, describe, expect, it, vi } from 'vitest'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { jsxText, modules, project } from '../../src/index.js'

/**
 * Bug 1120: a page's list of exclusions excuses the finding of its own example. An entry that matches
 * nothing is an error of its rule (ADR-028 clause 6), so a page that shows one is red when copied.
 * Each list is read from its page, and judged over a project laid out as the example says.
 */

const DOCS = path.resolve(import.meta.dirname, '../../../../docs')

const created: string[] = []

afterEach(() => {
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** The patterns of each `.excluding(/…/)` on the page that names `file`, as written there. */
function listsNaming(page: string, file: string): RegExp[] {
  const text = fs.readFileSync(path.join(DOCS, page), 'utf8')
  const written = [...text.matchAll(/^\s*\.excluding\(\/(.+)\/\)/gm)].map((m) => m[1] ?? '')
  return written.filter((source) => source.includes(file)).map((source) => new RegExp(source))
}

function app(files: Readonly<Record<string, string>>): string {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-docs-excluding-')))
  created.push(dir)
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    fs.writeFileSync(path.join(dir, name), text)
  }
  const tsconfig = path.join(dir, 'tsconfig.json')
  const compilerOptions = { strict: true, jsx: 'preserve' }
  fs.writeFileSync(tsconfig, JSON.stringify({ compilerOptions, include: ['src'] }))
  return tsconfig
}

/** The file each finding is in, by its name; a finding of the rule's own list is in none, and is named by the entry. */
const named = (found: readonly { file: string; element: string }[]) =>
  found.map((v) => (v.file === '' ? v.element : path.basename(v.file)))

describe("a page's list of exclusions excuses the finding of its own example", () => {
  it.each([
    ['violation-reporting.md', 1],
    ['migrating-to-1.0.md', 2],
  ])('the allow-list of docs/%s', (page, lists) => {
    const p = project(
      app({
        'src/legacy/old.ts': 'export const old = 1\n',
        'src/legacy-bridge.ts': "export { old } from './legacy/old'\n",
      }),
    )
    const rule = () =>
      modules(p).that().resideInFolder('src/**').should().notImportFrom('**/legacy/**')
    // The example finds something, or the list would excuse nothing here for another reason.
    expect(named(rule().violations())).toEqual(['legacy-bridge.ts'])
    const patterns = listsNaming(page, 'legacy-bridge')
    expect(patterns).toHaveLength(lists)
    for (const pattern of patterns) {
      expect(named(rule().excluding(pattern).expectAllExcluded().violations())).toEqual([])
    }
    // The form the pages showed until bug 1120: the finding stays, and the entry is one more.
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
    const asShown = rule().excluding('src/legacy-bridge.ts').violations()
    expect(named(asShown)).toEqual(['legacy-bridge.ts', "'src/legacy-bridge.ts'"])
    spy.mockRestore()
  })

  it('the exception of docs/what-to-check.md', () => {
    const p = project(
      app({ 'src/components/Icon.tsx': 'export const Icon = () => <span>x</span>\n' }),
    )
    const rule = () =>
      modules(p).that().resideInFolder('src/components/**').should().notContain(jsxText())
    expect(named(rule().violations())).toEqual(['Icon.tsx'])
    const patterns = listsNaming('what-to-check.md', 'Icon')
    expect(patterns).toHaveLength(1)
    for (const pattern of patterns) {
      expect(named(rule().excluding(pattern).expectAllExcluded().violations())).toEqual([])
    }
  })
})
