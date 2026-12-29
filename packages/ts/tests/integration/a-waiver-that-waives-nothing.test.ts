import { afterEach, describe, expect, it, vi } from 'vitest'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import * as kernel from '@nielspeter/eess'
import { ArchRuleError, dispatchRule, finishPreset, mergeCollectResults } from '@nielspeter/eess'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import {
  call,
  checkAll,
  classes,
  collectViolations,
  crossLayer,
  crossProject,
  functions,
  haveMatchingCounterpart,
  modules,
  project,
  slices,
  smells,
} from '../../src/index.js'
import type { ArchProject } from '../../src/index.js'

/**
 * ADR-028: a waiver comment that names a rule and waives nothing is a finding of that rule, an
 * error, in every file its project read. A rule checked alone (`.check()`, `.warn()`) says it of the
 * files it examined a subject in: elsewhere the waiver may be another rule's of its id. Where the
 * whole run is seen (`checkAll`, a preset's end, a command's), it is said of every file, and a waiver
 * that any rule of that id spent is in use.
 */

const ID = 'demo/no-eval'
const LEFT_OVER = `// eess-exclude ${ID}: eval was called here once\nexport const x = () => 1\n`
const IN_USE = `// eess-exclude ${ID}: the tools may\nexport const run = () => eval('1')\n`

const created: string[] = []

afterEach(() => {
  resetCommentSuppression()
  while (created.length > 0) {
    const dir = created.pop()
    if (dir !== undefined) fs.rmSync(dir, { recursive: true, force: true })
  }
})

/** A project of `files` (by path from its folder), a dependency's among them where one is given. */
function app(files: Readonly<Record<string, string>>): { tsconfig: string; dir: string } {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-waives-nothing-')))
  created.push(dir)
  for (const [name, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, name)), { recursive: true })
    fs.writeFileSync(path.join(dir, name), text)
  }
  const tsconfig = path.join(dir, 'tsconfig.json')
  // The dependency's folder is named: TypeScript's `**` goes into no `node_modules`.
  const include = ['src/**/*.ts', 'tools/**/*.ts', 'node_modules/dep/**/*.ts']
  const config = { compilerOptions: { strict: true }, include, exclude: [] }
  fs.writeFileSync(tsconfig, JSON.stringify(config))
  return { tsconfig, dir }
}

/** No function of the folder `folder` calls `eval`, under `ID`. */
function noEval(tsconfig: string, folder: string) {
  return functions(project(tsconfig))
    .that()
    .resideInFolder(`**/${folder}`)
    .should()
    .notContain(call('eval'))
    .rule({ id: ID })
}

/** Each finding `run` throws, as `<file from dir>:<line> <the message's first words>`. */
function thrown(dir: string, run: () => void): string[] {
  const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
  try {
    run()
    return []
  } catch (err) {
    if (!(err instanceof ArchRuleError)) throw err
    return err.violations.map(
      (v) => `${path.relative(dir, v.file)}:${String(v.line)} ${v.message.split(':')[0] ?? ''}`,
    )
  } finally {
    spy.mockRestore()
  }
}

const WAIVES_NOTHING = 'This waiver waives nothing'

/** The findings `run` throws that say a waiver waives nothing, and how many it throws beside them. */
function said(dir: string, run: () => void): { stale: string[]; others: number } {
  const all = thrown(dir, run)
  const stale = all.filter((f) => f.endsWith(WAIVES_NOTHING))
  return { stale, others: all.length - stale.length }
}

describe('a waiver comment that waives nothing is an error of its rule (ADR-028)', () => {
  it('in a file where the rule finds nothing', () => {
    const { tsconfig, dir } = app({
      'src/clean.ts': LEFT_OVER,
      'src/f.ts': 'export function f(): void {}\n',
    })
    const each = [`src/clean.ts:1 ${WAIVES_NOTHING}`]
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual(each)
    // `.warn()` cannot soften it.
    expect(thrown(dir, () => noEval(tsconfig, 'src').warn())).toEqual(each)
  })

  it('in the hole of a template (bug 1176), and not on the line that names an interpreter, where it is none', () => {
    const { tsconfig, dir } = app({
      'src/hole.ts': `export const f = (a: string): string => \`\${\n  a // eess-exclude ${ID}: left over\n}\`\n`,
      'src/bin.ts': `#!/usr/bin/env node // eess-exclude ${ID}: no comment\nexport function g(): void {}\n`,
    })
    const alone = [`src/hole.ts:2 ${WAIVES_NOTHING}`]
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual(alone)
    // The end of a run speaks of every file, and says no more.
    expect(thrown(dir, () => checkAll([noEval(tsconfig, 'src')]))).toEqual(alone)
  })

  it('not in the source of a dependency, which no author of the project can edit', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'node_modules/dep/index.ts': LEFT_OVER,
    })
    expect(thrown(dir, () => noEval(tsconfig, 'src').check())).toEqual([])
    // The file is one of the project's all the same, or this would show nothing.
    const read = project(tsconfig)
      .getSourceFiles()
      .map((f) => path.relative(dir, f.getFilePath()))
    expect(read).toContain('node_modules/dep/index.ts')
  })

  it('two rules of one id over the same file, each checked alone: each says what to do', () => {
    const { tsconfig, dir } = app({ 'tools/b.ts': IN_USE })
    const alert = () =>
      functions(project(tsconfig)).should().notContain(call('alert')).rule({ id: ID })
    // The rule whose waiver it is spends it; the other, alone, cannot know that.
    expect(thrown(dir, () => noEval(tsconfig, 'tools').check())).toEqual([])
    expect(thrown(dir, () => alert().check())).toEqual([`tools/b.ts:1 ${WAIVES_NOTHING}`])
    const [found] = alert().violations()
    expect(found?.suggestion).toContain(
      `If another rule shares the id '${ID}' and this waiver is its, check the two together ` +
        '(`checkAll()`, one rule file under a command, a preset), or give each an id of its own, ' +
        'or write an entry in the `.excluding(…)` of the rule that has the finding, in place of the comment.',
    )
    // The last of these: the entry takes the finding, and with the comment gone both are green.
    fs.writeFileSync(path.join(dir, 'tools/b.ts'), "export const run = () => eval('1')\n")
    const excused = noEval(tsconfig, 'tools').excluding(/eval/).expectAllExcluded()
    expect(thrown(dir, () => excused.check())).toEqual([])
    expect(thrown(dir, () => alert().check())).toEqual([])
  })

  it('where the whole run is seen, a waiver that a rule of its id spent is in use, whichever is judged first', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'tools/b.ts': IN_USE,
    })
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'tools')]
    for (const rules of [halves, [...halves].reverse()]) {
      expect(
        thrown(dir, () => {
          checkAll(rules)
        }),
      ).toEqual([])
      resetCommentSuppression()
      // The door a gate script has: its rules' receipts, merged and finished as a preset is.
      expect(
        thrown(dir, () => {
          finishPreset(mergeCollectResults(rules.map((r) => r.violations())))
        }),
      ).toEqual([])
    }
  })

  it('…and one that none of them spent is one error of the run, not one of each', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': `export function f(): void {}\n${LEFT_OVER}`,
      'tools/b.ts': IN_USE,
    })
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'tools')]
    expect(
      thrown(dir, () => {
        checkAll(halves)
      }),
    ).toEqual([`src/f.ts:2 ${WAIVES_NOTHING}`])
  })
})

describe('a rule checked alone speaks of the files it examined a subject in (ADR-028 clause 7)', () => {
  const PACKAGES = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j']
  /** Ten packages of one project, a rule of one id for the folder of each; one holds a waiver in use. */
  function ten() {
    const files: Record<string, string> = { 'src/c/run.ts': IN_USE }
    for (const p of PACKAGES) files[`src/${p}/x.ts`] = `export function ${p}(): void {}\n`
    const made = app(files)
    return { ...made, rules: PACKAGES.map((p) => noEval(made.tsconfig, p)) }
  }

  it('a right waiver in one of ten packages is no error of the other nine', () => {
    const { dir, rules } = ten()
    for (const rule of rules) {
      expect(thrown(dir, () => rule.check())).toEqual([])
      expect(thrown(dir, () => rule.warn())).toEqual([])
    }
    // `violations()` is what a run is made of, by hand too, so it says all, and the run folds it.
    expect(rules.map((rule) => rule.violations().length)).toEqual(
      PACKAGES.map((p) => (p === 'c' ? 0 : 1)),
    )
    resetCommentSuppression()
    expect(collectViolations(...rules)).toEqual([])
    expect(
      thrown(dir, () => {
        checkAll(rules)
      }),
    ).toEqual([])
  })

  it("…and one that waives nothing is its own rule's error alone, and the run's", () => {
    const { dir, rules } = ten()
    fs.writeFileSync(path.join(dir, 'src/c/run.ts'), LEFT_OVER)
    const stale = [`src/c/run.ts:1 ${WAIVES_NOTHING}`]
    expect(rules.map((rule) => thrown(dir, () => rule.check()))).toEqual(
      PACKAGES.map((p) => (p === 'c' ? stale : [])),
    )
    expect(
      thrown(dir, () => {
        checkAll(rules)
      }),
    ).toEqual(stale)
  })

  it('what that leaves out: a waiver where no rule has a subject is said by the run alone', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      // The selection has moved away from it, and in the second what was waived was the subject itself.
      'tools/not-selected.ts': LEFT_OVER,
      'src/gone.ts': `// eess-exclude ${ID}/none: the old one stays\nexport const x = 1\n`,
    })
    const none = () =>
      functions(project(tsconfig))
        .that()
        .haveNameMatching(/^legacy/)
        .should()
        .notExist()
        .rule({ id: `${ID}/none` })
    const rules = () => [noEval(tsconfig, 'src'), none()]
    for (const rule of rules()) expect(thrown(dir, () => rule.check())).toEqual([])
    expect(
      thrown(dir, () => {
        checkAll(rules())
      }).sort(),
    ).toEqual([`src/gone.ts:1 ${WAIVES_NOTHING}`, `tools/not-selected.ts:1 ${WAIVES_NOTHING}`])
  })

  // Every kind of rule that counts what it examined says in which files: `in/` holds subjects of each,
  // `out/` holds none.
  const BODY = (name: string) =>
    `export function ${name}(a: number): number {\n  const b = a + 1\n  const c = b * 2\n  return c - a\n}\n`
  const kinds: [string, (p: ArchProject) => { check(): void; violations(): unknown[] }][] = [
    [
      'functions()',
      (p) =>
        functions(p)
          .that()
          .resideInFolder('**/in/**')
          .should()
          .notContain(call('eval'))
          .rule({ id: ID }),
    ],
    [
      'classes()',
      (p) => classes(p).that().resideInFolder('**/in/**').should().beExported().rule({ id: ID }),
    ],
    [
      'modules()',
      (p) =>
        modules(p)
          .that()
          .resideInFolder('**/in/**')
          .should()
          .notContain(call('eval'))
          .rule({ id: ID }),
    ],
    [
      'slices()',
      (p) =>
        slices(p)
          .assignedFrom({ one: '**/in/one/**', two: '**/in/two/**' })
          .should()
          .beFreeOfCycles()
          .rule({ id: ID }),
    ],
    [
      'crossLayer()',
      (p) =>
        crossLayer(p)
          .layer('one', '**/in/one/**')
          .layer('two', '**/in/two/**')
          .mapping(() => true)
          .forEachPair()
          .should(haveMatchingCounterpart())
          .rule({ id: ID }),
    ],
    [
      'crossProject()',
      (p) => {
        const side = (folder: string) => classes(p).that().resideInFolder(`**/in/${folder}/**`)
        return crossProject(p)
          .side('one', side('one'), () => 'k')
          .side('two', side('two'), () => 'k')
          .beComplete()
          .rule({ id: ID })
      },
    ],
    [
      'smells.duplicateBodies()',
      (p) => smells.duplicateBodies(p).inFolder('**/in/two/**').minLines(3).rule({ id: ID }),
    ],
    [
      'smells.inconsistentSiblings()',
      (p) =>
        smells
          .inconsistentSiblings(p)
          .inFolder('**/in/**')
          .forPattern(call('eval'))
          .rule({ id: ID }),
    ],
  ]
  it.each(kinds)('%s says in which files it examined a subject', (_name, rule) => {
    const over = (text: string) => `// eess-exclude ${ID}: left over\n${text}`
    const { tsconfig, dir } = app({
      'src/in/one/a.ts': 'export class A {}\n' + BODY('a'),
      'src/in/two/b.ts': over('export class B {}\n') + BODY('b'),
      'src/in/two/c.ts': 'export class C {}\nexport const c = 1\n',
      'src/out/d.ts': over('export class D {}\n') + BODY('d'),
    })
    const p = project(tsconfig)
    const alone = said(dir, () => rule(p).check())
    expect(alone.stale).toEqual([`src/in/two/b.ts:1 ${WAIVES_NOTHING}`])
    expect(rule(p).violations().length - alone.others).toBe(2)
  })
})

describe('a rule that did not judge says nothing of its waivers (ADR-028 clause 1)', () => {
  /** A project whose one call of `eval` is waived, so its waiver is in use. */
  const inUse = () => app({ 'src/f.ts': 'export function f(): void {}\n', 'tools/b.ts': IN_USE })

  it('a selector that matches nothing is the finding, and not the waivers it left unread', () => {
    const { tsconfig, dir } = inUse()
    // `toolz`: a misspelt folder. The remedy is to mend it, and not to delete a waiver in use.
    const misspelt = noEval(tsconfig, 'toolz')
    expect(said(dir, () => misspelt.check())).toEqual({ stale: [], others: 1 })
    expect(said(dir, () => misspelt.warn())).toEqual({ stale: [], others: 1 })
    // Mended, it judges, and the waiver is in use.
    expect(said(dir, () => noEval(tsconfig, 'tools').check())).toEqual({ stale: [], others: 0 })
  })

  it('a subject the rule could not judge is the finding, whatever its waivers met elsewhere', () => {
    const { tsconfig, dir } = inUse()
    const unread = functions(project(tsconfig))
      .should()
      .satisfy({
        description: 'have a readable owner',
        evaluate: (elements, ctx) =>
          elements.slice(0, 1).map((f) => ({
            rule: ctx.rule,
            element: f.getName() ?? 'f',
            file: f.getSourceFile().getFilePath(),
            line: f.getStartLineNumber(),
            message: 'the owner could not be read',
            bypassFilters: true,
          })),
      })
      .rule({ id: ID })
    expect(said(dir, () => unread.check())).toEqual({ stale: [], others: 1 })
  })

  it('…and at the end of a run none is said for an id of which one rule did not judge', () => {
    const { tsconfig, dir } = inUse()
    // The first rule judges and has no finding in tools/; the second is the waiver's, misspelt.
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'toolz')]
    for (const rules of [halves, [...halves].reverse()]) {
      expect(
        said(dir, () => {
          checkAll(rules)
        }),
      ).toEqual({ stale: [], others: 1 })
      expect(
        said(dir, () => {
          finishPreset(mergeCollectResults(rules.map((r) => r.violations())))
        }),
      ).toEqual({ stale: [], others: 1 })
    }
  })

  it('…but it is said for every other id of that run', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': `export function f(): void {}\n${LEFT_OVER}`,
      'tools/b.ts': IN_USE,
    })
    const other = functions(project(tsconfig))
      .that()
      .resideInFolder('**/toolz')
      .should()
      .notContain(call('alert'))
      .rule({ id: 'demo/no-alert' })
    expect(
      said(dir, () => {
        checkAll([noEval(tsconfig, 'src'), noEval(tsconfig, 'tools'), other])
      }),
    ).toEqual({ stale: [`src/f.ts:2 ${WAIVES_NOTHING}`], others: 1 })
  })
})

describe("a waiver in another package's file is that package's to answer for (ADR-028 clause 2)", () => {
  /** Two packages of one repository, `a` importing `b`'s sources by its name, each with `ID`'s rule. */
  function monorepo(inB: string): { dir: string } {
    const compilerOptions = {
      strict: true,
      module: 'Node16',
      moduleResolution: 'Node16',
      target: 'ES2022',
      skipLibCheck: true,
    }
    const config = JSON.stringify({ compilerOptions, include: ['src/**/*.ts'] })
    const { dir } = app({
      'package.json': '{"type":"module","workspaces":["packages/*"]}',
      'packages/a/package.json': '{"name":"@org/a","type":"module"}',
      'packages/a/tsconfig.json': config,
      'packages/a/src/index.ts':
        "import { c } from '@org/b'\nexport function a(): unknown {\n  return c()\n}\n",
      'packages/b/package.json':
        '{"name":"@org/b","type":"module","exports":"./src/index.ts","types":"./src/index.ts"}',
      'packages/b/tsconfig.json': config,
      'packages/b/src/index.ts': inB,
    })
    fs.writeFileSync(
      path.join(dir, 'tsconfig.json'),
      JSON.stringify({ compilerOptions, include: ['packages/*/src/**/*.ts'] }),
    )
    fs.mkdirSync(path.join(dir, 'node_modules/@org'), { recursive: true })
    fs.symlinkSync('../../packages/b', path.join(dir, 'node_modules/@org/b'))
    return { dir }
  }
  /** `ID`'s rule over one package's own folder, as a shared rule is written for each package. */
  const of = (dir: string, pkg: string) =>
    functions(project(path.join(dir, `packages/${pkg}/tsconfig.json`)))
      .that()
      .resideInFolder(`**/${pkg}/src`)
      .should()
      .notContain(call('eval'))
      .rule({ id: ID })

  it("the rule of one package says nothing of a waiver its neighbour's rule uses", () => {
    const { dir } = monorepo(`// eess-exclude ${ID}: b may\nexport const c = () => eval('2')\n`)
    const read = project(path.join(dir, 'packages/a/tsconfig.json'))
      .getSourceFiles()
      .map((f) => path.relative(dir, f.getFilePath()))
    // The neighbour's file is one of the project's, or this would show nothing.
    expect(read).toContain('packages/b/src/index.ts')
    expect(thrown(dir, () => of(dir, 'a').check())).toEqual([])
    expect(thrown(dir, () => of(dir, 'b').check())).toEqual([])
  })

  it('a waiver left there is the finding of the package that holds it, and of a root project over both', () => {
    const { dir } = monorepo(`export function c(): void {}\n${LEFT_OVER}`)
    const stale = [`packages/b/src/index.ts:2 ${WAIVES_NOTHING}`]
    expect(thrown(dir, () => of(dir, 'a').check())).toEqual([])
    expect(thrown(dir, () => of(dir, 'b').check())).toEqual(stale)
    const root = functions(project(path.join(dir, 'tsconfig.json')))
      .should()
      .notContain(call('eval'))
      .rule({ id: ID })
    expect(thrown(dir, () => root.check())).toEqual(stale)
  })

  it('a waiver there is read where the rule has a finding in that file, as before', () => {
    const { dir } = monorepo(`${LEFT_OVER}${IN_USE}export const again = () => eval('3')\n`)
    const all = functions(project(path.join(dir, 'packages/a/tsconfig.json')))
      .should()
      .notContain(call('eval'))
      .rule({ id: ID })
    // The rule judges the neighbour's file: its finding there, and its own waiver that meets none.
    expect(said(dir, () => all.check())).toEqual({
      stale: [`packages/b/src/index.ts:1 ${WAIVES_NOTHING}`],
      others: 1,
    })
  })
})

describe("a project's own files are those its tsconfig takes in (ADR-028 clause 2)", () => {
  const compilerOptions = {
    strict: true,
    module: 'Node16',
    moduleResolution: 'Node16',
    target: 'ES2022',
    skipLibCheck: true,
  }
  const MANIFEST = '{"type":"module"}'
  const taking = (...include: string[]) => JSON.stringify({ compilerOptions, include })
  /** `ID`'s rule over the files under `folder`, of the project of `tsconfig` in `dir`. */
  const over = (dir: string, tsconfig: string, folder: string) =>
    functions(project(path.join(dir, tsconfig)))
      .that()
      .resideInFolder(folder)
      .should()
      .notContain(call('eval'))
      .rule({ id: ID })
  /** That the project of `tsconfig` holds `file`, or a test of its silence would show nothing. */
  const holds = (dir: string, tsconfig: string, file: string) => {
    const files = project(path.join(dir, tsconfig)).getSourceFiles()
    expect(files.map((f) => path.relative(dir, f.getFilePath()))).toContain(file)
  }

  it('a rules package whose tsconfig includes the packages says it of them', () => {
    const { dir } = app({
      'tools/arch/package.json': MANIFEST,
      'tools/arch/tsconfig.json': taking('../../packages/*/src/**/*.ts'),
      'packages/c/package.json': MANIFEST,
      'packages/c/src/k.ts': LEFT_OVER,
      'packages/c/src/f.ts': 'export function f(): void {}\n',
    })
    const rule = over(dir, 'tools/arch/tsconfig.json', '**/packages/*/src')
    expect(thrown(dir, () => rule.check())).toEqual([`packages/c/src/k.ts:1 ${WAIVES_NOTHING}`])
  })

  it('packages under one manifest, joined by a path alias, each answer for their own', () => {
    const paths = { '@org/b': ['./packages/b/src/index.ts'] }
    const { dir } = app({
      'package.json': MANIFEST,
      'tsconfig.base.json': JSON.stringify({
        compilerOptions: { ...compilerOptions, baseUrl: '.', paths },
      }),
      ...Object.fromEntries(
        ['a', 'b'].map((p) => [
          `packages/${p}/tsconfig.json`,
          JSON.stringify({ extends: '../../tsconfig.base.json', include: ['src/**/*.ts'] }),
        ]),
      ),
      'packages/a/src/index.ts':
        "import { run } from '@org/b'\nexport function a(): unknown {\n  return run()\n}\n",
      'packages/b/src/index.ts': IN_USE,
    })
    holds(dir, 'packages/a/tsconfig.json', 'packages/b/src/index.ts')
    const of = (p: string) => over(dir, `packages/${p}/tsconfig.json`, `**/${p}/src`)
    expect(thrown(dir, () => of('a').check())).toEqual([])
    expect(thrown(dir, () => of('b').check())).toEqual([])
  })

  /** A package with a tsconfig for `src` and one for `test`, which imports it and takes in `include`. */
  const twoConfigs = (...include: string[]) =>
    app({
      'package.json': MANIFEST,
      'tsconfig.src.json': taking('src/**/*.ts'),
      'tsconfig.test.json': taking(...include),
      'src/f.ts': IN_USE,
      'test/f.test.ts': "import { run } from '../src/f.js'\nexport const t = () => run()\n",
    }).dir
  const halves = (dir: string) => [
    over(dir, 'tsconfig.src.json', 'src'),
    over(dir, 'tsconfig.test.json', 'test'),
  ]

  it('two tsconfigs of one package each answer for the files they take in', () => {
    const dir = twoConfigs('test/**/*.ts')
    holds(dir, 'tsconfig.test.json', 'src/f.ts')
    for (const rule of halves(dir)) expect(thrown(dir, () => rule.check())).toEqual([])
  })

  it('…and where both take a file in, each rule alone speaks of the folder it examined, and the run folds them', () => {
    const dir = twoConfigs('test/**/*.ts', 'src/**/*.ts')
    for (const rule of halves(dir)) expect(thrown(dir, () => rule.check())).toEqual([])
    expect(over(dir, 'tsconfig.test.json', 'test').violations()).toHaveLength(1)
    expect(
      thrown(dir, () => {
        checkAll(halves(dir))
      }),
    ).toEqual([])
  })

  it('what is left open: a tsconfig that names an entry alone takes in no other file', () => {
    const { dir } = app({
      'package.json': MANIFEST,
      'tsconfig.entry.json': JSON.stringify({ compilerOptions, files: ['src/index.ts'] }),
      'src/index.ts': "export { x } from './left.js'\nexport function f(): void {}\n",
      'src/left.ts': LEFT_OVER,
    })
    holds(dir, 'tsconfig.entry.json', 'src/left.ts')
    expect(thrown(dir, () => over(dir, 'tsconfig.entry.json', 'src').check())).toEqual([])
  })

  it('a project taken in hand: the files its tsconfig takes in and those made in it, not an imported one', () => {
    const { dir } = app({
      'package.json': MANIFEST,
      'packages/a/tsconfig.json': taking('src/**/*.ts'),
      'packages/a/src/f.ts': `import { run } from '../../b/src/f.js'\nexport const g = () => run()\n${LEFT_OVER}`,
      'packages/b/src/f.ts': IN_USE,
    })
    const inHand = project(path.join(dir, 'packages/a/tsconfig.json'))
    inHand._project.createSourceFile(path.join(dir, 'packages/a/src/made.ts'), LEFT_OVER)
    const rule = functions(inHand)
      .that()
      .resideInFolder('**/a/src')
      .should()
      .notContain(call('eval'))
      .rule({ id: ID })
    expect(thrown(dir, () => rule.check()).sort()).toEqual([
      `packages/a/src/f.ts:3 ${WAIVES_NOTHING}`,
      `packages/a/src/made.ts:1 ${WAIVES_NOTHING}`,
    ])
  })
})

describe('what a waiver that waives nothing is told (ADR-028 clause 1)', () => {
  it('that an exclusion of the rule takes the finding under it first, where the rule has one', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'tools/b.ts': IN_USE,
    })
    const rule = () => noEval(tsconfig, 'tools').excluding(/eval/).expectAllExcluded()
    const [found] = rule().violations()
    expect(thrown(dir, () => rule().check())).toEqual([`tools/b.ts:1 ${WAIVES_NOTHING}`])
    expect(found?.message).toContain('or an exclusion of the rule (`.excluding(…)`) takes it first')
    const [plain] = noEval(tsconfig, 'src').violations()
    expect(plain?.message).not.toContain('exclusion of the rule')
  })

  it('to take its id out of a comment that names other rules too, and not to remove the comment', () => {
    const both = `// eess-exclude ${ID}, demo/no-alert: the tools may\nexport const run = () => eval('1')\n`
    const { tsconfig, dir } = app({ 'tools/b.ts': both })
    const alert = functions(project(tsconfig))
      .should()
      .notContain(call('alert'))
      .rule({ id: 'demo/no-alert' })
    expect(thrown(dir, () => noEval(tsconfig, 'tools').check())).toEqual([])
    const [found] = alert.violations()
    expect(found?.suggestion).toMatch(
      /^Take 'demo\/no-alert' out of the comment, which names other rules too, and remove the comment if none is left; or, /,
    )
  })
})

describe('collectViolations() folds as the commands do (ADR-028 clause 7)', () => {
  it('hands on no finding for a waiver that another of its rules uses', () => {
    const { tsconfig, dir } = app({
      'src/f.ts': `export function f(): void {}\n${LEFT_OVER}`,
      'tools/b.ts': IN_USE,
    })
    const halves = [noEval(tsconfig, 'src'), noEval(tsconfig, 'tools')]
    for (const rules of [halves, [...halves].reverse()]) {
      const found = collectViolations(...rules)
      const places = (all: typeof found) =>
        all.map((v) => `${path.relative(dir, v.file)}:${String(v.line)}`)
      expect(places(found)).toEqual(['src/f.ts:2'])
      resetCommentSuppression()
      // The kernel's own, which runs each rule's `check()` and harvests what it throws.
      const spy = vi.spyOn(process.stderr, 'write').mockImplementation(() => true)
      expect(places(kernel.collectViolations(...rules))).toEqual(['src/f.ts:2'])
      spy.mockRestore()
      resetCommentSuppression()
    }
  })
})

describe("a preset's warning rule writes nothing that the preset's end then drops (ADR-028 clause 7)", () => {
  /** A preset of two rules of `ID`, each dispatched as a warning, and what it writes and throws. */
  function preset(tsconfig: string): { written: string; threw: boolean } {
    const written: string[] = []
    const spy = vi.spyOn(process.stderr, 'write').mockImplementation((text) => {
      written.push(String(text))
      return true
    })
    try {
      const parts = ['src', 'tools'].map((folder) =>
        dispatchRule(noEval(tsconfig, folder), ID, 'warn', undefined),
      )
      finishPreset(mergeCollectResults(parts))
      return { written: written.join(''), threw: false }
    } catch (err) {
      if (!(err instanceof ArchRuleError)) throw err
      return { written: written.join(''), threw: true }
    } finally {
      spy.mockRestore()
    }
  }

  it('a waiver the second rule uses is said by neither', () => {
    const { tsconfig } = app({
      'src/f.ts': 'export function f(): void {}\n',
      'tools/b.ts': IN_USE,
    })
    expect(preset(tsconfig)).toEqual({ written: '', threw: false })
  })

  it('…and one that neither uses is said once, at the end, as an error', () => {
    const { tsconfig } = app({
      'src/f.ts': `export function f(): void {}\n${LEFT_OVER}`,
      'tools/b.ts': IN_USE,
    })
    const { written, threw } = preset(tsconfig)
    expect(threw).toBe(true)
    expect(written.match(/This waiver waives nothing: '[^']*'/g)).toEqual([
      `This waiver waives nothing: '${ID}'`,
    ])
  })
})
