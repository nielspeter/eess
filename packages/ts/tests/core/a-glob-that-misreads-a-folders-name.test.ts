import path from 'node:path'
import { describe, it, expect } from 'vitest'
import {
  call,
  dependOn,
  modules,
  or,
  project,
  resideInFolder,
  smells,
  workspace,
} from '../../src/index.js'
import type { ArchViolation } from '@nielspeter/eess'
import { notExist } from '../../src/conditions/structural.js'

/**
 * Bug 1118: a glob written with a folder's real name, where the glob language reads part of that
 * name as syntax, matches another path than the folder the author sees. In a condition, and in an
 * import predicate under a rule of absence, that was a pass over the import the rule forbids.
 *
 * The fixture holds the folders a Next.js App Router project has: route groups `(staff)` and
 * `(shop)`, the dynamic routes `[slug]`, `[...rest]` and `[[...opt]]`, an intercepting route
 * `(.)photo`, a slot `@slot`, and a folder `{a,b}`. `src/app/(shop)/home/page.ts` imports
 * `(staff)/layout.ts`; `src/probe/all.ts` imports a file of each of the others, and
 * `src/alias/all.ts` imports `@/app/(staff)/layout`, by an alias of `./src/*`.
 */
const p = project(path.resolve(import.meta.dirname, '../fixtures/folder-names/tsconfig.json'))

const home = () => modules(p).that().resideInFile('src/app/\\(shop\\)/home/page.ts').should()
const probe = () => modules(p).that().resideInFile('src/probe/all.ts').should()

/** The one finding a misread glob is: of the rule itself, and not softened. */
function misread(found: ArchViolation[], glob: string, folder: string): string {
  expect(found).toHaveLength(1)
  const message = found[0]?.message ?? ''
  expect(found[0]?.element).toBe(glob)
  expect(message).toContain(JSON.stringify(glob))
  expect(message).toContain(JSON.stringify(folder))
  expect(message).toContain('cannot be suppressed')
  return message
}

describe("a glob that reads a folder's real name as syntax (bug 1118)", () => {
  it('fails notImportFrom over a route group, and names the folder and both ways to write it', () => {
    const found = home().notImportFrom('src/app/(staff)/**').violations()
    const message = misread(found, 'src/app/(staff)/**', 'src/app/(staff)')
    expect(message).toContain('"src/app/\\\\(staff\\\\)/**"')
    expect(message).toContain('"src/app/[(]staff[)]/**"')
    expect(message).toContain('does not name "src/app/(staff)", which exists (2 paths')
  })

  it('the two ways it names find the import', () => {
    for (const glob of ['src/app/\\(staff\\)/**', 'src/app/[(]staff[)]/**']) {
      const found = home().notImportFrom(glob).violations()
      expect(found).toHaveLength(1)
      expect(found[0]?.message).toContain('which matches forbidden')
    }
  })

  it('fails the glob that is not anchored at the root too', () => {
    misread(home().notImportFrom('**/(staff)/**').violations(), '**/(staff)/**', 'src/app/(staff)')
  })

  it('fails notImportFromWithOptions and onlyHaveTypeImportsFrom', () => {
    const glob = 'src/app/(staff)/**'
    misread(
      home().notImportFromWithOptions([glob], { ignoreTypeImports: true }).violations(),
      glob,
      'src/app/(staff)',
    )
    misread(home().onlyHaveTypeImportsFrom(glob).violations(), glob, 'src/app/(staff)')
  })

  it('says why onlyImportFrom was red', () => {
    // Red before too, with "does not match any of [src/app/(shop)/**]" and no word of why.
    misread(
      home().onlyImportFrom('src/app/(shop)/**').violations(),
      'src/app/(shop)/**',
      'src/app/(shop)',
    )
    // One finding for each glob of the condition that is misread.
    const both = home().onlyImportFrom('src/app/(shop)/**', 'src/app/(staff)/**').violations()
    expect(both.map((found) => found.element)).toEqual(['src/app/(shop)/**', 'src/app/(staff)/**'])
  })

  it.each([
    ['src/app/[...rest]/**', 'src/app/[...rest]'],
    ['src/app/[[...opt]]/**', 'src/app/[[...opt]]'],
    ['src/app/{a,b}/**', 'src/app/{a,b}'],
    ['src/app/(.)photo/**', 'src/app/(.)photo'],
    ['src/app/(.)[q]/**', 'src/app/(.)[q]'],
    ['./src/app/(.)photo/**', 'src/app/(.)photo'],
  ])('fails %s, a folder name the glob language reads otherwise', (glob, folder) => {
    const message = misread(probe().notImportFrom(glob).violations(), glob, folder)
    // The way to write it that the finding gives is one that finds the import.
    const written = /write ("(?:[^"\\]|\\.)*")/.exec(message)?.[1]
    expect(written).toBeDefined()
    const remedy: unknown = JSON.parse(written ?? '""')
    expect(typeof remedy).toBe('string')
    const again = probe()
      .notImportFrom(typeof remedy === 'string' ? remedy : '')
      .violations()
    expect(again).toHaveLength(1)
    expect(again[0]?.message).toContain('which matches forbidden')
  })

  it.each(['src/app/[slug]/**', 'src/app/@slot/**'])(
    'leaves %s alone: the glob as written matches the folder',
    (glob) => {
      const found = probe().notImportFrom(glob).violations()
      expect(found).toHaveLength(1)
      expect(found[0]?.message).toContain('which matches forbidden')
    },
  )

  it('is not softened by warn(), an exclusion or a severity', () => {
    const rule = home().notImportFrom('src/app/(staff)/**').excluding(/.*/).expectAllExcluded()
    misread(rule.violations(), 'src/app/(staff)/**', 'src/app/(staff)')
    expect(() => {
      home().notImportFrom('src/app/(staff)/**').warn()
    }).toThrow(/Architecture violation \(1 found\)/)
  })

  it('is one finding for a rule and a text, however many conditions hold the text', () => {
    const found = home()
      .notImportFrom('src/app/(staff)/**')
      .andShould()
      .onlyHaveTypeImportsFrom('src/app/(staff)/**')
      .violations()
    misread(found, 'src/app/(staff)/**', 'src/app/(staff)')
  })

  it('passes a rule of absence over a folder that is not there', () => {
    for (const glob of ['src/app/(gone)/**', 'src/legacy/**', '**/(gone)/**']) {
      const found = home().notImportFrom(glob).violations()
      expect(found).toHaveLength(0)
      expect(found.examined).toBe(1)
    }
  })

  it('fails a condition that allows everything but the folder', () => {
    const glob = '!src/app/(staff)/**'
    for (const rule of [home().onlyImportFrom(glob), home().satisfy(dependOn(glob))]) {
      const message = misread(rule.violations(), glob, 'src/app/(staff)')
      expect(message).toContain('"!src/app/\\\\(staff\\\\)/**"')
    }
    const found = home().onlyImportFrom('!src/app/\\(staff\\)/**').violations()
    expect(found).toHaveLength(1)
    expect(found[0]?.message).toContain('which does not match any of')
    expect(home().onlyImportFrom('!src/app/(gone)/**').violations()).toHaveLength(0)
  })

  it.each(['src/app/(staff\\)/**', 'src/\\app/(staff)/**'])(
    'fails %s, which escapes a part of the path',
    (glob) => {
      misread(home().notImportFrom(glob).violations(), glob, 'src/app/(staff)')
    },
  )

  it('fails an import predicate, under a rule of absence and under one that asserts', () => {
    const glob = 'src/app/(staff)/**'
    const that = () => modules(p).that()
    const absent = (written: string) =>
      that().importFrom(written).should().satisfy(notExist()).violations()
    misread(absent(glob), glob, 'src/app/(staff)')
    misread(
      that().notImportFrom(glob).should().notImportFrom('src/legacy/**').violations(),
      glob,
      'src/app/(staff)',
    )
    // Written so, the modules that import the folder are found; none imports one that is gone.
    expect(absent('src/app/\\(staff\\)/**').length).toBeGreaterThan(0)
    expect(absent('src/app/(gone)/**')).toHaveLength(0)
  })

  it('reads the path from the folder of the project it is in, in a workspace', () => {
    const fixtures = path.resolve(import.meta.dirname, '../fixtures')
    // `calls` is the project the workspace holds first, whatever the order they are written in.
    const both = workspace([
      path.join(fixtures, 'calls/tsconfig.json'),
      path.join(fixtures, 'folder-names/tsconfig.json'),
    ])
    const found = modules(both)
      .that()
      .resideInFile('**/app/\\(shop\\)/home/page.ts')
      .should()
      .notImportFrom('src/app/(staff)/**')
      .violations()
    misread(found, 'src/app/(staff)/**', 'src/app/(staff)')
  })

  it('names the import a glob over an alias passes over, by what the module wrote', () => {
    const alias = () => modules(p).that().resideInFile('src/alias/all.ts').should()
    const glob = '@/app/(staff)/**'
    for (const [written, rule] of [
      [glob, alias().notImportFrom(glob)],
      [glob, alias().onlyHaveTypeImportsFrom(glob)],
      [`!${glob}`, alias().onlyImportFrom(`!${glob}`)],
      [glob, modules(p).that().importFrom(glob).should().satisfy(notExist())],
    ] as const) {
      const message = misread(rule.violations(), written, '@/app/(staff)/layout.js')
      expect(message).toContain('passes over the import it is written for')
      expect(message).toContain('which src/alias/all.ts:2 imports')
      expect(message).toContain('@/app/\\\\(staff\\\\)/**"')
    }
    const written = alias().notImportFrom('@/app/\\(staff\\)/**').violations()
    expect(written).toHaveLength(1)
    expect(written[0]?.message).toContain('which matches forbidden')
    // An alias over a folder no module it judges imports is a rule of absence, and passes.
    expect(alias().notImportFrom('@/app/(gone)/**').violations()).toHaveLength(0)
    expect(probe().notImportFrom(glob).violations()).toHaveLength(0)
  })

  it('asks each glob of a selection by itself, whatever the others match', () => {
    const shop = 'src/app/\\(shop\\)/**'
    const either = (staff: string) =>
      modules(p)
        .that()
        .satisfy(or(resideInFolder(shop), resideInFolder(staff)))
        .should()
    const found = either('src/app/(staff)/**').satisfy(notExist()).violations()
    const message = misread(found, 'src/app/(staff)/**', 'src/app/(staff)')
    expect(message).toContain("A glob of this rule's selection misses the path")
    // Written so, the modules of both are judged; and a folder that is gone is let be.
    const judged = (staff: string) =>
      either(staff)
        .satisfy(notExist())
        .violations()
        .map((v) => path.basename(v.file))
        .sort()
    const ofShop = ['layout.ts', 'page.ts']
    expect(judged('src/app/\\(staff\\)/**')).toEqual([...ofShop, ...ofShop].sort())
    expect(judged('src/app/(gone)/**')).toEqual(ofShop)
  })

  it('asks each folder of a detector by itself, for repeated calls are one or', () => {
    const staff = 'src/app/(staff)/**'
    const bodies = smells.duplicateBodies(p).minLines(1)
    const siblings = smells.inconsistentSiblings(p).forPattern(call('nothing'))
    const live = 'src/app/\\(shop\\)/**'
    for (const detector of [
      bodies.inFolder(staff),
      bodies.inFolder(live).inFolder(staff),
      siblings.inFolder(staff),
      siblings.inFolder(live).inFolder(staff),
    ]) {
      const message = misread(detector.violations(), staff, 'src/app/(staff)')
      expect(message).toContain('A glob of inFolder() misses the path')
    }
    const both = bodies.inFolder('src/app/(shop)/**').inFolder(staff).violations()
    expect(both.map((v) => v.element)).toEqual(['src/app/(shop)/**', staff])
  })

  it('leaves a group that is meant as one alone', () => {
    // `(core|probe)` names the folders `core` and `probe`: nothing is called "(core|probe)".
    const found = probe().notImportFrom('src/(core|probe)/**').violations()
    expect(found).toHaveLength(1)
    expect(found[0]?.message).toContain('which matches forbidden')
    // Where a folder of that name is there as well, the finding says how to write the pattern.
    const both = probe().notImportFrom('src/app/{a,b}/**').violations()
    expect(both[0]?.message).toContain('write one glob for each path it stands for')
    expect(probe().notImportFrom('src/app/a/**', 'src/app/b/**').violations()).toHaveLength(0)
  })

  it("names the escaped form in a selector's dead-glob finding, not a wildcard", () => {
    const found = modules(p)
      .that()
      .resideInFolder('src/app/(staff)/**')
      .should()
      .notImportFrom('src/legacy/**')
      .violations()
    expect(found).toHaveLength(1)
    const message = found[0]?.message ?? ''
    expect(message).toContain('can never match anything in this project')
    expect(message).toContain('"src/app/\\\\(staff\\\\)/**"')
    expect(message).not.toContain('match that level with')
    // And what it names selects every file of the folder.
    const selected = modules(p)
      .that()
      .resideInFolder('src/app/\\(staff\\)/**')
      .subjects()
      .map((file) => path.basename(file.getFilePath()))
    expect(selected.sort()).toEqual(['layout.ts', 'page.ts'])
  })

  it('fails a rule of absence whose selector is written like a folder that holds modules', () => {
    const absent = (glob: string) =>
      modules(p).that().resideInFolder(glob).should().satisfy(notExist()).violations()
    const found = absent('src/app/(staff)/**')
    expect(found).toHaveLength(1)
    expect(found[0]?.message).toContain('the absence it asserts was never actually checked')
    expect(found[0]?.message).toContain('"src/app/\\\\(staff\\\\)/**"')
    // Written so, the modules are found; and a folder that is gone is absent.
    expect(absent('src/app/\\(staff\\)/**')).toHaveLength(2)
    expect(absent('src/app/(gone)/**')).toHaveLength(0)
  })
})
