// Bug 0971: a project keeps the folder it was made in. A rule over `project('tsconfig.json')` was
// judged over the tsconfig of the folder the process stood in at `.check()`, so it passed after
// `process.chdir()` to a folder with clean files of the same paths.
import { afterAll, afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import {
  ArchRuleError,
  call,
  formatViolations,
  functions,
  project,
  resetProjectCache,
  workspace,
} from '../../src/index.js'
import type { ArchProject } from '../../src/index.js'

const before = process.cwd()
const made: string[] = []
let top = ''

/** A folder `a` whose `src/x.ts` calls `eval`, `b` with a clean file of the same path, `c` empty. */
beforeEach(() => {
  top = realpathSync(mkdtempSync(join(tmpdir(), 'eess-ts-folder-')))
  made.push(top)
  for (const [folder, body] of [
    ['a', "eval('1')"],
    ['b', 'void 0'],
  ]) {
    mkdirSync(join(top, folder ?? '', 'src'), { recursive: true })
    writeFileSync(join(top, folder ?? '', 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
    writeFileSync(
      join(top, folder ?? '', 'src/x.ts'),
      `export function f(): void {\n  ${body ?? ''}\n}\n`,
    )
  }
  mkdirSync(join(top, 'c'))
})
afterEach(() => {
  process.chdir(before)
  resetProjectCache()
})
afterAll(() => {
  for (const dir of made) rmSync(dir, { recursive: true, force: true })
})

/** The files of the findings of the rule over `p`, judged in `folder`. */
function files(p: ArchProject, folder: string): string[] {
  process.chdir(join(top, folder))
  return functions(p)
    .should()
    .notContain(call('eval'))
    .violations()
    .map((v) => v.file)
}
const inA = (): string[] => [join(top, 'a/src/x.ts')]

describe('a project keeps the folder it was made in (bug 0971)', () => {
  it('project() of a relative path is judged over its own folder from a folder with clean files', () => {
    process.chdir(join(top, 'a'))
    const p = project('tsconfig.json')
    expect(files(p, 'a')).toEqual(inA())
    expect(files(p, 'b')).toEqual(inA())
  })

  it('a rule made before the change of folder is judged over its own folder after it', () => {
    process.chdir(join(top, 'a'))
    const rule = functions(project('tsconfig.json')).should().notContain(call('eval'))
    process.chdir(join(top, 'b'))
    expect(rule.violations().map((v) => v.file)).toEqual(inA())
    expect(() => {
      rule.check()
    }).toThrow(ArchRuleError)
  })

  it('project() of a relative path is judged over its own folder from an empty folder', () => {
    process.chdir(join(top, 'a'))
    expect(files(project('tsconfig.json'), 'c')).toEqual(inA())
  })

  it('workspace() of relative paths is judged over its own folder', () => {
    process.chdir(join(top, 'a'))
    const w = workspace(['tsconfig.json'])
    expect(files(w, 'a')).toEqual(inA())
    expect(files(w, 'b')).toEqual(inA())
    expect(files(w, 'c')).toEqual(inA())
  })

  it('a project made after the change of folder answers for the new folder', () => {
    process.chdir(join(top, 'a'))
    const first = project('tsconfig.json')
    process.chdir(join(top, 'b'))
    const second = project('tsconfig.json')
    expect(second).not.toBe(first)
    expect(files(second, 'a')).toEqual([])
    expect(files(first, 'b')).toEqual(inA())
    expect(files(workspace(['tsconfig.json']), 'a')).toEqual([])
  })

  it('project(<absolute>) after project(<relative>) of the same file answers as before it', () => {
    process.chdir(join(top, 'a'))
    const relative = project('tsconfig.json')
    const absolute = project(join(top, 'a/tsconfig.json'))
    expect(absolute).toBe(relative)
    expect(files(absolute, 'b')).toEqual(inA())
    expect(files(absolute, 'c')).toEqual(inA())
  })

  it('project(<relative>) after project(<absolute>) of the same file answers as before it', () => {
    process.chdir(join(top, 'a'))
    const absolute = project(join(top, 'a/tsconfig.json'))
    const relative = project('tsconfig.json')
    expect(relative).toBe(absolute)
    expect(files(relative, 'b')).toEqual(inA())
    expect(files(relative, 'c')).toEqual(inA())
  })

  it("a finding's file is absolute, and the report shows it from where the process stands", () => {
    process.chdir(join(top, 'a'))
    const rule = functions(project('tsconfig.json')).should().notContain(call('eval'))
    process.chdir(join(top, 'b'))
    const report = formatViolations(rule.violations())
    // `src/x.ts` here would name the clean file of `b`.
    expect(report).toContain('../a/src/x.ts:2')
    expect(report).not.toMatch(/(^|[^/])src\/x\.ts/m)
  })
})
