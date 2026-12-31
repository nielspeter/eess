import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { classes, modules } from '../src/index.js'
import { SETTINGS, TestFolder } from './support/beside-typescript.js'

/**
 * Bug 1254: an import that a file of a package writes was asked as one of a CommonJS file, also where the
 * package is an ES module. Where the next package answers `import` alone, the way to the base ended there.
 */
const BASE = `export declare class Component { x: number }
export declare class PureComponent extends Component {}
`
const NO_BASE = 'export declare class PureComponent { x: number }\n'
/** The packages that hold the base, each for one kind of file. */
const LAST: Record<string, Record<string, string>> = {
  'for-import': { exports: 'import', 'index.d.ts': BASE },
  'for-require': { exports: 'require', 'index.d.ts': BASE },
}
/** The packages between, each by its `type`, its file, and what it writes. */
const BETWEEN: Record<string, [type: 'module' | 'commonjs', file: string, text: string]> = {
  're-exports-as-a-module': ['module', 'index.d.ts', "export { PureComponent } from 'for-import'"],
  'all-as-a-module': ['module', 'index.d.ts', "export * from 'for-import'"],
  'extends-as-a-module': [
    'module',
    'index.d.ts',
    `import { PureComponent as Base } from 'for-import'
export declare class PureComponent extends Base {}`,
  ],
  'a-d-mts-file': ['commonjs', 'index.d.mts', "export { PureComponent } from 'for-import'"],
  're-exports-as-commonjs': [
    'commonjs',
    'index.d.ts',
    "export { PureComponent } from 'for-require'",
  ],
  'a-d-cts-file': ['module', 'index.d.cts', "export { PureComponent } from 'for-require'"],
  // Each asks for what the other alone has
  'a-module-for-require': ['module', 'index.d.ts', "export { PureComponent } from 'for-require'"],
  'commonjs-for-import': ['commonjs', 'index.d.ts', "export { PureComponent } from 'for-import'"],
  'by-mode-as-a-module': ['module', 'index.d.ts', "export { PureComponent } from 'by-mode'"],
  'by-mode-as-commonjs': ['commonjs', 'index.d.ts', "export { PureComponent } from 'by-mode'"],
}

let folder: TestFolder
beforeAll(() => {
  folder = new TestFolder('eess-1254-')
  const write = (name: string, manifest: unknown, files: Record<string, string>) => {
    const all = { ...files, 'package.json': JSON.stringify(manifest) }
    for (const [file, text] of Object.entries(all))
      folder.write({ [`node_modules/${name}/${file}`]: text })
  }
  for (const [name, { exports: condition = '', ...files }] of Object.entries(LAST))
    write(name, { exports: { [condition]: { types: './index.d.ts' } } }, files)
  write(
    'by-mode',
    { exports: { import: { types: './import.d.ts' }, require: { types: './require.d.ts' } } },
    { 'import.d.ts': BASE, 'require.d.ts': NO_BASE },
  )
  for (const [name, [type, file, text]] of Object.entries(BETWEEN))
    write(name, { type, types: `./${file}`, exports: { types: `./${file}` } }, { [file]: text })
})
afterAll(() => {
  folder.remove()
})

describe.each(SETTINGS.filter(([, setting]) => setting.extends))('%s', (name, setting) => {
  it('a class extends what TypeScript says, two packages away', () => {
    const { p, imports } = folder.asking(name.replace(/\W+/g, '-'), setting, Object.keys(BETWEEN))
    const found = classes(p).that().extend('Component').should().notExist().violations()
    const files = new Set(found.map((v) => v.file))
    expect(imports.map((it) => [it.specifier, files.has(it.file)])).toEqual(
      imports.map((it) => [it.specifier, it.bases.includes('Component')]),
    )
  })
})

describe.each(SETTINGS.filter(([, setting]) => setting.extends))(
  'from `baseUrl`, %s',
  (name, setting) => {
    it('a glob of a folder is told of where TypeScript lets no import name the folder', () => {
      const at = `base-${name}`.replace(/\W+/g, '-')
      const compilerOptions = { ...setting.compilerOptions, baseUrl: '.' }
      const asking = (which: string, specifier: string) => {
        folder.write({ [`${at}-${which}/src/shared/index.ts`]: NO_BASE })
        return folder.asking(`${at}-${which}`, { ...setting, compilerOptions }, [specifier])
      }
      const [byFolder] = asking('one', 'src/shared').imports
      const told = modules(asking('two', './nothing.js').p).should().notImportFrom('src/shared')
      expect(told.violations().map((v) => v.message)).toEqual(
        byFolder?.says ? [] : [expect.stringContaining('names a folder')],
      )
    })
  },
)
