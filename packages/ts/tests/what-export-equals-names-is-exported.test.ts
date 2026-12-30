import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Project, SyntaxKind } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import {
  classes,
  collectFunctions,
  defineCondition,
  fromFunctionDeclaration,
  fromMethodDeclaration,
  functions,
  project,
  types,
} from '../src/index.js'

/**
 * Bug 1180: `export = K`, `module.exports = { K, g }` and `exports.g = g` export what they name, and eess-ts
 * told it as not exported, so a rule with `areExported()` passed over a CommonJS file whole. What is
 * expected is ts-morph's `isExported()`.
 */
const CODE = `class K {
  m() {
    return 1
  }
}
function g() {
  return 1
}
const c = () => 1
`
const TYPES = 'interface I {\n  a: 1\n}\ntype T = 1\n'

/** Each file's last lines, and which of its declarations they export. */
const TYPESCRIPT: [string, string[]][] = [
  ['export = K', ['K', 'K.m']],
  ['export = g', ['g']],
  ['export = I', ['I']],
  ['export = T', ['T']],
  ['interface K { x: 1 }\nexport = K', ['K', 'K', 'K.m']],
  ['export = { K, g }', []],
  ['export = new K()', []],
  // The binder reads `exports` in a JavaScript file alone.
  ['exports.g = g', []],
]
const JAVASCRIPT: [string, string[]][] = [
  ['module.exports = K', ['K', 'K.m']],
  ['exports = module.exports = K', ['K', 'K.m']],
  ["module['exports'] = K", ['K', 'K.m']],
  ['module.exports = { K, g, c }', ['K', 'K.m', 'g']],
  ['module.exports = { K }\nmodule.exports.g = g', ['K', 'K.m', 'g']],
  ['module.exports = K\nexports.g = g', ['K', 'K.m', 'g']],
  ['exports.other = g', ['g']],
  ["exports['g'] = g", ['g']],
  ['exports.a = exports.b = g', ['g']],
  ['function init() { exports.g = g }', ['g']],
  // A name with several: the last that names something decides, a value beside it does not.
  ['module.exports = K\nmodule.exports = g', ['g']],
  ['exports.g = K\nexports.g = g', ['g']],
  ['exports.g = g\nexports.g = void 0', ['g']],
  ['exports.g = g\nexports.g = K.m', []],
  ['module.exports = K\nmodule.exports = exports', ['K', 'K.m']],
  // What names no declaration exports none.
  ['module.exports = { K, x: 1 }', []],
  ['module.exports = { Other: K }', []],
  ['exports.g = g.bind(null)', []],
  ['function init(g) { exports.g = g }', []],
  // With an import or an export the file is an ES module, and `module` a name like another.
  ["import 'node:fs'\nmodule.exports = K", []],
  ['export { g }\nmodule.exports = K', ['g']],
]

let root = ''
let made = 0
beforeAll(() => {
  root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1180-')))
})
afterAll(() => {
  fs.rmSync(root, { recursive: true, force: true })
})

/** A project of one file. */
function projectOf(name: string, text: string): string {
  const dir = path.join(root, String(made++))
  fs.mkdirSync(path.join(dir, 'src'), { recursive: true })
  fs.writeFileSync(path.join(dir, 'src', name), text)
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    '{"compilerOptions":{"module":"commonjs","allowJs":true,"types":[]},"include":["src"]}',
  )
  return path.join(dir, 'tsconfig.json')
}

/** The names of the functions, classes and types eess-ts takes for exported, or for not exported. */
function told(tsconfig: string, exported: boolean): string[] {
  const p = project(tsconfig)
  const names: string[] = []
  const looked = <T extends { getName(): string | undefined }>() =>
    defineCondition<T>('be looked at', (all) => {
      names.push(...all.map((one) => one.getName() ?? '(none)'))
      return []
    })
  const [fns, cls, tys] = [functions(p).that(), classes(p).that(), types(p).that()]
  ;(exported ? fns.areExported() : fns.areNotExported()).should().satisfy(looked()).violations()
  ;(exported ? cls.areExported() : cls.areNotExported()).should().satisfy(looked()).violations()
  ;(exported ? tys.areExported() : tys.areNotExported()).should().satisfy(looked()).violations()
  return names.sort()
}

/** The same of ts-morph, and of the functions a caller wraps itself. */
function toldByTsMorph(tsconfig: string, exported: boolean): { all: string[]; wrapped: string[] } {
  const file = new Project({ tsConfigFilePath: tsconfig }).getSourceFiles()[0]
  if (file === undefined) throw new Error('ts-morph has no such file')
  const is = (one: { isExported(): boolean }): boolean => one.isExported() === exported
  const name = (one: { getName(): string | undefined }): string => one.getName() ?? '(none)'
  const methods = file.getClasses().flatMap((one) => one.getMethods().map((m) => ({ one, m })))
  const arrows = file
    .getVariableStatements()
    .filter(is)
    .flatMap((statement) => statement.getDeclarations().map(name))
  return {
    all: [
      ...file.getFunctions().filter(is).map(name),
      ...arrows,
      ...file.getClasses().filter(is).map(name),
      ...methods.filter(({ one }) => is(one)).map(({ one, m }) => `${name(one)}.${m.getName()}`),
      ...[...file.getInterfaces(), ...file.getTypeAliases()].filter(is).map(name),
    ].sort(),
    wrapped: [
      ...file.getFunctions().map(fromFunctionDeclaration).filter(is).map(name),
      ...methods
        .map(({ m }) => fromMethodDeclaration(m))
        .filter(is)
        .map(name),
      ...collectFunctions(file).filter(is).map(name),
    ].sort(),
  }
}

describe.each([
  ...TYPESCRIPT.map(([last, names]): [string, string, string, string[]] => [
    'a.ts',
    last,
    CODE + TYPES + last,
    names,
  ]),
  ...JAVASCRIPT.map(([last, names]): [string, string, string, string[]] => [
    'a.js',
    last,
    CODE + last,
    names,
  ]),
])('%s that ends in %j (bug 1180)', (file, _, text, names) => {
  it('exports what it names, as ts-morph says', () => {
    const tsconfig = projectOf(file, `${text}\n`)
    expect(told(tsconfig, true)).toEqual(names)
    expect(told(tsconfig, true)).toEqual(toldByTsMorph(tsconfig, true).all)
    expect(told(tsconfig, false)).toEqual(toldByTsMorph(tsconfig, false).all)
    // `collectFunctions()` holds each function, and the two adapters each once more.
    const twice = names.filter((name) => name === 'g' || name === 'K.m').flatMap((n) => [n, n])
    expect(toldByTsMorph(tsconfig, true).wrapped).toEqual(twice.sort())
  })
})

/** A UMD bundle declares what it exports inside a function, and `classes()` takes such a class in. */
describe('a class inside a function that `exports` names (bug 1180)', () => {
  it.each([
    ['exports.K = K', '', ['K@2']],
    ['module.exports = { K, g }', '', ['K@2']],
    ['', 'exports.K = K', []],
    ['exports.K = K', 'class K {}', ['K@2']],
    ['exports.K = K', 'class K {}\nexports.K = K', ['K@13']],
  ])('that ends in %j, beside %j', (inside, beside, exported) => {
    const tsconfig = projectOf('a.js', `;(function () {\n${CODE}${inside}\n})()\n${beside}\n`)
    const told: string[] = []
    classes(project(tsconfig))
      .that()
      .areExported()
      .should()
      .satisfy(
        defineCondition('be looked at', (all) => {
          told.push(...all.map((one) => `${one.getName()}@${one.getStartLineNumber()}`))
          return []
        }),
      )
      .violations()
    expect(told).toEqual(exported)
    const file = new Project({ tsConfigFilePath: tsconfig }).getSourceFiles()[0]
    const isExported = (file?.getDescendantsOfKind(SyntaxKind.ClassDeclaration) ?? [])
      .filter((one) => one.isExported())
      .map((one) => `${one.getName()}@${one.getStartLineNumber()}`)
    expect(isExported).toEqual(exported)
  })
})
