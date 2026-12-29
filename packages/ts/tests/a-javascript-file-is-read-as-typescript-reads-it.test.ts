import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import type { SourceFile } from 'ts-morph'
import {
  call,
  definePredicate,
  functions,
  jsxElements,
  modules,
  project,
  slices,
} from '../src/index.js'
import { resetProjectCache } from '../src/core/project.js'

/**
 * Bug 1164: TypeScript reads JSX in every JavaScript file, and types too (Flow's, `import type`). The
 * engine read plain JavaScript there, stopped at the first tag, and judged the file as an empty one, so
 * every rule passed over it. What is expected is 0.16.0's.
 */
const PAGE = `import { Shell } from '../b/shell'
import { helper } from 'library'
export default function Page(props) {
  eval('1')
  return <Shell onClick={() => eval('2')}>{helper(props)}</Shell>
}
export const twin = (a) => {
  const b = a + 1
  const c = b * 2
  return c - a
}
`
const SHELL = `import Page from '../a/page'
export function Shell({ children }) {
  return <main>{children}{Page.name}</main>
}
export const other = (a) => {
  const b = a + 1
  const c = b * 2
  return c - a
}
`
/** The same page with a type in it, which only TypeScript's parser takes in a JavaScript file. */
const TYPED = PAGE.replace('Page(props)', 'Page(props: ?Props): Element')
const KINDS: Record<string, [extension: string, page: string]> = {
  'JSX in a .js file': ['js', PAGE],
  'JSX in a .mjs file': ['mjs', PAGE],
  'JSX in a .cjs file': ['cjs', PAGE],
  'JSX and types in a .js file': ['js', TYPED],
  'a .jsx file': ['jsx', PAGE],
}

let dir = ''
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), 'eess-1164-'))
  for (const [kind, [extension, page]] of Object.entries(KINDS)) {
    const files = { 'a/page': page, 'b/shell': SHELL }
    for (const [name, text] of Object.entries(files)) {
      const imports =
        extension === 'js' || extension === 'jsx'
          ? text
          : text.replaceAll(/'(\.\.[^']*)'/g, `'$1.${extension}'`)
      mkdirSync(join(dir, kind, 'src', name, '..'), { recursive: true })
      writeFileSync(join(dir, kind, 'src', `${name}.${extension}`), imports)
    }
    const compilerOptions = {
      allowJs: true,
      jsx: 'preserve',
      module: 'esnext',
      moduleResolution: 'bundler',
      noEmit: true,
    }
    const config = JSON.stringify({ compilerOptions, include: ['src'] })
    writeFileSync(join(dir, kind, 'tsconfig.json'), config)
  }
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))
afterEach(() => resetProjectCache())

describe.each(Object.keys(KINDS))('%s', (kind) => {
  const p = () => project(join(dir, kind, 'tsconfig.json'))
  const files = (found: readonly { file: string }[]) =>
    found.map((v) => basename(v.file).split('.')[0]).sort()

  it('is searched for calls, and its functions and elements are held', () => {
    const found = modules(p()).should().notContain(call('eval')).violations()
    expect(files(found)).toEqual(['page', 'page'])
    const names = functions(p())
      .subjects()
      .map((f) => f.getName())
    expect(names.sort()).toEqual(['Page', 'Shell', 'other', 'twin'])
    const tags = jsxElements(p())
      .subjects()
      .map((e) => e.getName())
    // `jsxElements()` is of `.jsx` and `.tsx` files, by its page.
    expect(tags.sort()).toEqual(kind === 'a .jsx file' ? ['Shell', 'main'] : [])
  })

  it('is held to the rules over imports, layers and cycles', () => {
    const imports = modules(p()).should().notImportFrom('library').violations()
    expect(files(imports)).toEqual(['page'])
    const cycle = slices(p()).matching('src/*/').should().beFreeOfCycles().violations()
    expect(files(cycle)).toEqual(['page', 'shell'])
  })

  it('is handed to a function of one’s own', () => {
    let seen: string[] = []
    const holds = definePredicate<SourceFile>('hold an element', (f) => {
      seen = [...seen, ...f.getDescendants().map((n) => n.getKindName())]
      return f.getFullText().includes('</')
    })
    expect(files(modules(p()).that().satisfy(holds).should().notExist().violations())).toEqual([
      'page',
      'shell',
    ])
    expect(seen.filter((name) => name === 'JsxElement')).toHaveLength(2)
  })
})
