import { describe, it, expect, vi, afterEach, beforeAll, afterAll } from 'vitest'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { DiffFilter, diffAware } from '../../src/helpers/diff-aware.js'
import { makeViolation } from '../support/test-rule-builder.js'

/**
 * Additional coverage for diff-aware.ts:
 * - DiffFilter with null changedFiles (git error fallback)
 * - diffAware() over a git repository of the test's own, staged in a
 *   temporary folder: the engine runs `git diff` itself, in the working
 *   directory, so the test makes that directory's history rather than reading
 *   the checkout's (whose `main` and changes are wherever the suite runs).
 */

function mv(file: string, element: string = 'TestElement') {
  return makeViolation({ element, file, message: 'test message' })
}

describe('DiffFilter with null changedFiles (git unavailable)', () => {
  it('filterToChanged returns all violations unfiltered', () => {
    const filter = new DiffFilter(null)
    const violations = [
      mv('/project/src/a.ts', 'A'),
      mv('/project/src/b.ts', 'B'),
      mv('/project/src/c.ts', 'C'),
    ]

    const result = filter.filterToChanged(violations)
    expect(result).toHaveLength(3)
    expect(result).toEqual(violations)
  })

  it('size returns -1 when changedFiles is null', () => {
    const filter = new DiffFilter(null)
    expect(filter.size).toBe(-1)
  })

  it('filterToChanged returns empty array when given empty violations and null files', () => {
    const filter = new DiffFilter(null)
    const result = filter.filterToChanged([])
    expect(result).toHaveLength(0)
  })
})

describe('diffAware() function', () => {
  // A repository with `main` (one file) and a branch `feature` that changes
  // `src/a.ts` and adds `src/b.ts`, checked out on `feature`.
  let repo = ''
  const before = process.cwd()
  const git = (...args: string[]) =>
    execFileSync(
      'git',
      [
        '-c',
        'user.name=eess-test',
        '-c',
        'user.email=eess-test@example.invalid',
        '-c',
        'commit.gpgsign=false',
        '-c',
        'core.hooksPath=/dev/null',
        ...args,
      ],
      { cwd: repo, stdio: 'pipe' },
    )

  beforeAll(() => {
    repo = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-diff-aware-')))
    fs.mkdirSync(path.join(repo, 'src'))
    git('init', '-q', '-b', 'main')
    fs.writeFileSync(path.join(repo, 'src/a.ts'), 'export const a = 1\n')
    git('add', '-A')
    git('commit', '-q', '-m', 'main')
    git('checkout', '-q', '-b', 'feature')
    fs.writeFileSync(path.join(repo, 'src/a.ts'), 'export const a = 2\n')
    fs.writeFileSync(path.join(repo, 'src/b.ts'), 'export const b = 1\n')
    git('add', '-A')
    git('commit', '-q', '-m', 'feature')
    process.chdir(repo)
  })

  afterAll(() => {
    process.chdir(before)
    fs.rmSync(repo, { recursive: true, force: true })
  })

  afterEach(() => {
    vi.restoreAllMocks()
  })

  it('warning message includes the base branch name', () => {
    const warnSpy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)

    const filter = diffAware('develop')

    expect(warnSpy).toHaveBeenCalledWith(expect.stringContaining("'develop'"))
    expect(filter.size).toBe(-1)
  })

  it('trims trailing whitespace from git output', () => {
    const filter = diffAware()

    // git ends its list with a newline: trimmed, it names the two changed
    // files and nothing else (no empty name from the last line).
    expect(filter.size).toBe(2)
    const inA = mv(path.join(repo, 'src/a.ts'), 'A')
    const inB = mv(path.join(repo, 'src/b.ts'), 'B')
    const elsewhere = mv(path.join(repo, 'src/c.ts'), 'C')
    expect(filter.filterToChanged([inA, inB, elsewhere])).toEqual([inA, inB])
  })
})
