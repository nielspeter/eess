// Bug 0971: a feature set keeps the folder it was made in. A rule over a set made from a relative
// path was judged over the files of the folder the process stood in at `.check()`, so it passed
// after `process.chdir()` to a folder with clean files of the same paths.
import { afterAll, afterEach, beforeAll, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { features, scenarios } from '../src/index.js'
import type { FeaturesOptions } from '../src/index.js'

const before = process.cwd()
let top = ''
const one = '  Scenario: one\n    Given x\n'

beforeAll(() => {
  top = realpathSync(mkdtempSync(join(tmpdir(), 'eess-gherkin-folder-')))
  // `a` holds one title twice, `b` a clean file of the same path, `c` nothing.
  for (const [folder, text] of [
    ['a', one + one],
    ['b', one],
  ]) {
    mkdirSync(join(top, folder ?? '', 'g'), { recursive: true })
    writeFileSync(join(top, folder ?? '', 'g/x.feature'), `Feature: F\n${text ?? ''}`)
  }
  mkdirSync(join(top, 'c'))
})
afterEach(() => process.chdir(before))
afterAll(() => rmSync(top, { recursive: true, force: true }))

/** The files of the findings of a rule over `options`, made in `made` and judged in `judged`. */
function files(options: FeaturesOptions, made: string, judged: string): string[] {
  process.chdir(join(top, made))
  const rule = scenarios(features(options)).should().haveUniqueTitles()
  process.chdir(join(top, judged))
  return rule.violations().map((v) => v.file)
}

describe('a feature set keeps the folder it was made in (bug 0971)', () => {
  const inA = (): string => join(top, 'a/g/x.feature')

  it('a set made with no cwd is judged over its own folder from a folder with clean files', () => {
    expect(files({ roots: ['**/*.feature'] }, 'a', 'a')).toEqual([inA(), inA()])
    expect(files({ roots: ['**/*.feature'] }, 'a', 'b')).toEqual([inA(), inA()])
  })

  it('a set made with no cwd is judged over its own folder from an empty folder', () => {
    expect(files({ roots: ['**/*.feature'] }, 'a', 'c')).toEqual([inA(), inA()])
  })

  it('a set made with a relative cwd is judged over its own folder, its files shown from where the process stands', () => {
    // In the folder it was made in, a file is written as before: under the `cwd` as given.
    expect(files({ roots: ['*.feature'], cwd: 'g' }, 'a', 'a')).toEqual([
      'g/x.feature',
      'g/x.feature',
    ])
    // From another folder `g/x.feature` would name that folder's file: the path leads back to `a`'s.
    expect(files({ roots: ['*.feature'], cwd: 'g' }, 'a', 'b')).toEqual([
      '../a/g/x.feature',
      '../a/g/x.feature',
    ])
    expect(files({ roots: ['*.feature'], cwd: 'g' }, 'a', 'c')).toEqual([
      '../a/g/x.feature',
      '../a/g/x.feature',
    ])
  })

  it('a set made with an absolute cwd is judged as before', () => {
    expect(files({ roots: ['*.feature'], cwd: join(top, 'a/g') }, 'a', 'b')).toEqual([inA(), inA()])
  })

  it('a set made after the change of folder answers for the new folder', () => {
    expect(files({ roots: ['**/*.feature'] }, 'b', 'b')).toEqual([])
    expect(files({ roots: ['*.feature'], cwd: 'g' }, 'b', 'a')).toEqual([])
  })

  it('a rule whose folder is gone fails, never passes over another', () => {
    const gone = join(top, 'gone')
    mkdirSync(join(gone, 'g'), { recursive: true })
    writeFileSync(join(gone, 'g/x.feature'), `Feature: F\n${one}${one}`)
    process.chdir(gone)
    const rule = scenarios(features({ roots: ['*.feature'], cwd: 'g' }))
      .should()
      .haveUniqueTitles()
    process.chdir(join(top, 'b'))
    rmSync(gone, { recursive: true })
    expect(() => {
      rule.check()
    }).toThrow()
  })
})
