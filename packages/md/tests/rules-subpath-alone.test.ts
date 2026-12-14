// Bug 0711: a function exported from a rules subpath works when that subpath is the only thing a
// caller imports. Run in a process of its own, so no other import has loaded eess-md's root first.
import { execFileSync } from 'node:child_process'
import { describe, expect, it } from 'vitest'

/** What `source` prints, run as a module in a fresh Node process from this package's folder. */
const runAlone = (source: string): string =>
  execFileSync(process.execPath, ['--input-type=module', '-e', source], {
    cwd: import.meta.dirname,
    encoding: 'utf8',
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
