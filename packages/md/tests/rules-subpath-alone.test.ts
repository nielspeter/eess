// Bug 0711: a function exported from a rules subpath works when that subpath is the only thing a
// caller imports. Run in a process of its own, so no other import has loaded eess-md's root first.
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'

/** What `source` prints, run as a module in a fresh Node process from this package's folder. */
const runAlone = (source: string): string =>
  execFileSync(process.execPath, ['--input-type=module', '-e', source], {
    cwd: import.meta.dirname,
    encoding: 'utf8',
    timeout: 30_000,
  }).trim()

describe('a rules subpath imported alone (bug 0711)', () => {
  it("rules/ledger's findState answers without the package root imported first", () => {
    const said = runAlone(
      "const { findState } = await import('@nielspeter/eess-md/rules/ledger');" +
        "console.log(JSON.stringify(findState('# A\\n\\n**State:** Done\\n')))",
    )
    expect(JSON.parse(said)).toEqual({ raw: 'Done', line: 3 })
  })
})

// Bug 0715: every entry of eess-md's `exports` map answers a function the engine answers when it is the
// only thing a caller imports. A new entry must be named here, so it cannot ship the defect untested.
describe('each entry of the package imported alone (bug 0715)', () => {
  /** What each entry, imported alone, is asked; what it prints. */
  const asked: Record<string, { source: string; prints: string }> = {
    '.': {
      source:
        "const m = await import('@nielspeter/eess-md');" + "console.log(m.cleanValue('**Done**'))",
      prints: 'Done',
    },
    './rules/ledger': {
      source:
        "const m = await import('@nielspeter/eess-md/rules/ledger');" +
        "console.log(JSON.stringify(m.findState('**State:** Done\\n')))",
      prints: '{"raw":"Done","line":1}',
    },
    // Its one export takes a corpus, which only the root makes: it is asked only to load.
    './rules/adr': {
      source:
        "const m = await import('@nielspeter/eess-md/rules/adr');" +
        'console.log(typeof m.adrEnforcement)',
      prints: 'function',
    },
    './internal': {
      source:
        "const m = await import('@nielspeter/eess-md/internal');" +
        "console.log(JSON.stringify([m.tagIsLanguage('TS', 'ts'), m.unclosedFences('```\\nx\\n'), m.proseText('a\\n```\\nx\\n```\\n', 'code-blocks')]))",
      prints: '[true,[1],"a\\n\\n\\n\\n"]',
    },
  }

  it('names every entry of the exports map', () => {
    const manifest: unknown = JSON.parse(
      readFileSync(join(import.meta.dirname, '..', 'package.json'), 'utf8'),
    )
    const exported: unknown =
      typeof manifest === 'object' && manifest !== null
        ? Reflect.get(manifest, 'exports')
        : undefined
    const entries = typeof exported === 'object' && exported !== null ? Object.keys(exported) : []
    expect(entries.sort()).toEqual(Object.keys(asked).sort())
  })

  for (const [entry, { source, prints }] of Object.entries(asked)) {
    it(`${entry} answers when it is the only import`, () => {
      expect(runAlone(source)).toBe(prints)
    })
  }
})
