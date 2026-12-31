import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import type { ArchViolation } from '@nielspeter/eess'
import {
  calls,
  classes,
  functions,
  modules,
  not,
  project,
  resideInFile,
  resideInFolder,
  slices,
  smells,
  types,
} from '../src/index.js'
import type { ArchProject } from '../src/index.js'
import { dependOn } from '../src/conditions/dependency.js'
import { layeredArchitecture, strictBoundaries } from '../src/presets/index.js'

/**
 * Bug 1225: a glob with braces is what the globs that they make are, each by itself. It was read as one text, and a
 * text that begins with `{` is of another kind than its halves: two absolute folders in braces were asked of a path's
 * name from the tsconfig's folder, and found nothing. A `**` + `/` that opens a half wanted a folder before it, a
 * closing `/**` did not name its own folder or package, and a `../` was read as a range of letters.
 */
const code = (name: string) => `export class ${name} {}
export interface I${name} { a: string }
export function f${name}(a: number): number { const b = a + 1; const c = b * 2; return b + c * 3 }
f${name}(1)
`
/** A body long enough for the detector of twin bodies. */
const NAMES = Array.from({ length: 24 }, (_, at) => `n${String(at)}`)
const twin = (name: string) => `export function twin${name}(raw: Record<string, string>) {
${NAMES.map((one) => `  const ${one} = raw.${one}\n`).join('')}  return [${NAMES.join(', ')}]
}
`
/** The files that others import, and those that import one thing each. */
const IMPORTED = ['src/infra/x', 'src/infra/deep/y', 'src/old/z', 'infra/t', 'old/u']
const IMPORTS: Record<string, string> = {
  infra: '../infra/x.js',
  deep: '../infra/deep/y.js',
  old: '../old/z.js',
  'top-infra': '../../infra/t.js',
  'top-old': '../../old/u.js',
  zod: 'zod',
  'zod-sub': 'zod/v4',
  pg: 'pg',
  gone: '../gone/x.js',
  other: 'other',
}

let root = ''
let p: ArchProject
beforeAll(() => {
  root = realpathSync(mkdtempSync(join(tmpdir(), 'eess-1225-')))
  const compilerOptions = { module: 'esnext', moduleResolution: 'bundler', types: [] }
  const files: Record<string, string> = {
    'package.json': '{ "type": "module" }',
    'tsconfig.json': JSON.stringify({ compilerOptions, include: ['src', 'infra', 'old'] }),
  }
  for (const file of IMPORTED) files[`${file}.ts`] = code(file.slice(-1).toUpperCase())
  for (const file of ['src/infra/x', 'src/old/z']) files[`${file}.ts`] += twin(file.slice(-1))
  for (const [name, from] of Object.entries(IMPORTS)) {
    files[`src/app/${name}.ts`] = `import * as x from '${from}'\nexport const v = x\n`
  }
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, file)), { recursive: true })
    writeFileSync(join(root, file), text)
  }
  p = project(join(root, 'tsconfig.json'))
})
afterAll(() => rmSync(root, { recursive: true, force: true }))

type Judged = { violations(): ArchViolation[] }
/** Where a rule finds something: each file once, from the project's folder and without its ending. */
const filesOf = (rule: Judged) => {
  const files = rule.violations().map((v) => v.file.replace(`${root}/`, '').replace(/\.ts$/, ''))
  return [...new Set(files)].sort()
}
const app = () => modules(p).that().resideInFolder('src/app')
const said = (builders: Judged[], id: string): Judged => ({
  violations: () => builders.flatMap((b) => b.violations()).filter((v) => v.ruleId === id),
})
const LAYERS = { outer: 'src/none/**', app: 'src/app/**' }

type Door = (glob: string) => Judged
/** What a glob names is found: a glob with braces finds what one of its halves does. */
const SELECTIONS: Record<string, Door> = {
  'modules().resideInFolder()': (g) => modules(p).that().resideInFolder(g).should().notExist(),
  'classes().resideInFolder()': (g) => classes(p).that().resideInFolder(g).should().notExist(),
  'functions().resideInFolder()': (g) => functions(p).that().resideInFolder(g).should().notExist(),
  'types().resideInFolder()': (g) => types(p).that().resideInFolder(g).should().notExist(),
  'calls().resideInFolder()': (g) => calls(p).that().resideInFolder(g).should().notExist(),
}
const FILE_SELECTIONS: Record<string, Door> = {
  'modules().resideInFile()': (g) => modules(p).that().resideInFile(g).should().notExist(),
  'modules().havePathMatching()': (g) => modules(p).that().havePathMatching(g).should().notExist(),
  'classes().resideInFile()': (g) => classes(p).that().resideInFile(g).should().notExist(),
  'functions().resideInFile()': (g) => functions(p).that().resideInFile(g).should().notExist(),
  'types().resideInFile()': (g) => types(p).that().resideInFile(g).should().notExist(),
  'calls().resideInFile()': (g) => calls(p).that().resideInFile(g).should().notExist(),
}
const BANS: Record<string, Door> = {
  'notImportFrom()': (g) => app().should().notImportFrom(g),
  'onlyHaveTypeImportsFrom()': (g) => app().should().onlyHaveTypeImportsFrom(g),
  'the filter importFrom()': (g) => app().and().importFrom(g).should().notExist(),
  restrictedPackages: (g) =>
    said(
      layeredArchitecture(p, {
        layers: LAYERS,
        restrictedPackages: { 'src/none/**': [g] },
        report: 'builders',
      }),
      'preset/layered/restricted-packages',
    ),
}
/** What a glob names is let through: what is left to find is what none of the halves names. */
const EXEMPTIONS: Record<string, Door> = {
  'not(resideInFolder())': (g) =>
    modules(p)
      .that()
      .satisfy(not(resideInFolder(g)))
      .should()
      .notExist(),
  'classes().should().resideInFolder()': (g) => classes(p).should().resideInFolder(g),
  'functions().should().resideInFolder()': (g) => functions(p).should().resideInFolder(g),
}
const FILE_EXEMPTIONS: Record<string, Door> = {
  'not(resideInFile())': (g) =>
    modules(p)
      .that()
      .satisfy(not(resideInFile(g)))
      .should()
      .notExist(),
  'classes().should().resideInFile()': (g) => classes(p).should().resideInFile(g),
}
const ALLOWANCES: Record<string, Door> = {
  'onlyImportFrom()': (g) => app().should().onlyImportFrom(g),
  'dependOn()': (g) => app().should().satisfy(dependOn(g)),
  'the filter notImportFrom()': (g) => app().and().notImportFrom(g).should().notExist(),
  shared: (g) =>
    said(
      layeredArchitecture(p, { layers: LAYERS, shared: [g], strict: true, report: 'builders' }),
      'preset/layered/innermost-isolation',
    ),
}

/** The halves of a glob in braces, by what was wrong with them there. */
const FOLDERS: Record<string, () => string[]> = {
  'an absolute folder': () => [`${root}/src/infra/**`, `${root}/src/old/**`],
  'an absolute folder beside one of the project': () => ['src/infra/**', `${root}/old/**`],
  'a folder of any place, directly beside the tsconfig': () => ['**/infra/**', '**/old/**'],
}
/** Where a folder is asked, and not a file or an import, which lie below it. */
const ITS_OWN: Record<string, () => string[]> = {
  'a closing /**, of a file directly in the folder': () => ['src/infra/**', 'src/old/**'],
}
const FILES: Record<string, () => string[]> = {
  'an absolute path': () => [`${root}/src/infra/*.ts`, `${root}/src/old/**`],
  'an absolute path beside one of the project': () => ['src/infra/*.ts', `${root}/old/**`],
  'a path of any place, directly beside the tsconfig': () => ['**/infra/*.ts', '**/old/**'],
}
const TARGETS: Record<string, () => string[]> = {
  ...FOLDERS,
  'a closing /**, of a package': () => ['zod/**', 'pg/**'],
  'a step up, which is no range': () => ['src/infra/**', '../gone/**'],
}

/** At each door the braces find what their halves find, or let through what one of them does. */
const agrees = (
  doors: Record<string, Door>,
  forms: Record<string, () => string[]>,
  lets: boolean,
) =>
  describe.each(Object.entries(doors))('%s', (_, door) => {
    it.each(Object.entries(forms))('%s', (_, halves) => {
      const [one = '', other = ''] = halves()
      const [ofOne, ofOther] = [filesOf(door(one)), filesOf(door(other))]
      const either = lets
        ? ofOne.filter((file) => ofOther.includes(file))
        : [...new Set([...ofOne, ...ofOther])].sort()
      // Neither half says it all.
      expect(either).not.toEqual(ofOne)
      expect(either).not.toEqual(ofOther)
      expect(filesOf(door(`{${one},${other}}`))).toEqual(either)
      expect(filesOf(door(`{${other},{${one},none}}`))).toEqual(either)
    })
  })

describe('a selection finds what each half of the braces finds', () => {
  agrees(SELECTIONS, { ...FOLDERS, ...ITS_OWN }, false)
  agrees(FILE_SELECTIONS, FILES, false)
})
describe('a selection by not(…), and a condition, leave out what each half does', () => {
  agrees(EXEMPTIONS, { ...FOLDERS, ...ITS_OWN }, true)
  agrees(FILE_EXEMPTIONS, FILES, true)
})
describe('a ban finds what each half finds', () => {
  agrees(BANS, TARGETS, false)
})
describe('an allowance lets through what each half does', () => {
  agrees(ALLOWANCES, TARGETS, true)
})

// The four forms by name, so that the test above does not compare two readings that are wrong alike.
describe('what the four forms name', () => {
  const inApp = (...names: string[]) => names.map((name) => `src/app/${name}`).sort()
  const others = (...names: string[]) =>
    inApp(...Object.keys(IMPORTS).filter((name) => !names.includes(name)))
  const FORMS: [string, () => string, string[]][] = [
    ['beginning', () => `{${root}/src/infra/**,${root}/src/old/**}`, ['infra', 'deep', 'old']],
    ['**/', () => '{**/infra/**,**/old/**}', ['infra', 'deep', 'old', 'top-infra', 'top-old']],
    ['/**', () => '{zod/**,pg/**}', ['zod', 'zod-sub', 'pg']],
    ['../', () => '{src/infra/**,../gone/**}', ['infra', 'deep', 'gone']],
  ]
  it.each(FORMS)('%s of an import', (_, glob, names) => {
    expect(filesOf(app().should().notImportFrom(glob()))).toEqual(inApp(...names))
    expect(filesOf(app().should().onlyImportFrom(glob()))).toEqual(others(...names))
    expect(filesOf(app().should().notImportFrom(`!${glob()}`))).toEqual(others(...names))
  })
  it.each([
    ['beginning', () => `{${root}/src/infra/**,${root}/src/old/**}`, IMPORTED.slice(0, 3)],
    ['**/', () => '{**/infra/**,**/old/**}', IMPORTED],
    ['/**', () => '{src/infra/**,src/old/**}', IMPORTED.slice(0, 3)],
    ['/** after the braces', () => 'src/{infra,old}/**', IMPORTED.slice(0, 3)],
  ])('%s of a folder', (_, glob, files) => {
    const found = filesOf(modules(p).that().resideInFolder(glob()).should().notExist())
    expect(found).toEqual([...files].sort())
  })
})

describe('what is no list of globs, and what the braces found as they are written, stays', () => {
  const found = (glob: string) =>
    filesOf(modules(p).that().resideInFile(glob).should().notExist()).map((file) => file.slice(4))
  it.each([
    ['src/infra/{w..y}.ts', ['infra/x']],
    ['src/infra/{x}.ts', []],
    ['src/infra/\\{x,y\\}.ts', []],
    ['src/infra/{x,y}+.ts', ['infra/x']],
    ['src/@(infra|{old,none})/*.ts', ['infra/x', 'old/z']],
    ['src/{infra,old}/{x,z}.ts', ['infra/x', 'old/z']],
    ['{src/infra/!x,src/old/z}.ts', ['old/z']],
    ['{!src/infra/x,src/old/z}.ts', ['old/z']],
    ['{,src/old/z.ts}', ['old/z']],
  ])('%s', (glob, files) => {
    expect(found(glob)).toEqual(files)
  })
  it('a ban on what is below a package lets its own name through', () => {
    const below = app().should().notImportFrom('{zod/**/*,pg/**/*}')
    expect(filesOf(below)).toEqual(['src/app/zod-sub'])
  })
  it('a half with a star at its beginning is read from the folder of the project', () => {
    // By itself `*` + `/infra/*.ts` is asked from the top of the disk.
    expect(filesOf(app().should().notImportFrom('{*/infra/*.ts,none}'))).toEqual(['src/app/infra'])
  })
})

describe('in other places that take a glob', () => {
  it('slices().assignedFrom()', () => {
    const ofTwo = slices(p).assignedFrom({ two: '{src/infra/**,src/old/**}', app: 'src/app/**' })
    expect(filesOf(ofTwo.should().notDependOn('two'))).toEqual([
      'src/app/deep',
      'src/app/infra',
      'src/app/old',
    ])
  })
  it('onlyBeImportedVia()', () => {
    const infra = () => modules(p).that().resideInFile('src/infra/x.ts').should()
    expect(filesOf(infra().onlyBeImportedVia('src/app/**'))).toEqual([])
    expect(filesOf(infra().onlyBeImportedVia('none/**'))).not.toEqual([])
    expect(filesOf(infra().onlyBeImportedVia(`{none/**,${root}/src/app/**}`))).toEqual([])
  })
  it('smells.duplicateBodies().inFolder()', () => {
    const twins = (glob: string) => filesOf(smells.duplicateBodies(p).inFolder(glob))
    expect(twins('src/**')).not.toEqual([])
    expect(twins('{**/none/**,src/infra/**}')).toEqual([])
    expect(twins(`{${root}/src/infra/**,${root}/src/old/**}`)).toEqual(twins('src/**'))
  })
})

/** What a rule says of a glob of its own: findings of the rule file, and of no file of the project. */
const told = (rule: Judged) =>
  rule.violations().flatMap((v) => (v.bypassFilters === true ? [v.message] : []))

describe('each half is asked for the faults of its text', () => {
  // By itself each can match no path, whatever the project holds, and beside a live one it was passed over.
  const AT_FAULT = ['./src/infra/**', '../src/infra/**', '*/infra/**']
  const rule = (glob: string) =>
    modules(p).that().resideInFolder(glob).should().notImportFrom('**/none/**')
  it.each(AT_FAULT)('%s in a selection', (half) => {
    expect(told(rule(half))).toHaveLength(1)
    for (const glob of [`{${half},infra/**}`, `{infra/**,{none/**,${half}}}`]) {
      const [message = '', ...more] = told(rule(glob))
      expect(more).toEqual([])
      expect(message).toContain(
        'holds a glob in its braces that by itself can match nothing in any project',
      )
      expect(message).toContain(`"${half}"`)
      expect(told(modules(p).that().resideInFolder(glob).should().notExist())).toHaveLength(1)
    }
  })
  it('each of two', () => {
    const halves = ['./src/infra/**', '*/old/**']
    expect(told(rule(`{${halves.join(',infra/**,')}}`))).toEqual(
      halves.map((half): unknown => expect.stringContaining(`any project: "${half}"`)),
    )
  })
  it.each(AT_FAULT)('%s in what a detector or a preset looks for', (half) => {
    const twins = (glob: string) => smells.duplicateBodies(p).inFolder(glob)
    expect(told(twins('{src/infra/**,src/old/**}'))).toEqual([])
    expect(told(twins(`{${half},src/**}`))).toEqual([
      expect.stringContaining(`by itself can match nothing in any project: "${half}"`),
    ])
    const boundaries = (folders: string) =>
      told(
        said(strictBoundaries(p, { folders, report: 'builders' }), 'preset/boundaries/discovery'),
      )
    const folder = half.replace('/**', '')
    expect(boundaries('{src/infra,src/old}')).toEqual([])
    for (const folders of [folder, `{${folder},src/old}`]) {
      expect(boundaries(folders)).toEqual([
        expect.stringContaining(`Discovery matched 0 subjects for glob '${folder}'`),
      ])
    }
  })
  it('once by each rule, of a glob that is asked of a file and of its folder', () => {
    const shared = ['{./src/infra/**,src/old/**}']
    const rules = strictBoundaries(p, { folders: 'src/{app,old}', shared, report: 'builders' })
    const each = rules.map((one) => told(said([one], 'preset/boundaries/shared-isolation')))
    const once = [expect.stringContaining('any project: "./src/infra/**"')]
    expect(each.filter((found) => found.length > 0)).toEqual([once, once])
  })
  it('not one that is left out, nor one of an import, which is a text too', () => {
    const but = modules(p)
      .that()
      .satisfy(not(resideInFolder('{./src/infra/**,infra/**}')))
    expect(told(but.should().notImportFrom('**/none/**'))).toEqual([])
    expect(told(rule('!{./src/infra/**,infra/**}'))).toEqual([])
    expect(told(app().should().notImportFrom('{../gone/**,zod}'))).toEqual([])
  })

  // A glob written as the import is (bug 1181), and one of a folder or a scope alone (bug 1207).
  it.each([
    ['../infra/*', '**/infra/*', 'infra'],
    ['../old/*', 'src/old/*', 'old'],
    ['src/infra', 'src/infra/**', 'deep'],
    ['src/old', 'src/old/**', 'old'],
  ])('%s in a ban', (half, write, finds) => {
    const [message = '', ...more] = told(app().should().notImportFrom(`{zod,${half}}`))
    expect(more).toEqual([])
    expect(message).toContain(`"${half}" (in the braces of "{zod,${half}}")`)
    expect(message).toMatch(/, in the place of "[^"]+" in the braces/)
    expect(message).toContain(`"${write}"`)
    const mended = app().should().notImportFrom(`{zod,${write}}`)
    expect(told(mended)).toEqual([])
    expect(filesOf(mended)).toContain(`src/app/${finds}`)
  })
  it('not braces that look like a folder, of which no half is one', () => {
    for (const glob of ['src/inf*', '*/old', '{src/inf*,*/old}']) {
      expect(told(app().should().notImportFrom(glob))).toEqual([])
    }
    // Each half is one: they are told of as one text.
    expect(told(app().should().notImportFrom('{src/infra,src/old}'))[0]).toContain(
      '"{src/infra,src/old}/**"',
    )
  })
  it('one in what an allowance takes out', () => {
    const only = (glob: string) => app().should().onlyImportFrom(glob)
    expect(told(only('!{zod,../infra/*}'))[0]).toContain('"../infra/*" (in the braces of ')
    expect(told(only('!{zod,src/infra}'))[0]).toContain('"src/infra" (in the braces of ')
    expect(told(only('!{zod,src/infra/**}'))).toEqual([])
  })
})

// What was told before the halves were read is told still, or finds what the rule is written for.
describe('no rule that said something is silent', () => {
  it.each([
    '{zod/**,*/none/**}',
    '{fs,*/none/**}',
    '{*/none/**,*/app/none/**}',
    '{*/none/*.ts,./none}',
    '{./none*,[n]*/*.ts}',
    '{./src/[io]*,*/src/infra/**}',
    '{*/src/inf*/**,./old/*}',
    '{src/none/*,./src/{infra,old}}',
    '{./src/inf*/**,src/none}',
    '{./src/old/**,[n]*/*.ts}',
    '{none/**,*/infra/x/**}',
    '{./infra/none,{*/infra/none/**,node:fs}}',
    '{*/src/{infra,old}/**,./src/infra/**}',
    '{./src/app/**/*.ts,**/{none,gone}}',
    '{*/src/app/**,./{infra,old}/**,./src/infra/deep/**}',
  ])('%s', (glob) => {
    const said = [
      modules(p).that().resideInFolder(glob).should().notImportFrom('**/none/**'),
      modules(p).that().resideInFile(glob).should().notImportFrom('**/none/**'),
    ].map((rule) => told(rule).length)
    expect(said).not.toContain(0)
  })
})

describe('braces that make more globs than are read', () => {
  const names = (many: number) =>
    `{${Array.from({ length: many }, (_, at) => `n${String(at)}`).join(',')}}`
  const doors: Record<string, Door> = {
    'a selection': (g) => modules(p).that().resideInFolder(g).should().notExist(),
    'a ban': (g) => app().should().notImportFrom(g),
    'an allowance': (g) => app().should().onlyImportFrom(g),
  }
  it.each(Object.entries(doors))('%s is refused by their number', (_, door) => {
    expect(() => door(`${names(257)}/**`).violations()).toThrow(
      /make 257 globs, and eess reads 256 of one glob at the most: write two rules, or braces with fewer halves/,
    )
    expect(() => door(`{src/infra,${names(255)}}/**`).violations()).not.toThrow()
  })
})
