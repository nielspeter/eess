import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { Project } from 'ts-morph'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { haveMaxExports, modules, noUnusedExports, project } from '../src/index.js'

/**
 * Bug 1186: `haveMaxExports()`, `exportSymbolNamed()` and the two rules on a default export saw no name that a
 * CommonJS module or an `export =` exports, while `noUnusedExports()` reported the same names as unused. What
 * is expected is ts-morph's `getExportedDeclarations()`.
 */
const CODE = `class K {
  m() {}
  static s = 1
}
function g() {}
`
const DEP = 'exports.one = 1\nexports.two = 2\n'

/** Each file, and the names it exports. */
const FILES: [string, string, string[]][] = [
  ['a.js', 'exports.a = 1\nexports.b = 2\nexports.a = 3', ['a', 'b']],
  ['a.js', "module.exports.a = 1\nexports['b'] = 2", ['a', 'b']],
  ['a.js', 'module.exports = { K, g }', ['K', 'g']],
  ['a.js', 'module.exports = { K, g }\nmodule.exports.more = 1', ['K', 'g', 'more']],
  ['a.js', 'module.exports = K', ['s']],
  ['a.js', 'g.x = 1\nmodule.exports = g', ['x']],
  ['a.js', 'function init() { exports.a = 1 }', ['a']],
  ['a.js', "Object.defineProperty(exports, 'a', { value: 1 })", ['a']],
  ['a.js', '/** @typedef {{ a: 1 }} T */\nexports.a = 1', ['T', 'a']],
  ['a.js', '/** @typedef {{ a: 1 }} T */\nexport const a = 1', ['T', 'a']],
  ['a.js', 'exports.default = g\nexports.a = 1', ['a', 'default']],
  ['a.js', "export * from './dep.js'\nexport const a = 1", ['a', 'one', 'two']],
  // An object that holds more than names is one value.
  ['a.js', 'module.exports = { K, more: 1 }', []],
  ['a.js', "module.exports = require('./dep.js')", []],
  // With an import or an export the file is an ES module, and `exports` a name like another.
  ['a.js', 'export { g }\nexports.a = 1', ['g']],
  ['a.ts', 'exports.a = 1', []],
  ['a.ts', 'declare namespace N {\n  const a: 1\n  type T = 1\n}\nexport = N', ['T', 'a']],
  [
    'a.ts',
    'declare namespace N {\n  export { a, b as x }\n  const a: 1, b: 1\n}\nexport = N',
    ['a', 'x'],
  ],
  ['a.ts', 'namespace N {\n  export const a = 1\n  const b = 1\n}\nexport = N', ['a']],
]

let root = ''
let made = 0
beforeAll(() => {
  root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'eess-1186-')))
})
afterAll(() => {
  fs.rmSync(root, { recursive: true, force: true })
})

/** A project of the file, `dep.js`, and `barrel.ts` that hands on what the file exports. */
function projectOf(name: string, text: string): string {
  const dir = path.join(root, String(made++))
  fs.mkdirSync(path.join(dir, 'src'), { recursive: true })
  fs.writeFileSync(path.join(dir, 'src', name), text)
  fs.writeFileSync(path.join(dir, 'src', 'dep.js'), DEP)
  fs.writeFileSync(path.join(dir, 'src', 'barrel.ts'), "export * from './a.js'\n")
  fs.writeFileSync(
    path.join(dir, 'tsconfig.json'),
    '{"compilerOptions":{"module":"commonjs","allowJs":true,"types":[]},"include":["src"]}',
  )
  return path.join(dir, 'tsconfig.json')
}

/** What the rules over one file of the project say it exports. */
function told(tsconfig: string, name: string) {
  const file = () => modules(project(tsconfig)).that().resideInFile(`**/src/${name}`)
  const over = file().should().satisfy(haveMaxExports(0)).violations()
  return {
    names: [
      'K',
      'N',
      'T',
      'a',
      'b',
      'default',
      'export=',
      'g',
      'more',
      'one',
      's',
      'two',
      'x',
    ].filter(
      (one) => file().and().exportSymbolNamed(one).should().notExist().violations().length > 0,
    ),
    count: Number(/has (\d+) named/.exec(over[0]?.message ?? 'has 0 named')?.[1]),
    aDefault: file().should().notHaveDefaultExport().violations().length > 0,
    noDefault: file().should().haveDefaultExport().violations().length > 0,
    unused: file()
      .should()
      .satisfy(noUnusedExports())
      .violations()
      .map((one) => /exports "([^"]+)"/.exec(one.message)?.[1])
      .sort(),
  }
}

describe.each(FILES)('%s that holds %j (bug 1186)', (name, last, names) => {
  it('exports these names for every rule, as ts-morph says', () => {
    const tsconfig = projectOf(name, `${CODE}${last}\n`)
    const named = names.filter((one) => one !== 'default')
    const { unused, ...rest } = told(tsconfig, name)
    expect(rest).toEqual({
      names,
      count: named.length,
      aDefault: names.includes('default'),
      noDefault: !names.includes('default'),
    })
    // `noUnusedExports()` reports no name that the others do not see.
    for (const one of unused) expect(named).toContain(one)
    const file = new Project({ tsConfigFilePath: tsconfig }).getSourceFileOrThrow(name)
    // ts-morph answers nothing for the first CommonJS module it is asked of.
    file.getExportedDeclarations()
    expect([...file.getExportedDeclarations().keys()].sort()).toEqual(names)
  })
})

describe('a barrel over such a module (bug 1186)', () => {
  it.each<[string, string, string[]]>([
    ['a.js', 'exports.a = 1\nexports.b = 1', ['a', 'b']],
    ['a.js', 'module.exports = { K, g }', ['K', 'g']],
    // TypeScript refuses an `export *` of a module that is one value (TS2498), and it hands on nothing.
    ['a.js', 'module.exports = K', []],
    ['a.ts', 'declare namespace N {\n  const a: 1\n}\nexport = N', []],
  ])('%s that holds %j hands on %j', (name, last, names) => {
    const { names: handed, count, unused } = told(projectOf(name, `${CODE}${last}\n`), 'barrel.ts')
    expect({ handed, count, unused }).toEqual({ handed: names, count: names.length, unused: [] })
  })
})
