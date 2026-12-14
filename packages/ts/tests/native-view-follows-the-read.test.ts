// A view the host hands out is a view of the read the engine judged (spike 0726, bugs 0720, 0722 and
// 0727): the engine names each answer's read by its content, the host hands out no view of another
// read, and a project that changes while a rule runs is refused by name. Each case is compared with
// what a fresh process, which never saw the project before, reads of it.
//
// A path changed less than two seconds before it was read is not trusted (git's "racily clean"
// rule), so each fixture is written, then left two seconds before its first read: one wait for every
// case of a block.
import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join, resolve } from 'node:path'
import { defineCondition } from '@nielspeter/eess'
import type { SourceFile } from 'ts-morph'
import { modules, project } from '../src/index.js'
import { createViolation } from '../src/core/violation.js'
import { answeredDuring } from './support/sent-to-engine.js'

const GRAIN = 2100
const wait = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms))
// The oracle runs the built packages (`npm run build` first; CI builds before it tests).
const DIST = resolve(import.meta.dirname, '../dist')
const CORE = resolve(import.meta.dirname, '../../core/dist/index.js')

let root = ''
beforeAll(() => {
  root = mkdtempSync(join(tmpdir(), 'eess-view-follows-the-read-'))
})
afterAll(() => rmSync(root, { recursive: true, force: true }))

/** A project under `root/<name>`: `src/a.ts` and `src/b.ts`, its tsconfig including `src`. */
function fixture(name: string, extra: Record<string, string> = {}): string {
  const dir = join(root, name)
  mkdirSync(join(dir, 'src'), { recursive: true })
  writeFileSync(join(dir, 'tsconfig.json'), JSON.stringify({ include: ['src'] }))
  writeFileSync(join(dir, 'src/a.ts'), 'export const a = 1\n')
  writeFileSync(join(dir, 'src/b.ts'), 'export const b = 2\n')
  for (const [rel, text] of Object.entries(extra)) writeFileSync(join(dir, rel), text)
  return dir
}

const write = (dir: string, rel: string, text: string): void => {
  writeFileSync(join(dir, rel), text)
}

/** What is read of `b.ts`: its text, or each export with its declarations' text. */
const READS = {
  text: (b: SourceFile): unknown => b.getFullText(),
  exports: (b: SourceFile): unknown =>
    [...b.getExportedDeclarations()].map(([name, ds]) => [name, ds.map((d) => d.getText())]),
}
/** {@link READS}, as the oracle's script writes them. */
const READ_SOURCES = {
  text: '(b) => b.getFullText()',
  exports:
    '(b) => [...b.getExportedDeclarations()].map(([name, ds]) => [name, ds.map((d) => d.getText())])',
}
type Read = keyof typeof READS

/**
 * What a rule over `a.ts` reads of `b.ts` through its project's `getSourceFiles()`, the rule judged
 * on the process's one handle; a rule refused is its message.
 */
function inRule(dir: string, read: Read, tsconfig = 'tsconfig.json'): unknown {
  let seen: unknown = 'not called'
  const reads = defineCondition<SourceFile>('reads b.ts through its project', (ms, ctx) => {
    const [a] = ms
    if (a === undefined) return []
    const b = a
      .getProject()
      .getSourceFiles()
      .find((f) => f.getFilePath().endsWith('/b.ts'))
    seen = b === undefined ? 'no b.ts' : READS[read](b)
    return [createViolation(a, 'read', ctx)]
  })
  try {
    modules(project(join(dir, tsconfig)))
      .that()
      .resideInFile('**/a.ts')
      .should()
      .satisfy(reads)
      .violations()
  } catch (error) {
    return { refused: error instanceof Error ? error.message : String(error) }
  }
  return seen
}

/** A fresh process's answer to `script` (which writes JSON), `EESS_TEST_DIR` set to `dir`. */
function freshly(dir: string, script: string): unknown {
  const head = `const { project, modules } = await import(${JSON.stringify(`${DIST}/index.js`)}); const { createViolation } = await import(${JSON.stringify(`${DIST}/core/violation.js`)}); const { defineCondition } = await import(${JSON.stringify(CORE)}); const dir = process.env.EESS_TEST_DIR;`
  const ran = spawnSync(process.execPath, ['--input-type=module', '-e', `${head}${script}`], {
    env: { ...process.env, EESS_TEST_DIR: dir },
    encoding: 'utf8',
  })
  if (ran.status !== 0) throw new Error(`the fresh process failed: ${ran.stderr}`)
  return JSON.parse(ran.stdout)
}

/** What a fresh process's rule over `a.ts` reads of `b.ts`: the oracle of {@link inRule}. */
const freshInRule = (dir: string, read: Read): unknown =>
  freshly(
    dir,
    `let seen = 'not called'; const read = ${READ_SOURCES[read]}; const c = defineCondition('r', (ms, ctx) => { const b = ms[0].getProject().getSourceFiles().find((f) => f.getFilePath().endsWith('/b.ts')); seen = read(b); return [createViolation(ms[0], 'read', ctx)] }); modules(project(dir + '/tsconfig.json')).that().resideInFile('**/a.ts').should().satisfy(c).violations(); process.stdout.write(JSON.stringify(seen))`,
  )

/** How many of the engine's answers during `run` carry files' views (`{"fileViews"}`). */
const viewsAsked = (run: () => unknown): number =>
  answeredDuring(run).filter((a) => /\\?"files\\?":\[\{/.test(a)).length

// The spike's table: one handle, a rule over `a.ts` that reads `b.ts` through its project, run once,
// the project changed, then run again.
const IN_RULE: Record<string, { read: Read; change: (dir: string) => void }> = {
  'a.ts and b.ts edited, the rule reading b.ts': {
    read: 'text',
    change: (dir) => {
      write(dir, 'src/a.ts', 'export const a = 1\nexport const a2 = 9\n')
      write(dir, 'src/b.ts', 'export const b = 2\nexport const b2 = 3\n')
    },
  },
  'only b.ts edited, the rule reading b.ts': {
    read: 'text',
    change: (dir) => write(dir, 'src/b.ts', 'export const b = 2\nexport const b2 = 3\n'),
  },
}

/** Each case of `cases`, on its own fixture: the rule run, the project changed, the rule run again. */
function nextRunReadsAsAFreshProcess(cases: typeof IN_RULE): void {
  const dirs = new Map<string, string>()
  beforeAll(async () => {
    for (const name of Object.keys(cases))
      dirs.set(name, fixture(`rule-${name.replaceAll(/\W+/g, '-')}`))
    await wait(GRAIN)
  }, 15_000)

  for (const [name, { read, change }] of Object.entries(cases))
    it(`after ${name}, the next run reads what a fresh process reads`, () => {
      const dir = dirs.get(name) ?? ''
      expect(inRule(dir, read)).toEqual(freshInRule(dir, read))
      change(dir)
      expect(inRule(dir, read)).toEqual(freshInRule(dir, read))
    })
}

/** Each file `getSourceFiles()` lists outside any rule: its name, text and number of statements. */
const outside = (dir: string): [string, string, number][] =>
  project(join(dir, 'tsconfig.json'))
    .getSourceFiles()
    .map((f) => [basename(f.getFilePath()), f.getFullText(), f.getStatements().length])

/** What a fresh process's `getSourceFiles()` reads outside any rule: the oracle of {@link outside}. */
const freshOutside = (dir: string): unknown =>
  freshly(
    dir,
    `process.stdout.write(JSON.stringify(project(dir + '/tsconfig.json').getSourceFiles().map((f) => [f.getFilePath().split('/').pop(), f.getFullText(), f.getStatements().length])))`,
  )

/** What `getSourceFiles()` reads of `b.ts` outside any rule. */
function outsideB(dir: string, read: Read): unknown {
  const b = project(join(dir, 'tsconfig.json'))
    .getSourceFiles()
    .find((f) => f.getFilePath().endsWith('/b.ts'))
  return b === undefined ? 'no b.ts' : READS[read](b)
}

/** What a fresh process reads of `b.ts` outside any rule: the oracle of {@link outsideB}. */
const freshOutsideB = (dir: string, read: Read): unknown =>
  freshly(
    dir,
    `const b = project(dir + '/tsconfig.json').getSourceFiles().find((f) => f.getFilePath().endsWith('/b.ts')); process.stdout.write(JSON.stringify((${READ_SOURCES[read]})(b)))`,
  )

// Bug 0727: the same, the rule reading `b.ts`'s exports.
const EXPORTS_IN_RULE: typeof IN_RULE = {
  // The same spans, so the old view has a node where the new export is.
  'b renamed q in place, the rule reading b.ts exports': {
    read: 'exports',
    change: (dir) => write(dir, 'src/b.ts', 'export const q = 2\n'),
  },
  'b2 added to b.ts, the rule reading b.ts exports': {
    read: 'exports',
    change: (dir) => write(dir, 'src/b.ts', 'export const b = 2\nexport const b2 = 3\n'),
  },
}

describe("a rule's next run on one handle reads the project as a fresh process does (bug 0720, spike 0726)", () => {
  nextRunReadsAsAFreshProcess(IN_RULE)
})

describe('a project changed while a rule runs is refused by name (spike 0726)', () => {
  let dir = ''
  beforeAll(async () => {
    dir = fixture('changed-during')
    await wait(GRAIN)
  }, 15_000)

  it("a file edited by the rule's own condition, then read through its project, is refused", () => {
    let seen: unknown = 'not called'
    const edits = defineCondition<SourceFile>('edits b.ts, then reads it', (ms, ctx) => {
      const [a] = ms
      if (a === undefined) return []
      write(dir, 'src/b.ts', 'export const b = 3\n')
      seen = a
        .getProject()
        .getSourceFiles()
        .find((f) => f.getFilePath().endsWith('/b.ts'))
        ?.getFullText()
      return [createViolation(a, 'read', ctx)]
    })
    expect(() =>
      modules(project(join(dir, 'tsconfig.json')))
        .that()
        .resideInFile('**/a.ts')
        .should()
        .satisfy(edits)
        .violations(),
    ).toThrow(/the project changed while the rule ran/)
    expect(seen).toBe('not called')
  })
})

describe('within two seconds of a change, a held view is not asked for again (spike 0726 finding 5)', () => {
  let ruled = ''
  beforeAll(async () => {
    ruled = fixture('unsettled-rule')
    await wait(GRAIN)
  }, 15_000)

  it("a rule's call back asks for the changed views once, then none", () => {
    inRule(ruled, 'text')
    write(ruled, 'src/b.ts', 'export const b = 2\nexport const b2 = 3\n')
    let after: unknown
    expect(viewsAsked(() => (after = inRule(ruled, 'text')))).toBeGreaterThan(0)
    expect(after).toBe('export const b = 2\nexport const b2 = 3\n')
    expect(viewsAsked(() => inRule(ruled, 'text'))).toBe(0)
    expect(viewsAsked(() => inRule(ruled, 'text'))).toBe(0)
  })
})

describe('a file two projects share is read as the later rule reads it (spike 0726)', () => {
  let dir = ''
  beforeAll(async () => {
    dir = fixture('shared', { 'tsconfig.other.json': JSON.stringify({ include: ['src'] }) })
    await wait(GRAIN)
  }, 15_000)

  it("a file the other project's rule was sent, then edited, is the next rule's read of it", () => {
    // The other project's rule is sent the view of every module, `b.ts` among them.
    const each = defineCondition<SourceFile>('reads every module', (ms, ctx) =>
      ms.map((m) => createViolation(m, m.getFullText(), ctx)),
    )
    const sent = modules(project(join(dir, 'tsconfig.other.json')))
      .should()
      .satisfy(each)
      .violations()
      .map((v) => v.message)
    expect(sent).toContain('export const b = 2\n')
    write(dir, 'src/b.ts', 'export const b = 2\nexport const b2 = 3\n')
    expect(inRule(dir, 'text')).toEqual(freshInRule(dir, 'text'))
  })
})

describe('getSourceFiles() outside a rule hands each file as the read it lists has it (bug 0722)', () => {
  let edited = ''
  let afterRule = ''
  let listed = ''
  beforeAll(async () => {
    edited = fixture('outside-edited')
    afterRule = fixture('outside-after-a-rule')
    listed = fixture('unsettled-outside')
    await wait(GRAIN)
  }, 15_000)
  const change = (dir: string): void => {
    write(dir, 'src/a.ts', 'export const a = 1\nexport const a2 = 2\n')
    write(dir, 'src/c.ts', 'export const c = 3\n')
  }

  it("after a file is edited and one added, each file's text is a fresh process's", () => {
    expect(outside(edited)).toEqual(freshOutside(edited))
    change(edited)
    expect(outside(edited)).toEqual(freshOutside(edited))
  })

  it("a view a rule's call back held of an older read is not handed out", () => {
    // The rule's call back holds `a.ts` and `b.ts`; the list outside it is read after the edit.
    expect(inRule(afterRule, 'text')).toEqual('export const b = 2\n')
    change(afterRule)
    expect(outside(afterRule)).toEqual(freshOutside(afterRule))
  })

  // Spike 0726 finding 5: within two seconds of a change, a held view is not asked for again.
  it('getSourceFiles() outside a rule asks for the changed views once, then none', () => {
    outside(listed)
    write(listed, 'src/a.ts', 'export const a = 1\nexport const a2 = 2\n')
    let after: unknown
    expect(viewsAsked(() => (after = outside(listed)))).toBeGreaterThan(0)
    expect(after).toEqual(freshOutside(listed))
    // Still within two seconds of the change: the engine reads the project again on each call, and
    // each read has the content of the last.
    expect(viewsAsked(() => outside(listed))).toBe(0)
    expect(viewsAsked(() => outside(listed))).toBe(0)
  })
})

describe("a rule's next run reads a file's exports as a fresh process does (bug 0727)", () => {
  nextRunReadsAsAFreshProcess(EXPORTS_IN_RULE)
})

describe("getSourceFiles()'s file exports what a fresh process's does (bug 0727)", () => {
  let renamed = ''
  beforeAll(async () => {
    renamed = fixture('outside-renamed')
    await wait(GRAIN)
  }, 15_000)

  // The exports of the read the list came from, mapped onto that read's views.
  it("after an export is renamed in place, a new list's file exports what a fresh process's does", () => {
    expect(outsideB(renamed, 'exports')).toEqual([['b', ['b = 2']]])
    write(renamed, 'src/b.ts', 'export const q = 2\n')
    expect(outsideB(renamed, 'exports')).toEqual(freshOutsideB(renamed, 'exports'))
  })
})
