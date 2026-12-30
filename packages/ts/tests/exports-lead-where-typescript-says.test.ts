import { basename, join } from 'node:path'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { classes, modules, project } from '../src/index.js'
import { SETTINGS, TestFolder } from './support/beside-typescript.js'

/**
 * Bug 1252: Node takes the first condition of `exports` that holds, and asks then whether its file is there.
 * TypeScript looks for a file at each one that holds, and goes on where there is none. TypeScript's own answer
 * stands beside each.
 */
/** Packages by what their `exports` say, and what is asked of each behind its name. */
const PACKAGES: Record<string, { exports: unknown; asked?: string[] }> = {
  // `import` before `types`, and no declaration beside the JavaScript: svgo, yargs, class-variance-authority
  'import-first': {
    exports: { '.': { import: './only.mjs', require: './only.cjs', types: './index.d.ts' } },
  },
  // The name with its extension, by a pattern that adds one: @modelcontextprotocol/sdk
  sdk: {
    exports: { './*': { types: './dist/*.d.ts', import: './dist/*', require: './dist/*' } },
    asked: ['/types.js', '/sub/deep.js', '/types', '/gone.js'],
  },
  gone: { exports: { types: './gone.d.ts', default: './index.js' } },
  list: { exports: ['./gone.d.ts', './only.mjs', './index.d.ts'] },
  nested: {
    exports: {
      node: { import: { types: './gone.d.ts' }, require: { types: './gone.d.ts' } },
      default: [{ types: './gone.d.ts' }, './index.d.ts'],
    },
  },
  'past-null': { exports: { '.': { types: null, default: './index.d.ts' } } },
  // A declaration beside the JavaScript is that condition's file, and nothing after it is asked
  beside: {
    exports: { import: './dist/types.js', require: './dist/types.js', types: './index.d.ts' },
  },
  // The best key is asked alone
  'best-key': {
    exports: { './a*': './gone/*.d.ts', './*': './dist/*.d.ts' },
    asked: ['/ab', '/types'],
  },
  'a-folder': { exports: { './dist/': './dist/' }, asked: ['/dist/types.js', '/dist/gone.js'] },
  'leaves-it': {
    exports: { '.': ['../gone/index.d.ts', './node_modules/x/index.d.ts', './dist/types.d.ts'] },
  },
  'no-key': { exports: { './sub': './index.d.ts' }, asked: ['', '/other', '/sub', '/'] },
  'a-slash': { exports: './index.d.ts', asked: ['/'] },
}
const CLASSES = `export declare class Component { x: number }
export declare class PureComponent extends Component {}
`
const FILES = {
  'index.d.ts': CLASSES,
  'index.js': '',
  'only.mjs': '',
  'only.cjs': '',
  'dist/types.js': '',
  'dist/types.d.ts': CLASSES,
  'dist/ab.d.ts': CLASSES,
  'dist/sub/deep.js': '',
  'dist/sub/deep.d.ts': CLASSES,
  'node_modules/x/index.d.ts': CLASSES,
}
const ASKED = Object.entries(PACKAGES).flatMap(([name, { asked = [''] }]) =>
  [name, `at-${name}`].flatMap((name) => asked.map((subpath) => name + subpath)),
)
/** What the project's own `package.json` says: `imports`, and `exports` by its own name. */
const OWN = {
  name: 'own-name',
  imports: {
    '#own': { types: './gone.d.ts', default: './own/index.d.ts' },
    '#package': { types: './gone.d.ts', default: 'sdk/types.js' },
    '#below/*': { import: './gone/*.js', require: './gone/*.js', default: './own/*.js' },
  },
  exports: { '.': { types: './gone.d.ts', default: './own/index.d.ts' } },
}

let folder: TestFolder
const inFolder = (at: string, files: Record<string, string>) =>
  Object.fromEntries(Object.entries(files).map(([file, text]) => [`${at}/${file}`, text]))
const slug = (name: string) => name.replace(/\W+/g, '-')
beforeAll(() => {
  folder = new TestFolder('eess-1252-')
  for (const [name, { exports }] of Object.entries(PACKAGES)) {
    const files = { ...FILES, 'package.json': JSON.stringify({ name, exports }) }
    folder.write(inFolder(`node_modules/${name}`, files))
    // The same package under `@types`, by a name that nothing else has
    folder.write(inFolder(`node_modules/@types/at-${name}`, files))
  }
  // A file of a package asks too, on the way from a class to its base
  folder.write({
    'node_modules/through/package.json': JSON.stringify({ types: './index.d.ts' }),
    'node_modules/through/index.d.ts': "export { PureComponent } from 'sdk/types.js'\n",
  })
  for (const [name] of SETTINGS) folder.write({ [`${slug(name)}/own/index.d.ts`]: CLASSES })
})
afterAll(() => {
  folder.remove()
})

describe.each(SETTINGS)('%s', (name, setting) => {
  const asking = () =>
    folder.asking(
      slug(name),
      setting,
      [...ASKED, 'through', '#own', '#package', '#below/index', 'own-name'],
      OWN,
    )

  it('an import leads where TypeScript says', () => {
    const { imports } = asking()
    expect(imports.map((it) => [it.specifier, it.found])).toEqual(
      imports.map((it) => [it.specifier, it.says]),
    )
  })

  it.runIf(setting.extends)('a class is seen to extend what the package exports', () => {
    const { p, imports } = asking()
    const cards = classes(p).that().resideInFolder('**/src').and().extend('Component')
    const extended = cards.should().notExist().violations()
    const says = new Map(imports.map((it) => [it.specifier, it.says]))
    // `through` leads on to a base where the name that it writes itself does
    if (says.get('sdk/types.js') === undefined) says.delete('through')
    const led = imports.filter((it) => says.get(it.specifier) !== undefined).map((it) => it.file)
    expect(extended.map((v) => v.file).sort()).toEqual(led.sort())
  })

  it.each([{}, { allowJs: true }])('a name of the project itself, with %o', (more) => {
    const at = `itself-${slug(name)}-${String(Object.keys(more).length)}`
    // `sdk/types.js` is typed in its package, and the project leads the name to a file of its own
    const paths = { 'sdk/types.js': ['./own/untyped.js'], 'import-first': ['./own/index.d.ts'] }
    const to = {
      import: './own/untyped.js',
      require: './own/untyped.js',
      types: './own/index.d.ts',
    }
    folder.write({ [`${at}/own/index.d.ts`]: CLASSES, [`${at}/own/untyped.js`]: 'export {}\n' })
    const { imports } = folder.asking(
      at,
      { ...setting, compilerOptions: { ...setting.compilerOptions, ...more, paths } },
      ['sdk/types.js', 'import-first', 'itself', '#itself'],
      { name: 'itself', exports: { '.': to }, imports: { '#itself': to } },
    )
    expect(imports.map((it) => [it.specifier, it.found])).toEqual(
      imports.map((it) => [it.specifier, it.says]),
    )
  })

  it('the package in the next folder up is asked where the nearer one gives nothing', () => {
    const at = `up-${slug(name)}`
    const types = (file: string) => JSON.stringify({ exports: { '.': { types: file } } })
    folder.write({
      [`${at}/node_modules/farther/package.json`]: types('./gone.d.ts'),
      'node_modules/farther/package.json': types('./it.d.ts'),
      'node_modules/farther/it.d.ts': CLASSES,
    })
    const { p, imports } = folder.asking(at, setting, ['farther'])
    const led = imports.filter((it) => it.says !== undefined).map((it) => it.file)
    const glob = join(folder.path, 'node_modules/farther/**')
    const found = modules(p).should().notImportFrom(glob).violations()
    expect(found.map((v) => v.file)).toEqual(led)
  })
})

// TypeScript follows a `#` name from another, and has no end where one leads to itself. Node gives it nothing
it('a # name that leads to itself leads nowhere', () => {
  const imports = { '#one': '#two', '#two': '#one', '#self': '#self', '#own': './own/index.d.ts' }
  folder.write({
    'round/package.json': JSON.stringify({ type: 'module', imports }),
    'round/own/index.d.ts': CLASSES,
    ...Object.fromEntries(
      Object.keys(imports).map((name) => [
        `round/src/${name.slice(1)}.ts`,
        `import '${name}'\nexport {}\n`,
      ]),
    ),
  })
  for (const module of ['nodenext', 'preserve']) {
    folder.write({
      'round/tsconfig.json': JSON.stringify({ compilerOptions: { module }, include: ['src'] }),
    })
    const p = project(join(folder.path, 'round/tsconfig.json'))
    const found = modules(p).should().notImportFrom('**/own/**').violations()
    expect(found.map((v) => basename(v.file))).toEqual(['own.ts'])
  }
})
