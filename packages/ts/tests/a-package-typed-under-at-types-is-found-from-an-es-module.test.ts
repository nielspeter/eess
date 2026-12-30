import { basename, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { classes, modules } from '../src/index.js'
import { SETTINGS, TestFolder } from './support/beside-typescript.js'

/**
 * Bug 1251: a package whose types stand in `@types/<name>` behind an `exports` list, as `@types/react`'s do,
 * was not found from an ES module under `node16` and `nodenext`. TypeScript's own answer stands beside each.
 */
const types = { default: './index.d.ts' }
/** The packages under `@types`, each by what its `exports` say; each exports {@link CLASSES}. */
const EXPORTS: Record<string, unknown> = {
  react: {
    '.': { 'types@<=5.0': { default: './ts5.0/index.d.ts' }, types },
    './jsx-runtime': { types: { default: './jsx-runtime.d.ts' } },
  },
  'a-text': './index.d.ts',
  types: { types: './index.d.ts' },
  'and-javascript': { '.': { types, default: './index.js' } },
  'by-mode': {
    '.': { import: { types: './index.d.mts' }, require: { types: './index.d.cts' } },
  },
  'as-javascript': { '.': './index.js' },
  'a-cts': { '.': { types: './index.d.cts' } },
  'a-source': { '.': './source.ts' },
  'for-require': { '.': { require: types } },
  scope__name: { '.': { types }, './sub/*': { types: './sub/*.d.ts' } },
  none: undefined,
}
const CLASSES = `export declare class Component { x: number }
export declare class PureComponent extends Component {}
`
const FILES = [
  'index.d.ts',
  'index.d.mts',
  'index.d.cts',
  'jsx-runtime.d.ts',
  'sub/deep.d.ts',
  'source.ts',
]
const ASKED = [
  ...Object.keys(EXPORTS).filter((name) => !['scope__name', 'a-source'].includes(name)),
  'react/jsx-runtime',
  'react/not-listed',
  '@scope/name',
  '@scope/name/sub/deep',
]

let folder: TestFolder
beforeAll(() => {
  folder = new TestFolder('eess-1251-')
  for (const [name, exports] of Object.entries(EXPORTS)) {
    const at = `node_modules/@types/${name}`
    folder.write({
      [`${at}/package.json`]: JSON.stringify({
        name: `@types/${name}`,
        types: 'index.d.ts',
        exports,
      }),
      ...Object.fromEntries(FILES.map((file) => [`${at}/${file}`, CLASSES])),
    })
  }
  // `react` itself is installed beside its types, as in every project: JavaScript, and no types
  folder.write({
    'node_modules/react/package.json': JSON.stringify({
      name: 'react',
      exports: { '.': './index.js', './jsx-runtime': './jsx-runtime.js' },
    }),
    'node_modules/react/index.js': 'exports.PureComponent = class {}\n',
    'node_modules/react/jsx-runtime.js': '',
  })
})
afterAll(() => {
  folder.remove()
})

describe.each(SETTINGS)('%s', (name, setting) => {
  const asking = () => folder.asking(name.replace(/\W+/g, '-'), setting, ASKED)

  it('an import leads where TypeScript says', () => {
    const { imports } = asking()
    expect(imports.map((it) => [it.specifier, it.found])).toEqual(
      imports.map((it) => [it.specifier, it.says]),
    )
    expect(imports[0]?.found).toBe(join(folder.path, 'node_modules/@types/react/index.d.ts'))
  })

  it.runIf(setting.extends)('a class is seen to extend what the package exports', () => {
    const { p, imports } = asking()
    const extended = classes(p).that().extend('Component').should().notExist().violations()
    const led = imports.filter((it) => it.found !== undefined).map((it) => it.file)
    expect(extended.map((v) => v.file).sort()).toEqual(led.sort())
    expect(led).toContain(imports[0]?.file)
  })
})

it('a file that is no declaration is not taken from a package of types', () => {
  const [[, setting] = []] = SETTINGS
  if (!setting) throw new Error('no setting')
  const { p } = folder.asking('source', setting, ['a-source'])
  const found = modules(p).should().notImportFrom('**/@types/a-source/**').violations()
  expect(found.map((v) => v.message)).toEqual([])
  const asked = modules(p).should().notImportFrom('a-source').violations()
  expect(asked.map((v) => basename(v.file))).toEqual(['f0.ts'])
})
