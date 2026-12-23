// Bug 0971: a diagram read from a file keeps the folder it was made in. A rule over
// `diagram('d.mmd')` was judged over the `d.mmd` of the folder the process stood in at `.check()`.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { classes, diagram } from '../src/index.js'

const before = process.cwd()
let top = ''
const FOO = 'classDiagram\n  class Foo {\n    <<kernel>>\n  }\n'

beforeAll(() => {
  top = realpathSync(mkdtempSync(join(tmpdir(), 'eess-mermaid-folder-')))
  // `a`'s diagram holds a class without the stereotype, `b`'s is clean, `c` holds none.
  for (const folder of ['a', 'b', 'c']) mkdirSync(join(top, folder))
  writeFileSync(join(top, 'a/d.mmd'), `${FOO}  class Extra\n`)
  writeFileSync(join(top, 'b/d.mmd'), FOO)
})
afterEach(() => process.chdir(before))
afterAll(() => rmSync(top, { recursive: true, force: true }))

/** The findings of a rule over `diagram(input)`, made in `made` and judged in `judged`. */
function findings(input: string, made: string, judged: string): [string, string][] {
  process.chdir(join(top, made))
  const rule = classes(diagram(input)).should().haveStereotype('kernel')
  process.chdir(join(top, judged))
  return rule.violations().map((v) => [v.element, v.file])
}

describe('a diagram read from a file keeps the folder it was made in (bug 0971)', () => {
  it('in the folder it was made in, a finding names the file as it was given', () => {
    expect(findings('d.mmd', 'a', 'a')).toEqual([['Extra', 'd.mmd']])
  })

  it('from a folder with a clean file of the same path, it is judged over its own, shown from there', () => {
    // `d.mmd` would name the clean file of `b`: the path leads back to `a`'s.
    expect(findings('d.mmd', 'a', 'b')).toEqual([['Extra', '../a/d.mmd']])
  })

  it('from a folder with no such file, it is judged over its own', () => {
    expect(findings('d.mmd', 'a', 'c')).toEqual([['Extra', '../a/d.mmd']])
  })

  it('an absolute path is judged as before', () => {
    const file = join(top, 'a/d.mmd')
    expect(findings(file, 'a', 'b')).toEqual([['Extra', file]])
  })

  it('a diagram made after the change of folder answers for the new folder', () => {
    expect(findings('d.mmd', 'b', 'b')).toEqual([])
    expect(findings('d.mmd', 'b', 'a')).toEqual([])
  })

  it("a diagram's own text is judged the same from any folder", () => {
    // In `a` and `b` the text names no file: it is the diagram.
    expect(findings(`${FOO}  class Extra\n`, 'a', 'b').map(([element]) => element)).toEqual([
      'Extra',
    ])
  })
})
