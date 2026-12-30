import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import ts from 'typescript'
import { modules, project } from '../../src/index.js'
import type { ArchProject } from '../../src/index.js'

/** Where an import leads, by the engine and by TypeScript's own resolver, in each way that a file may ask. */

const extending = (specifier: string) =>
  `import { PureComponent } from '${specifier}'\nexport class Card extends PureComponent {}\n`
const calling = (specifier: string) => `export const loaded = import('${specifier}')\n`
const node = (module: string) => ({ module, moduleResolution: module })

/** A project of one kind, whose files each write one import. */
export interface Setting {
  /** The `type` of its `package.json`. */
  readonly type: 'module' | 'commonjs'
  readonly compilerOptions: Record<string, unknown>
  readonly extension: string
  readonly text: (specifier: string) => string
  /** Whether the text has a class, `Card`, that extends the `PureComponent` that it imports. */
  readonly extends: boolean
}
const setting = (
  type: Setting['type'],
  compilerOptions: Record<string, string>,
  extension = '.ts',
  text = extending,
): Setting => ({ type, compilerOptions, extension, text, extends: text === extending })

export const SETTINGS: [string, Setting][] = [
  ['nodenext, an ES module', setting('module', node('nodenext'))],
  ['node16, an ES module', setting('module', node('node16'))],
  ['nodenext, a .mts file of a CommonJS project', setting('commonjs', node('nodenext'), '.mts')],
  [
    'nodenext, an import() of a CommonJS file',
    setting('commonjs', node('nodenext'), '.ts', calling),
  ],
  ['nodenext, a CommonJS file', setting('commonjs', node('nodenext'))],
  ['bundler', setting('module', { module: 'esnext', moduleResolution: 'bundler' })],
  ['node10', setting('module', { module: 'esnext', moduleResolution: 'node10' })],
]

/** One import: the path that the engine gives it, and the declaration or source file that TypeScript does. */
export interface Import {
  readonly file: string
  readonly specifier: string
  readonly found: string | undefined
  readonly says: string | undefined
  /** The classes that TypeScript finds above the `Card` of the file, by name. */
  readonly bases: readonly string[]
}

/** Files in a folder of the test's own; {@link TestFolder.remove} takes it away. */
export class TestFolder {
  readonly path: string
  constructor(name: string) {
    this.path = realpathSync(mkdtempSync(join(tmpdir(), name)))
  }
  write(files: Record<string, string>): void {
    for (const [name, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.path, name)), { recursive: true })
      writeFileSync(join(this.path, name), text)
    }
  }
  remove(): void {
    rmSync(this.path, { recursive: true, force: true })
  }

  /**
   * A project in the folder `name` with a file for each of `specifiers`; `manifest`: more of its
   * `package.json`.
   */
  asking(
    name: string,
    { type, compilerOptions, extension, text }: Setting,
    specifiers: readonly string[],
    manifest: Record<string, unknown> = {},
  ): { p: ArchProject; imports: Import[] } {
    const files = specifiers.map((_, i) => `${name}/src/f${String(i)}${extension}`)
    this.write({
      [`${name}/package.json`]: JSON.stringify({ name, type, ...manifest }),
      [`${name}/tsconfig.json`]: JSON.stringify({
        compilerOptions: { target: 'es2022', types: [], ...compilerOptions },
        include: ['src'],
      }),
      ...Object.fromEntries(files.map((file, i) => [file, text(specifiers[i] ?? '')])),
    })
    const config = join(this.path, name, 'tsconfig.json')
    const p = project(config)
    // A finding names an import by the path that it leads to, and by its text where it leads nowhere
    const found = new Map(
      modules(p)
        .should()
        .notImportFrom('**')
        .violations()
        .map((v) => [v.file, /"(\/[^"]+)"/.exec(v.message)?.[1]]),
    )
    const { options } = ts.parseJsonConfigFileContent(
      JSON.parse(readFileSync(config, 'utf8')),
      ts.sys,
      dirname(config),
    )
    const paths = files.map((file) => join(this.path, file))
    const program = ts.createProgram(paths, options)
    const imports = paths.map((file, i): Import => {
      const specifier = specifiers[i] ?? ''
      const bases = basesIn(program, file)
      return {
        file,
        specifier,
        found: found.get(file),
        says: says(program, file, specifier),
        bases,
      }
    })
    return { p, imports }
  }
}

function says(program: ts.Program, file: string, specifier: string): string | undefined {
  const source = program.getSourceFile(file)
  const written = source && importIn(source)
  if (!source || !written) throw new Error(`${file} has no import`)
  const options = program.getCompilerOptions()
  const { resolvedModule } = ts.resolveModuleName(
    specifier,
    file,
    options,
    ts.sys,
    undefined,
    undefined,
    program.getModeForUsageLocation(source, written),
  )
  // JavaScript that no declaration stands beside is no file of a program without `allowJs`, nor in a package
  const path = resolvedModule?.resolvedFileName
  const taken = options.allowJs === true && !path?.includes('/node_modules/')
  return path !== undefined && /\.[cm]?jsx?$/.test(path) && !taken ? undefined : path
}

function basesIn(program: ts.Program, file: string): string[] {
  const checker = program.getTypeChecker()
  const above = (type: ts.Type): string[] =>
    type.isClassOrInterface()
      ? checker.getBaseTypes(type).flatMap((base) => [base.symbol.name, ...above(base)])
      : []
  const statements = program.getSourceFile(file)?.statements ?? []
  return statements
    .filter(ts.isClassDeclaration)
    .flatMap((card) => above(checker.getTypeAtLocation(card)))
}

/** The name that the first import or `import()` of `node` writes. */
function importIn(node: ts.Node): ts.StringLiteralLike | undefined {
  if (ts.isImportDeclaration(node) && ts.isStringLiteralLike(node.moduleSpecifier))
    return node.moduleSpecifier
  if (ts.isCallExpression(node) && node.expression.kind === ts.SyntaxKind.ImportKeyword) {
    const [name] = node.arguments
    if (name && ts.isStringLiteralLike(name)) return name
  }
  return ts.forEachChild(node, importIn)
}
