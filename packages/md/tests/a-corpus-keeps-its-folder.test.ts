// Bug 0971's control: a corpus is read when `corpus()` is called and the engine holds what it read,
// so a rule over it is judged over the documents of the folder it was made in wherever the process
// stands. That is all this file holds: which documents are judged, by a link's resolution. It does
// not cover what is read by path at judging. With a relative `cwd`, a finding's waiver and a
// pointer's target are read from where the process stands, and such a rule passes over another
// folder's files: bug 0989, not fixed. The second test here asks only how many findings there are.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { corpus, links } from '../src/index.js'
import type { CorpusOptions } from '../src/index.js'

const before = process.cwd()
let top = ''

beforeAll(() => {
  top = realpathSync(mkdtempSync(join(tmpdir(), 'eess-md-folder-')))
  // `a`'s document links to a file that is not there, `b`'s to one that is, `c` holds nothing.
  for (const [folder, target] of [
    ['a', 'gone'],
    ['b', 'y'],
  ]) {
    mkdirSync(join(top, folder ?? '', 'docs'), { recursive: true })
    writeFileSync(join(top, folder ?? '', 'docs/x.md'), `[there](./${target ?? ''}.md)\n`)
    writeFileSync(join(top, folder ?? '', 'docs/y.md'), 'y\n')
  }
  mkdirSync(join(top, 'c'))
})
afterEach(() => process.chdir(before))
afterAll(() => rmSync(top, { recursive: true, force: true }))

/** The files of the findings of a rule over `corpus(options)`, made in `made` and judged in `judged`. */
function files(options: CorpusOptions, made: string, judged: string): string[] {
  process.chdir(join(top, made))
  const rule = links(corpus(options)).that().areInternal().should().resolve()
  process.chdir(join(top, judged))
  return rule.violations().map((v) => v.file)
}

describe('a corpus keeps the folder it was made in (the control of bug 0971)', () => {
  it('a corpus made with no cwd is judged over its own folder from any folder', () => {
    const inA = [join(top, 'a/docs/x.md')]
    expect(files({ roots: ['docs/**'] }, 'a', 'a')).toEqual(inA)
    expect(files({ roots: ['docs/**'] }, 'a', 'b')).toEqual(inA)
    expect(files({ roots: ['docs/**'] }, 'a', 'c')).toEqual(inA)
  })

  it('a corpus made with a relative cwd is judged over its own folder from any folder', () => {
    for (const judged of ['a', 'b', 'c'])
      expect(files({ roots: ['**'], cwd: 'docs' }, 'a', judged)).toHaveLength(1)
  })

  it('a corpus made after the change of folder answers for the new folder', () => {
    expect(files({ roots: ['docs/**'] }, 'b', 'a')).toEqual([])
  })
})
