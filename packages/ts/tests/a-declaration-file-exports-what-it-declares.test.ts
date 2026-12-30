import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Project } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  classes,
  collectFunctions,
  defineCondition,
  fromFunctionDeclaration,
  fromMethodDeclaration,
  functions,
  haveMaxExports,
  modules,
  noUnusedExports,
  project,
  types,
} from '../src/index.js'

/**
 * Bug 1165: a declaration file that is a module exports every declaration at its top, with the word
 * `export` or without it, unless it says itself what it exports (`export { … }`, `export * from`,
 * `export =`, `export default` of a name). eess-ts went by the word, so a rule over what is exported
 * left the others out.
 *
 * What is expected is ts-morph's answer, and that of the same file with `export` written before each.
 */
const DECLARED = `declare function g(): void
interface I {
  a: 1
}
declare const c: number, d: number
declare class K {
  m(): void
}
type T = 1
declare enum E {
  A,
}
declare namespace N {
  const inner: 1
}
`

/** A declaration file that is a module and does not say what it exports. */
const OPEN: Record<string, string> = {
  'an export on one of them': `export function f(): number\n${DECLARED}`,
  'an import': `import type { x } from './b.js'\n${DECLARED}`,
  'an import = require()': `import b = require('./b.js')\n${DECLARED}`,
  'a default function': `export default function first(): void\n${DECLARED}`,
  'a default interface': `export default interface First {\n  b: 1\n}\n${DECLARED}`,
  'an export as namespace': `export as namespace Lib\nexport function f(): number\n${DECLARED}`,
  'an export import': `export import q = N.inner\n${DECLARED}`,
}

/** One that says it, or is no module. */
const CLOSED: Record<string, string> = {
  'export {}': `export function f(): number\n${DECLARED}export {}\n`,
  'export { g }': `${DECLARED}export { g }\n`,
  'export { x } from': `export { x } from './b.js'\n${DECLARED}`,
  'export * from': `export * from './b.js'\n${DECLARED}`,
  'export * as ns from': `export * as ns from './b.js'\n${DECLARED}`,
  'export default of a name': `${DECLARED}export default K\n`,
  'no import and no export': DECLARED,
}

/** The same with `export` before each declaration at the top. */
const written = (text: string): string => text.replace(/^(declare|interface|type)\b/gm, 'export $1')

let root = ''
beforeAll(() => {
  root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1165-')))
})
afterAll(() => {
  fs.rmSync(root, { recursive: true, force: true })
})

let made = 0
/** A project of one file `text`, called `open` with `ext`, beside `b.ts` and what `uses` holds. */
function projectOf(text: string, ext = '.d.ts', uses = ''): string {
  const dir = path.join(root, String(made++))
  fs.mkdirSync(path.join(dir, 'src'), { recursive: true })
  const write = (name: string, body: string): void => fs.writeFileSync(path.join(dir, name), body)
  write('src/b.ts', 'export const x = 1\n')
  write(`src/open${ext}`, text)
  if (uses !== '') write('src/uses.ts', uses)
  write(
    'tsconfig.json',
    '{"compilerOptions":{"module":"esnext","moduleResolution":"bundler","types":[]},"include":["src"]}',
  )
  return path.join(dir, 'tsconfig.json')
}

interface Said {
  functions: string[]
  notFunctions: string[]
  types: string[]
  notTypes: string[]
  classes: string[]
  notClasses: string[]
  exports: number
}

/** What eess-ts says of `open`: what is exported and what is not, and how many names. */
function saidBy(tsconfig: string): Said {
  const p = project(tsconfig)
  const here = '**/open.*'
  const names = <T extends { getName(): string | undefined }>(into: string[]) =>
    defineCondition<T>('be looked at', (all) => {
      into.push(...all.map((one) => one.getName() ?? '(none)'))
      return []
    })
  const said: Said = {
    functions: [],
    notFunctions: [],
    types: [],
    notTypes: [],
    classes: [],
    notClasses: [],
    exports: 0,
  }
  const run = (rule: { violations(): unknown }): unknown => rule.violations()
  const fns = () => functions(p).that().resideInFile(here).and()
  run(fns().areExported().should().satisfy(names(said.functions)))
  run(fns().areNotExported().should().satisfy(names(said.notFunctions)))
  const tys = () => types(p).that().resideInFile(here).and()
  run(tys().areExported().should().satisfy(names(said.types)))
  run(tys().areNotExported().should().satisfy(names(said.notTypes)))
  const cls = () => classes(p).that().resideInFile(here).and()
  run(cls().areExported().should().satisfy(names(said.classes)))
  run(cls().areNotExported().should().satisfy(names(said.notClasses)))
  const atMost = (n: number): boolean =>
    modules(p).that().resideInFile(here).should().satisfy(haveMaxExports(n)).violations().length ===
    0
  while (!atMost(said.exports)) said.exports++
  return said
}

/** The same asked of ts-morph: `isExported()` of each, and the names the file exports but `default`. */
function saidByTsMorph(tsconfig: string): Said {
  const f = new Project({ tsConfigFilePath: tsconfig })
    .getSourceFiles()
    .find((file) => file.getBaseName().startsWith('open.'))
  if (f === undefined) throw new Error('ts-morph has no such file')
  const fns = f.getFunctions()
  const members = f
    .getClasses()
    .flatMap((c) =>
      c
        .getMethods()
        .map((m) => ({ name: `${c.getName() ?? ''}.${m.getName()}`, out: c.isExported() })),
    )
  const tys = [...f.getInterfaces(), ...f.getTypeAliases()]
  const name = (one: { getName(): string | undefined }): string => one.getName() ?? '(none)'
  return {
    functions: [
      ...fns.filter((fn) => fn.isExported()).map(name),
      ...members.filter((m) => m.out).map((m) => m.name),
    ],
    notFunctions: [
      ...fns.filter((fn) => !fn.isExported()).map(name),
      ...members.filter((m) => !m.out).map((m) => m.name),
    ],
    types: tys.filter((t) => t.isExported()).map(name),
    notTypes: tys.filter((t) => !t.isExported()).map(name),
    classes: f
      .getClasses()
      .filter((c) => c.isExported())
      .map(name),
    notClasses: f
      .getClasses()
      .filter((c) => !c.isExported())
      .map(name),
    exports: [...f.getExportedDeclarations().keys()].filter((n) => n !== 'default').length,
  }
}

/** The names `noUnusedExports()` reports in `open`, each with its line. */
const unused = (tsconfig: string): string[] =>
  modules(project(tsconfig))
    .that()
    .resideInFile('**/open.*')
    .should()
    .satisfy(noUnusedExports())
    .violations()
    .map((v) => `${/exports "([^"]+)"/.exec(v.message)?.[1] ?? v.message}:${String(v.line)}`)

describe.each(Object.entries(OPEN))('a declaration file with %s (bug 1165)', (_, text) => {
  it('exports each declaration at its top, as ts-morph says', () => {
    const tsconfig = projectOf(text)
    const said = saidBy(tsconfig)
    expect(said).toEqual(saidByTsMorph(tsconfig))
    expect(said.functions).toEqual(expect.arrayContaining(['g', 'K.m']))
    expect(said.types).toEqual(expect.arrayContaining(['I', 'T']))
    expect(said.classes).toEqual(['K'])
    expect([...said.notFunctions, ...said.notTypes, ...said.notClasses]).toEqual([])
  })

  it('has the unused exports it has with `export` before each', () => {
    const uses =
      "import { g, K } from './open.js'\nexport class Sub extends K {}\nexport const u = g\n"
    const said = unused(projectOf(text, '.d.ts', uses))
    expect(said).toEqual(unused(projectOf(written(text), '.d.ts', uses)))
    const names = said.map((s) => s.replace(/:.*/, ''))
    expect(names).toEqual(expect.arrayContaining(['I', 'c', 'd', 'T', 'E', 'N']))
    // Imported by `uses.ts`. TypeScript's own search finds no use of what is exported without the word,
    // so eess-ts 0.16.0 reported these two as well.
    expect(names).not.toContain('g')
    expect(names).not.toContain('K')
  })
})

describe.each(Object.entries(CLOSED))('a declaration file with %s (bug 1165)', (_, text) => {
  it('exports what it says, as before', () => {
    const tsconfig = projectOf(text)
    const said = saidBy(tsconfig)
    expect(said).toEqual(saidByTsMorph(tsconfig))
    expect(said.notTypes).toEqual(['I', 'T'])
  })
})

describe('what is reached through such a file (bug 1165)', () => {
  it.each(['.d.ts', '.d.mts', '.d.cts'])('holds for %s', (ext) => {
    const tsconfig = projectOf(OPEN['an import'] ?? '', ext)
    expect(saidBy(tsconfig)).toEqual(saidByTsMorph(tsconfig))
    expect(saidBy(tsconfig).classes).toEqual(['K'])
  })

  it.each(['.d.ts', '.ts'])(
    'what stands in a `declare global` is no export of the file, %s',
    (ext) => {
      const text = `import type { x } from './b.js'
export function f(): void${ext === '.ts' ? ' {}' : ''}
declare global {
  interface Window {
    a: 1
  }
  export interface Written {
    a: 1
  }
  export function everywhere(): void
  namespace JSX {
    interface Element {}
  }
}
`
      const tsconfig = projectOf(text, ext)
      expect(saidBy(tsconfig)).toEqual(saidByTsMorph(tsconfig))
      expect(saidBy(tsconfig).exports).toBe(1)
      expect(unused(tsconfig)).toEqual(['f:2'])
    },
  )

  it('and an import a `declare global` names again is used', () => {
    const text = `import * as b from './b.js'\ndeclare global {\n  export import again = b.x\n}\n`
    const tsconfig = projectOf('export {}\n', '.d.ts', text)
    expect(
      modules(project(tsconfig))
        .that()
        .resideInFile('**/b.ts')
        .should()
        .satisfy(noUnusedExports())
        .violations()
        .map((v) => v.message),
    ).toEqual([])
  })

  it('and not for a file that is no declaration file', () => {
    const tsconfig = projectOf(OPEN['an export on one of them'] ?? '', '.ts')
    const said = saidBy(tsconfig)
    expect(said).toEqual(saidByTsMorph(tsconfig))
    expect(said.classes).toEqual([])
    expect(said.exports).toBe(1)
  })

  it.each([
    ['an open file', OPEN['an import'] ?? '', true],
    ['a file that says it', CLOSED['export {}'] ?? '', false],
  ])('the functions a caller wraps itself, of %s', (_, text, exported) => {
    const file = new Project({ tsConfigFilePath: projectOf(text) })
      .getSourceFiles()
      .find((one) => one.getBaseName().startsWith('open.'))
    if (file === undefined) throw new Error('ts-morph has no such file')
    const g = file.getFunctionOrThrow('g')
    const m = file.getClassOrThrow('K').getInstanceMethodOrThrow('m')
    expect([g.isExported(), file.getClassOrThrow('K').isExported()]).toEqual([exported, exported])
    expect(fromFunctionDeclaration(g).isExported()).toBe(exported)
    expect(fromMethodDeclaration(m).isExported()).toBe(exported)
    const collected = new Map(collectFunctions(file).map((f) => [f.getName(), f.isExported()]))
    expect([collected.get('g'), collected.get('K.m')]).toEqual([exported, exported])
  })

  it('a class extends its base by the name it has there, imported whole', () => {
    const text = `import type { x } from './b.js'\ndeclare class Root {}\ndeclare class Base extends Root {}\n`
    const uses =
      "import * as open from './open.js'\nimport { Base } from './open.js'\nexport class One extends open.Base {}\nexport class Two extends Base {}\n"
    const p = project(projectOf(text, '.d.ts', uses))
    for (const base of ['Base', 'Root']) {
      const found: string[] = []
      classes(p)
        .that()
        .resideInFile('**/uses.ts')
        .and()
        .extend(base)
        .should()
        .satisfy(
          defineCondition('be looked at', (all) => {
            found.push(...all.map((c) => c.getName() ?? '(none)'))
            return []
          }),
        )
        .violations()
      expect(found).toEqual(['One', 'Two'])
    }
  })
})

/** What a `declare module './b.js'` in another file adds is exported by the same rule. */
describe('an addition to a module, reached by `export *` (bug 1183)', () => {
  it.each([
    ['no word', 'interface Added {\n  a: 1\n}\nconst also: 1', ['Added', 'also', 'own']],
    ['one word', 'export interface Added {\n  a: 1\n}\nconst also: 1', ['Added', 'also', 'own']],
    ['a default', 'const also: 1\nexport default function f(): void', ['also', 'own']],
    [
      'export {}',
      'export interface Added {\n  a: 1\n}\nconst also: 1\nexport {}',
      ['Added', 'own'],
    ],
    ['export { also }', 'const also: 1, not: 1\nexport { also }', ['also', 'own']],
  ])('with %s', (_, block, names) => {
    const text = `import './open.js'\ndeclare module './open.js' {\n${block}\n}\nexport * from './open.js'\n`
    const tsconfig = projectOf('export const own = 1\n', '.ts', text)
    const uses = project(tsconfig)
    const exported = ['Added', 'also', 'f', 'not', 'own'].filter(
      (name) =>
        modules(uses)
          .that()
          .resideInFile('**/uses.ts')
          .and()
          .exportSymbolNamed(name)
          .should()
          .notExist()
          .violations().length > 0,
    )
    expect(exported).toEqual(names)
    const found = new Project({ tsConfigFilePath: tsconfig }).getSourceFile('uses.ts')
    expect([...(found?.getExportedDeclarations().keys() ?? [])].sort()).toEqual(names)
  })
})
