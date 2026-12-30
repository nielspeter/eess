import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, join } from 'node:path'
import ts from 'typescript'
import { afterAll, beforeAll, describe, expect, it } from 'vitest'
import { classes, modules, project } from '../src/index.js'
import type { ArchProject } from '../src/index.js'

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

let dir = ''
function write(files: Record<string, string>): void {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(dir, name)), { recursive: true })
    writeFileSync(join(dir, name), text)
  }
}
beforeAll(() => {
  dir = realpathSync(mkdtempSync(join(tmpdir(), 'eess-1251-')))
  for (const [name, exports] of Object.entries(EXPORTS)) {
    const at = `node_modules/@types/${name}`
    write({
      [`${at}/package.json`]: JSON.stringify({
        name: `@types/${name}`,
        types: 'index.d.ts',
        exports,
      }),
      ...Object.fromEntries(FILES.map((file) => [`${at}/${file}`, CLASSES])),
    })
  }
  // `react` itself is installed beside its types, as in every project: JavaScript, and no types
  write({
    'node_modules/react/package.json': JSON.stringify({
      name: 'react',
      exports: { '.': './index.js', './jsx-runtime': './jsx-runtime.js' },
    }),
    'node_modules/react/index.js': 'exports.PureComponent = class {}\n',
    'node_modules/react/jsx-runtime.js': '',
  })
})
afterAll(() => rmSync(dir, { recursive: true, force: true }))

/** A project whose files each import one of {@link ASKED}, by `text`. */
function asking(
  name: string,
  type: string,
  compilerOptions: Record<string, string>,
  extension: string,
  text: (specifier: string) => string,
): { p: ArchProject; options: ts.CompilerOptions; files: string[] } {
  const files = ASKED.map((_, i) => `${name}/src/f${String(i)}${extension}`)
  write({
    [`${name}/package.json`]: JSON.stringify({ name, type }),
    [`${name}/tsconfig.json`]: JSON.stringify({
      compilerOptions: { target: 'es2022', types: [], ...compilerOptions },
      include: ['src'],
    }),
    ...Object.fromEntries(files.map((file, i) => [file, text(ASKED[i] ?? '')])),
  })
  const config = join(dir, name, 'tsconfig.json')
  const read = ts.parseJsonConfigFileContent(
    JSON.parse(readFileSync(config, 'utf8')),
    ts.sys,
    dirname(config),
  )
  return { p: project(config), options: read.options, files: files.map((file) => join(dir, file)) }
}
const extending = (specifier: string) =>
  `import { PureComponent } from '${specifier}'\nexport class Card extends PureComponent {}\n`
const calling = (specifier: string) => `export const loaded = import('${specifier}')\n`
const node = (module: string) => ({ module, moduleResolution: module })

describe.each([
  ['nodenext, an ES module', 'module', node('nodenext'), '.ts', extending],
  ['node16, an ES module', 'module', node('node16'), '.ts', extending],
  ['nodenext, a .mts file of a CommonJS project', 'commonjs', node('nodenext'), '.mts', extending],
  ['nodenext, an import() of a CommonJS file', 'commonjs', node('nodenext'), '.ts', calling],
  ['nodenext, a CommonJS file', 'commonjs', node('nodenext'), '.ts', extending],
  ['bundler', 'module', { module: 'esnext', moduleResolution: 'bundler' }, '.ts', extending],
  ['node10', 'module', { module: 'esnext', moduleResolution: 'node10' }, '.ts', extending],
] as const)('%s', (name, type, options, extension, text) => {
  const at = () => asking(name.replace(/\W+/g, '-'), type, options, extension, text)

  it('an import leads where TypeScript says', () => {
    const { p, options, files } = at()
    // A finding names an import by the path that it leads to
    const found = new Map(
      modules(p)
        .should()
        .notImportFrom('**/node_modules/@types/**')
        .violations()
        .map((v) => [v.file, /imports "([^"]+)"/.exec(v.message)?.[1]]),
    )
    const program = ts.createProgram(files, options)
    const says = (file: string, specifier: string) => {
      const source = program.getSourceFile(file)
      const [written] = source ? importsOf(source) : []
      const mode = source && written && program.getModeForUsageLocation(source, written)
      return ts.resolveModuleName(specifier, file, options, ts.sys, undefined, undefined, mode)
        .resolvedModule?.resolvedFileName
    }
    const typed = (path: string | undefined) => (path?.includes('/@types/') ? path : undefined)
    expect(files.map((file, i) => [ASKED[i], found.get(file)])).toEqual(
      files.map((file, i) => [ASKED[i], typed(says(file, ASKED[i] ?? ''))]),
    )
    expect(found.get(files[0] ?? '')).toBe(join(dir, 'node_modules/@types/react/index.d.ts'))
  })

  it.runIf(text === extending)('a class is seen to extend what the package exports', () => {
    const { p, files } = at()
    const extended = classes(p).that().extend('Component').should().notExist().violations()
    const imports = modules(p).should().notImportFrom('**/node_modules/@types/**').violations()
    const names = (of: { file: string }[]) => of.map((v) => basename(v.file)).sort()
    expect(names(extended)).toEqual(names(imports))
    expect(names(extended)).toContain(basename(files[0] ?? ''))
  })
})

it('a file that is no declaration is not taken from a package of types', () => {
  write({ 'one/src/a.ts': extending('a-source') })
  const { p } = asking('one', 'module', node('nodenext'), '.ts', extending)
  const found = modules(p).should().notImportFrom('**/@types/a-source/**').violations()
  expect(found.map((v) => v.message)).toEqual([])
  const asked = modules(p).should().notImportFrom('a-source').violations()
  expect(asked.map((v) => basename(v.file))).toEqual(['a.ts'])
})

/** The module names that `source` writes, in an import or in an `import()`. */
function importsOf(source: ts.SourceFile): ts.StringLiteralLike[] {
  const found: ts.StringLiteralLike[] = []
  const visit = (at: ts.Node): void => {
    if (ts.isImportDeclaration(at) && ts.isStringLiteralLike(at.moduleSpecifier))
      found.push(at.moduleSpecifier)
    if (ts.isCallExpression(at) && at.expression.kind === ts.SyntaxKind.ImportKeyword) {
      const [name] = at.arguments
      if (name && ts.isStringLiteralLike(name)) found.push(name)
    }
    ts.forEachChild(at, visit)
  }
  visit(source)
  return found
}
