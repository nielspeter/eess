import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { modules } from '../src/index.js'
import { SETTINGS, TestFolder } from './support/beside-typescript.js'
import type { Setting } from './support/beside-typescript.js'

/**
 * Bug 1255: a name that a `paths` pattern matches, and that leads to no file there, was looked for nowhere else.
 * TypeScript goes on to the packages. TypeScript's own answer stands beside each.
 */
const TYPES = 'export declare class PureComponent { x: number }\n'
/** `root`: the project's folder, as the folder that the keys are read from names it. */
const paths = (root: string) => ({
  '*': [`${root}/types/*`],
  gone: [`${root}/gone.d.ts`, `${root}/gone/index.d.ts`],
  'part/*': [`${root}/types/*`],
})
const ASKED = [
  'plain',
  'plain/sub.js',
  'exporting',
  'typed',
  '@scope/typed',
  'gone',
  'part/known',
  'part/sub.js',
  'known',
  'known.js',
  'only-from-base-url.js',
  './beside.js',
]
const CLASSIC: Setting = {
  type: 'module',
  compilerOptions: { module: 'esnext', moduleResolution: 'classic' },
  extension: '.ts',
  text: (specifier) => `import { PureComponent } from '${specifier}'\nexport { PureComponent }\n`,
  extends: false,
}

/** Where eess goes on to `baseUrl` for a name that a `paths` pattern matches, and TypeScript does not: bug 1259. */
const ASKS_BASE_URL_TOO = new Set(['nodenext, a CommonJS file', 'bundler', 'node10'])

/** A name of a package that is in `node_modules`. */
const INSTALLED = /^(plain|gone|part|exporting|typed|@scope\/typed)(\/|$)/
/**
 * Those of them that TypeScript leads to no file, for each setting that has one: an ES module writes the ending of a file, and
 * `classic` looks in `node_modules/@types` alone.
 */
const NOWHERE: Record<string, string[]> = {
  'nodenext, an ES module': ['part/known'],
  'node16, an ES module': ['part/known'],
  'nodenext, a .mts file of a CommonJS project': ['part/known'],
  'nodenext, an import() of a CommonJS file': ['part/known'],
  classic: ['plain', 'plain/sub.js', 'exporting', 'gone', 'part/sub.js'],
}

let folder: TestFolder
beforeAll(() => {
  folder = new TestFolder('eess-1255-')
  const exporting = { exports: { '.': { types: './it.d.ts' } } }
  const files = { 'index.d.ts': TYPES, 'it.d.ts': TYPES, 'sub.js': '', 'sub.d.ts': TYPES }
  for (const [name, manifest] of Object.entries({
    plain: { types: 'index.d.ts' },
    gone: { types: 'index.d.ts' },
    part: { types: 'index.d.ts' },
    exporting,
    '@types/typed': exporting,
    '@types/scope__typed': { types: 'index.d.ts' },
  }))
    for (const [file, text] of Object.entries({
      ...files,
      'package.json': JSON.stringify(manifest),
    }))
      folder.write({ [`node_modules/${name}/${file}`]: text })
})
afterAll(() => {
  folder.remove()
})

describe.each([...SETTINGS, ['classic', CLASSIC] as const])('%s', (name, setting) => {
  it.each([
    ['paths', { paths: paths('.') }],
    ['paths and baseUrl', { paths: paths('..'), baseUrl: 'base' }],
  ])('%s: an import leads where TypeScript says', (which, more) => {
    const at = `${name} ${which}`.replace(/\W+/g, '-')
    if (!ASKS_BASE_URL_TOO.has(name))
      folder.write({ [`${at}/base/only-from-base-url.d.ts`]: TYPES })
    folder.write({
      [`${at}/types/known.d.ts`]: TYPES,
      [`${at}/src/beside.d.ts`]: TYPES,
    })
    const compilerOptions = { ...setting.compilerOptions, ...more }
    const { p, imports } = folder.asking(at, { ...setting, compilerOptions }, ASKED)
    expect(imports.map((it) => [it.specifier, it.found])).toEqual(
      imports.map((it) => [it.specifier, it.says]),
    )
    const banned = modules(p).should().notImportFrom('**/node_modules/**').violations()
    const led = imports.filter((it) => it.says?.includes('/node_modules/'))
    // One that leads to no file is an import of its package all the same, where that is installed (bug 1281).
    const nowhere = imports.filter((it) => it.says === undefined && INSTALLED.test(it.specifier))
    expect(nowhere.map((it) => it.specifier)).toEqual(NOWHERE[name] ?? [])
    const files = [...led, ...nowhere].map((it) => it.file)
    expect(banned.map((v) => v.file).sort()).toEqual(files.sort())
    expect(led.length > 0).toBe(true)
  })
})
