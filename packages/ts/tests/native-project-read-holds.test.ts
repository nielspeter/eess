// A project's read is handed out again, to a rule and to a caller's `getSourceFiles()`, only while
// every path it touched is as it was (bugs 0716, 0705 and 0717): the engine records each path the
// read stat'd, opened, listed or found absent, with its stamp (length, both times, inode and device),
// and checks them before it hands the read, or the list kept of it, out again. A rule and its caller
// are judged by that one check, so they list the same files, and the files a fresh process lists.
//
// A path changed less than two seconds before it was read is not trusted (git's "racily clean"
// rule), so each fixture is written, then left two seconds before its first read: one wait for every
// case of a block.
import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join, relative, resolve } from 'node:path'
import { defineCondition } from '@nielspeter/eess'
import type { SourceFile } from 'ts-morph'
import { modules, project } from '../src/index.js'
import { createViolation } from '../src/core/violation.js'
import { answeredDuring } from './support/sent-to-engine.js'

const GRAIN = 2100
const wait = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms))
// The oracle runs the built package (`npm run build` first; CI builds before it tests).
const DIST = resolve(import.meta.dirname, '../dist/index.js')

/** The reference directive of `dir`'s `src/a.ts`: into `<dir>-outside`, a folder beside the project. */
const reference = (dir: string): string =>
  `/// <reference path="../../${basename(dir)}-outside/g" />\n`
let root = ''
beforeAll(() => {
  root = mkdtempSync(join(tmpdir(), 'eess-project-read-holds-'))
})
afterAll(() => rmSync(root, { recursive: true, force: true }))

/**
 * A project under `root/<name>`: `src/a.ts` imports `../lib/b` and `../lib/e`, found as
 * `lib/e/index.ts`, and references `g` in a folder beside the project, which names no file yet: the
 * read probes `g.ts`, `g.tsx` and `g.d.ts` there, and never stats that folder. Its tsconfig takes `include` from the base it
 * extends; `extra/z.ts` is outside it.
 */
function fixture(name: string): string {
  const dir = join(root, name)
  const write = (rel: string, text: string): void => {
    mkdirSync(join(dir, rel, '..'), { recursive: true })
    writeFileSync(join(dir, rel), text)
  }
  write('tsconfig.json', JSON.stringify({ extends: './base.json' }))
  write('base.json', JSON.stringify({ include: ['src'] }))
  write('extra/z.ts', 'export const z = 26\n')
  write(
    'src/a.ts',
    `${reference(dir)}import { b } from '../lib/b'\nimport { e } from '../lib/e'\nexport const a = b + e\n`,
  )
  write(`../${name}-outside/other.d.ts`, 'declare const other: number\n')
  write('lib/b.ts', 'export const b = 1\n')
  write('lib/x.ts', 'export const b = 9\n')
  write('lib/e/index.ts', 'export const e = 2\n')
  return dir
}

/** The paths of `files`, from `dir`. */
const short = (dir: string, paths: string[]): string[] => paths.map((p) => relative(dir, p))

/** What the caller's `getSourceFiles()` lists. */
const caller = (dir: string): string[] =>
  short(
    dir,
    project(join(dir, 'tsconfig.json'))
      .getSourceFiles()
      .map((f) => f.getFilePath()),
  )

/** What a rule's `node.getProject().getSourceFiles()` lists, the rule judged over `modules(p)`. */
function rule(dir: string): string[] {
  let seen: string[] = []
  const lists = defineCondition<SourceFile>('lists its project', (ms, ctx) => {
    const [first] = ms
    if (first === undefined) return []
    seen = first
      .getProject()
      .getSourceFiles()
      .map((f) => f.getFilePath())
    return [createViolation(first, 'listed', ctx)]
  })
  modules(project(join(dir, 'tsconfig.json')))
    .should()
    .satisfy(lists)
    .violations()
  return short(dir, seen)
}

/** What a fresh process lists: the oracle, which never saw the project before. */
function fresh(dir: string): string[] {
  const script = `const { project } = await import(${JSON.stringify(DIST)}); process.stdout.write(JSON.stringify(project(process.env.EESS_TEST_TSCONFIG).getSourceFiles().map((f) => f.getFilePath())))`
  const ran = spawnSync(process.execPath, ['--input-type=module', '-e', script], {
    env: { ...process.env, EESS_TEST_TSCONFIG: join(dir, 'tsconfig.json') },
    encoding: 'utf8',
  })
  if (ran.status !== 0) throw new Error(`the fresh process failed: ${ran.stderr}`)
  const listed: unknown = JSON.parse(ran.stdout)
  if (!Array.isArray(listed)) throw new Error(`the fresh process listed no array: ${ran.stdout}`)
  return short(
    dir,
    listed.map((p) => String(p)),
  )
}

/** How many times the engine has read the project, as its answer to one `getSourceFiles()` says. */
function readsOf(dir: string): number | undefined {
  const answers = answeredDuring(() => caller(dir)).filter((a) => a.includes('paths'))
  const counts = answers.flatMap((a) =>
    [...a.matchAll(/\\?"reads\\?":(\d+)/g)].map((m) => Number(m[1])),
  )
  return counts.length === 1 ? counts[0] : undefined
}

/** Each change, made to a fixture whose first lists were read. */
const CHANGES: Record<string, (dir: string) => void> = {
  // Bug 0716: only module resolution sees it (it probed `lib/e.ts` before `lib/e/index.ts`).
  'a file created where resolution probed': (dir) => {
    writeFileSync(join(dir, 'lib/e.ts'), 'export const e = 5\n')
  },
  // Bug 0716: a path the reader probed, in a folder the read never stats: only the absence it
  // recorded tells the file appeared.
  'a file created where a reference directive probed': (dir) => {
    writeFileSync(`${dir}-outside/g.d.ts`, 'declare const g: number\n')
  },
  // The withdrawn fix of bug 0705: a list kept on the host missed each of these three.
  'a file added under the include': (dir) => {
    writeFileSync(join(dir, 'src/c.ts'), 'export const c = 3\n')
  },
  // The fingerprint holds the tsconfigs too: they are no longer read again at each call.
  "the tsconfig's include widened": (dir) => {
    writeFileSync(
      join(dir, 'tsconfig.json'),
      JSON.stringify({ extends: './base.json', include: ['src', 'extra'] }),
    )
  },
  'a tsconfig it extends edited': (dir) => {
    writeFileSync(join(dir, 'base.json'), JSON.stringify({ include: ['src', 'extra'] }))
  },
  'a listed file deleted': (dir) => {
    rmSync(join(dir, 'lib/b.ts'))
  },
  'a file edited to import a new one': (dir) => {
    writeFileSync(join(dir, 'lib/d.ts'), 'export const d = 4\n')
    writeFileSync(
      join(dir, 'src/a.ts'),
      `${reference(dir)}import { b } from '../lib/b'\nimport { d } from '../lib/d'\nexport const a = b + d\n`,
    )
  },
}

/** What a fresh process lists after each change: the oracle's own answer, pinned. */
const LISTED_AFTER: Record<string, string[]> = {
  'a file created where resolution probed': ['src/a.ts', 'lib/b.ts', 'lib/e.ts'],
  'a file created where a reference directive probed': [
    `../${'a file created where a reference directive probed'.replaceAll(' ', '-')}-outside/g.d.ts`,
    'src/a.ts',
    'lib/b.ts',
    'lib/e/index.ts',
  ],
  'a file added under the include': ['src/a.ts', 'src/c.ts', 'lib/b.ts', 'lib/e/index.ts'],
  "the tsconfig's include widened": ['src/a.ts', 'extra/z.ts', 'lib/b.ts', 'lib/e/index.ts'],
  'a tsconfig it extends edited': ['src/a.ts', 'extra/z.ts', 'lib/b.ts', 'lib/e/index.ts'],
  'a listed file deleted': ['src/a.ts', 'lib/e/index.ts'],
  'a file edited to import a new one': ['src/a.ts', 'lib/b.ts', 'lib/d.ts'],
}

describe('a rule and its caller list a changed project as a fresh process does (bugs 0716, 0705)', () => {
  const dirs = new Map<string, string>()
  beforeAll(async () => {
    for (const name of Object.keys(CHANGES)) dirs.set(name, fixture(name.replaceAll(' ', '-')))
    await wait(GRAIN)
  }, 15_000)

  for (const [name, change] of Object.entries(CHANGES))
    it(`after ${name}, the next rule and getSourceFiles() list what a fresh process lists`, () => {
      const dir = dirs.get(name) ?? ''
      expect(LISTED_AFTER[name]).toBeDefined()
      const before = { rule: rule(dir), caller: caller(dir) }
      expect(before.rule).toEqual(['src/a.ts', 'lib/b.ts', 'lib/e/index.ts'])
      expect(before.caller).toEqual(before.rule)
      change(dir)
      const after = { rule: rule(dir), caller: caller(dir) }
      const oracle = fresh(dir)
      expect(oracle).toEqual(LISTED_AFTER[name])
      expect(after).toEqual({ rule: oracle, caller: oracle })
    })
})

describe("a project's read is kept while it holds, and only while it holds (bugs 0705, 0717)", () => {
  let unchanged = ''
  let edited = ''
  let before: string[] = []
  beforeAll(async () => {
    unchanged = fixture('unchanged')
    edited = fixture('edited')
    // A time of modification in whole seconds, so it can be put back exactly.
    const OLD = new Date('2000-01-01T00:00:00Z')
    const a = join(edited, 'src/a.ts')
    utimesSync(a, OLD, OLD)
    await wait(GRAIN)
    before = rule(edited)
    // Bug 0717: the same length, the time of modification put back. A write moves the time of
    // change, which no caller can set back.
    const length = statSync(a).size
    writeFileSync(
      a,
      `${reference(edited)}import { b } from '../lib/x'\nimport { e } from '../lib/e'\nexport const a = b + e\n`,
    )
    utimesSync(a, OLD, OLD)
    if (statSync(a).size !== length || statSync(a).mtimeMs !== OLD.getTime())
      throw new Error('the edit changed the length or the time of modification')
  }, 15_000)

  it('a second getSourceFiles() of an unchanged project makes no read of it', () => {
    const first = readsOf(unchanged)
    expect(first).toBeGreaterThan(0)
    expect(readsOf(unchanged)).toBe(first)
    expect(readsOf(unchanged)).toBe(first)
  })

  it('a project file edited at the same length, its time put back, is seen by the next rule', () => {
    expect(before).toEqual(['src/a.ts', 'lib/b.ts', 'lib/e/index.ts'])
    const oracle = fresh(edited)
    expect(oracle).toEqual(['src/a.ts', 'lib/x.ts', 'lib/e/index.ts'])
    expect({ rule: rule(edited), caller: caller(edited) }).toEqual({ rule: oracle, caller: oracle })
  })
})
