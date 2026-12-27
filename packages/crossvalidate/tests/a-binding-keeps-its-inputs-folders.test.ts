// Bug 0971: a binding judges its inputs by the calls that made them, and each input keeps the
// folder it was made in. A binding over a diagram, a project or a feature set made from a relative
// path was judged over the files of the folder the process stood in when it ran.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { project, resetProjectCache } from '@nielspeter/eess-ts'
import { diagram } from '@nielspeter/eess-mermaid'
import { corpus } from '@nielspeter/eess-md'
import { features } from '@nielspeter/eess-gherkin'
import { diagramMatchesCode } from '../src/mermaid-ts.js'
import { scenarioCitationsResolve } from '../src/md-gherkin.js'

const before = process.cwd()
let top = ''
const write = (path: string, text: string): void => {
  mkdirSync(join(top, path, '..'), { recursive: true })
  writeFileSync(join(top, path), text)
}

beforeAll(() => {
  top = realpathSync(mkdtempSync(join(tmpdir(), 'eess-crossval-folder-')))
  for (const folder of ['a', 'b']) {
    write(`${folder}/tsconfig.json`, JSON.stringify({ include: ['src'] }))
    write(`${folder}/src/x.ts`, 'export class Foo {}\n')
    write(`${folder}/stories/s.md`, "The story: `g/x.feature` 'two'\n")
  }
  // `a` drifts: its diagram holds a class the code does not, and its feature lacks the cited scenario.
  write('a/d.mmd', 'classDiagram\n  class Foo\n  class Extra\n')
  write('b/d.mmd', 'classDiagram\n  class Foo\n')
  write('a/g/x.feature', 'Feature: F\n  Scenario: one\n    Given x\n')
  write('b/g/x.feature', 'Feature: F\n  Scenario: two\n    Given x\n')
  mkdirSync(join(top, 'c'))
  // `d` holds a clean story of the same path as `a`'s, and no feature.
  write('d/stories/s.md', "The story: `g/x.feature` 'one'\n")
})
afterEach(() => {
  process.chdir(before)
  resetProjectCache()
})
afterAll(() => rmSync(top, { recursive: true, force: true }))

/** The messages of a binding whose inputs are made in `made`, run in `judged`. */
function matches(made: string, judged: string): string[] {
  process.chdir(join(top, made))
  const d = diagram('d.mmd')
  const p = project('tsconfig.json')
  process.chdir(join(top, judged))
  return diagramMatchesCode(d, p, { report: 'return' }).map((v) => v.message)
}
function citations(made: string, judged: string): string[] {
  process.chdir(join(top, made))
  const c = corpus({ roots: ['stories/**'] })
  const s = features({ roots: ['g/*.feature'] })
  process.chdir(join(top, judged))
  return scenarioCitationsResolve(c, s, { report: 'return' }).map((v) => v.message)
}
const EXTRA = [expect.stringMatching(/"Extra"/)]
const TWO = [expect.stringMatching(/'two'.*no such scenario/)]

describe("a binding's inputs keep the folders they were made in (bug 0971)", () => {
  it('diagramMatchesCode over a diagram and a project made in another folder judges that folder', () => {
    expect(matches('a', 'a')).toEqual(EXTRA)
    expect(matches('a', 'b')).toEqual(EXTRA)
    expect(matches('a', 'c')).toEqual(EXTRA)
  })

  it('diagramMatchesCode over inputs made after the change of folder answers for the new folder', () => {
    expect(matches('b', 'b')).toEqual([])
    expect(matches('b', 'a')).toEqual([])
  })

  it('diagramMatchesCode over inputs made in two folders judges each in its own', () => {
    process.chdir(join(top, 'a'))
    const d = diagram('d.mmd')
    process.chdir(join(top, 'b'))
    const p = project('tsconfig.json')
    process.chdir(join(top, 'c'))
    expect(diagramMatchesCode(d, p, { report: 'return' }).map((v) => v.message)).toEqual(EXTRA)
  })

  it('scenarioCitationsResolve over a corpus and a feature set made in another folder judges that folder', () => {
    expect(citations('a', 'a')).toEqual(TWO)
    expect(citations('a', 'b')).toEqual(TWO)
    expect(citations('a', 'c')).toEqual(TWO)
  })

  it('scenarioCitationsResolve reads the corpus of the folder it was made in, with a cwd and without', () => {
    for (const options of [{ roots: ['stories/**'] }, { roots: ['**'], cwd: 'stories' }]) {
      process.chdir(join(top, 'a'))
      const c = corpus(options)
      const s = features({ roots: ['g/*.feature'], cwd: join(top, 'a') })
      const cited = scenarioCitationsResolve(c, s, { report: 'return' }).map((v) => v.message)
      expect(cited).toEqual(TWO)
      // `d`'s story of the same path cites a scenario that is there.
      process.chdir(join(top, 'd'))
      expect(scenarioCitationsResolve(c, s, { report: 'return' }).map((v) => v.message)).toEqual(
        cited,
      )
    }
  })

  it('scenarioCitationsResolve over inputs made after the change of folder answers for the new folder', () => {
    expect(citations('b', 'b')).toEqual([])
    expect(citations('b', 'a')).toEqual([])
  })
})
