/**
 * The TypeScript the native view and its checker read with (bug 0725, ADR-025 clauses 6 and 10): no
 * ts-morph. A type read is answered by "a `Program` built from the rule's tsconfig, with the
 * `typescript` package that project resolves": the package Node resolves from the tsconfig's folder,
 * as the project's own code would import it, and eess-ts's own `typescript` (its dependency) where the
 * project resolves none. Each is loaded once, on its first read, never when eess-ts is imported
 * (finding 6150). This module and `native-checker.ts` are the host's checker: the only TypeScript of
 * eess-ts that reads the compiler's API.
 *
 * The view's kinds are numbered as the adopter's code compares them (ADR-025 clause 6: "`getKind()`
 * returns the `SyntaxKind` number the adopter imports"): by the `SyntaxKind` of the adopter's own
 * ts-morph, where one resolves from the working directory, read for that table only (eess-ts does not
 * depend on it); else by the project's `typescript`; else by eess-ts's own.
 */
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import type { ts as tsm } from 'ts-morph'
import { isRecord } from '@nielspeter/eess/internal'
import { member } from './native-read.js'

type Ts = typeof tsm

/** A `typescript` package as it was loaded: the module, whose it is, and where it was read from. */
export interface LoadedTypescript {
  readonly ts: Ts
  /**
   * `project`: the package the rule's project resolves; `eess-ts`: eess-ts's own dependency;
   * `ts-morph`: the TypeScript of the adopter's own ts-morph, for a ts-morph project's program.
   */
  readonly origin: 'project' | 'eess-ts' | 'ts-morph'
  /** The folder of the package's `package.json`. */
  readonly dir: string
}

/** The compiler API the checker and the view read: a package without one of these is refused by name. */
const NEEDED = [
  'createProgram',
  'createLanguageServiceSourceFile',
  'parseConfigFileTextToJson',
  'parseJsonConfigFileContent',
  'getDefaultLibFilePath',
  'flattenDiagnosticMessageText',
  'getLeadingCommentRanges',
  'getTrailingCommentRanges',
  'forEachChild',
  'isFunctionLike',
] as const

/** A `typescript` module, checked for the compiler API eess-ts reads (ADR-005: no cast). */
function isTypescript(v: unknown): v is Ts {
  return (
    typeof member(v, 'version') === 'string' &&
    typeof member(v, 'versionMajorMinor') === 'string' &&
    isRecord(member(v, 'SyntaxKind')) &&
    NEEDED.every((name) => typeof member(v, name) === 'function')
  )
}

/** The error a `typescript` that cannot be read with is refused by: by its path and what it lacks. */
export class TypescriptUnreadable extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'TypescriptUnreadable'
  }
}

const loaded = new Map<string, LoadedTypescript>()

/** The `typescript` package whose main file is `entry`, in the folder `dir`, loaded once. */
function load(entry: string, dir: string, origin: LoadedTypescript['origin']): LoadedTypescript {
  const key = `${origin}\0${entry}`
  const kept = loaded.get(key)
  if (kept !== undefined) return kept
  const required: unknown = createRequire(entry)(entry)
  if (!isTypescript(required)) {
    const lacks = NEEDED.filter((n) => typeof member(required, n) !== 'function')
    throw new TypescriptUnreadable(
      `the \`typescript\` at ${dir} is not one eess-ts's checker can read: it lacks ${lacks.join(', ') || 'its `version` or `SyntaxKind`'}. ` +
        "eess-ts answers a type read with TypeScript's JavaScript compiler API, from the `typescript` the rule's tsconfig resolves: " +
        'give that project a `typescript` that has the API (TypeScript 5.x does)',
    )
  }
  const made: LoadedTypescript = { ts: required, origin, dir }
  loaded.set(key, made)
  return made
}

/** Whether `error` is Node's "no such module" (the package does not resolve from there). */
function notFound(error: unknown): boolean {
  const code = member(error, 'code')
  return code === 'MODULE_NOT_FOUND' || code === 'ERR_MODULE_NOT_FOUND'
}

/**
 * The `typescript` that resolves from `from` (a file's path or URL): its main file and its folder;
 * `undefined` where none does.
 */
function resolvedFrom(from: string): { entry: string; dir: string } | undefined {
  const resolver = createRequire(from)
  let entry: string
  try {
    entry = resolver.resolve('typescript')
  } catch (error) {
    if (notFound(error)) return undefined
    throw error
  }
  let dir: string
  try {
    dir = dirname(resolver.resolve('typescript/package.json'))
  } catch (error) {
    void error // deliberate: a package that exports no package.json is named by its main file's folder
    dir = dirname(entry)
  }
  return { entry, dir }
}

/** eess-ts's own `typescript`, its dependency. */
function ownTypescript(): LoadedTypescript {
  const own = resolvedFrom(import.meta.url)
  if (own === undefined)
    throw new TypescriptUnreadable(
      'eess-ts resolves no `typescript` of its own: reinstall @nielspeter/eess-ts, which depends on it',
    )
  return load(own.entry, own.dir, 'eess-ts')
}

/**
 * The `typescript` the project of `tsconfig` resolves (from the tsconfig's folder, as the project's
 * own code resolves it), or eess-ts's own where it resolves none.
 */
export function typescriptFor(tsconfig: string): LoadedTypescript {
  const theirs = resolvedFrom(tsconfig)
  return theirs === undefined ? ownTypescript() : load(theirs.entry, theirs.dir, 'project')
}

/** How a checker names its TypeScript: its version, whose it is and where it is. */
export function described(t: LoadedTypescript): string {
  const whose = { project: "the project's", 'eess-ts': "eess-ts's own", 'ts-morph': "ts-morph's" }
  return `TypeScript ${t.ts.version} (${whose[t.origin]}, ${t.dir})`
}

/**
 * The working directory the process had when this module loaded: where the adopter's own code resolves
 * its packages from, for the kinds (below) and for a ts-morph project made for a caller.
 */
const LOADED_IN = process.cwd()

/** The folder of the ts-morph that resolves from the working directory, found without loading it. */
let tsMorphFolder: { dir: string | undefined } | undefined
function adopterTsMorphDir(): string | undefined {
  if (tsMorphFolder === undefined) {
    tsMorphFolder = { dir: undefined }
    try {
      const manifest = createRequire(join(LOADED_IN, 'package.json')).resolve(
        'ts-morph/package.json',
      )
      tsMorphFolder = { dir: dirname(manifest) }
    } catch (error) {
      if (!notFound(error)) throw error
    }
  }
  return tsMorphFolder.dir
}

/**
 * The adopter's own ts-morph module, loaded only for a caller who asks for a ts-morph project
 * (`project()`'s `_project`, or an element of a file the engine builds no view of, finding 4923);
 * `undefined` where none resolves from the working directory. eess-ts never loads it otherwise.
 */
let adopters: { module: unknown } | undefined
export function adopterTsMorph(): unknown {
  if (adopters === undefined) {
    const dir = adopterTsMorphDir()
    adopters = {
      module: dir === undefined ? undefined : createRequire(join(dir, 'package.json'))('ts-morph'),
    }
  }
  return adopters.module
}

/**
 * The TypeScript the adopter's ts-morph carries (`@ts-morph/common`'s own `typescript.js`), loaded
 * without loading ts-morph, or its `@ts-morph/common` and the packages they depend on;
 * `undefined` where no ts-morph resolves from the working directory. A ts-morph whose TypeScript
 * cannot be found so is refused by name, never replaced by another TypeScript.
 */
let carried: { t: LoadedTypescript | undefined } | undefined
function tsMorphsOwnTypescript(): LoadedTypescript | undefined {
  if (carried === undefined) {
    const dir = adopterTsMorphDir()
    if (dir === undefined) carried = { t: undefined }
    else {
      const common = commonOf(dir)
      carried = { t: load(join(common, 'dist', 'typescript.js'), common, 'ts-morph') }
    }
  }
  return carried.t
}

/** The folder of the `@ts-morph/common` the ts-morph in `dir` resolves; refused by name where it resolves none. */
function commonOf(dir: string): string {
  try {
    return dirname(
      createRequire(join(dir, 'package.json')).resolve('@ts-morph/common/package.json'),
    )
  } catch (error) {
    if (!notFound(error)) throw error
    throw new TypescriptUnreadable(
      `the ts-morph at ${dir} resolves no \`@ts-morph/common\`, whose TypeScript numbers its kinds: reinstall ts-morph`,
    )
  }
}

/**
 * The major and minor version of the TypeScript the ts-morph in `dir` carries, as its
 * `@ts-morph/common` was built with it (its manifest's `typescript`), read without loading anything;
 * `undefined` where the manifest does not say.
 */
function carriedVersion(dir: string): string | undefined {
  try {
    const manifest = join(commonOf(dir), 'package.json')
    // Node's own reading of a manifest, as it reads one to resolve a package.
    const read: unknown = createRequire(manifest)(manifest)
    const pinned = member(member(read, 'devDependencies'), 'typescript')
    return typeof pinned === 'string' ? /^\D*(\d+\.\d+)\./.exec(pinned)?.[1] : undefined
  } catch (error) {
    void error // deliberate: a manifest that cannot be read says nothing, and the TypeScript is loaded
    return undefined
  }
}

/**
 * The TypeScript a ts-morph project's program was made with (one `project()` made for a caller who
 * asked for it, or one the caller built by hand): the adopter's ts-morph's own, whose nodes and
 * program it reads; the project's own `typescript` (of `from`, else the working directory) where no
 * ts-morph of the adopter's resolves.
 */
export function tsMorphTypescript(from?: string): LoadedTypescript {
  return tsMorphsOwnTypescript() ?? typescriptFor(from ?? join(LOADED_IN, 'package.json'))
}

/**
 * The kind numbers `getKind()` answers, as a table of each name's number and each number's name: the
 * numbers of the TypeScript the adopter's own ts-morph carries where one resolves from the working
 * directory; else the working directory's project's `typescript`'s; else eess-ts's own. ts-morph is
 * never loaded for them: where the version its `@ts-morph/common` was built with has the major and
 * minor of the project's `typescript` (or eess-ts's own), that one's table is read, since a
 * TypeScript's kinds change only with its minor version; else ts-morph's own `typescript.js` alone.
 * A project `typescript` eess-ts cannot read numbers by eess-ts's own: the kinds' names are the
 * same, and only the checker needs that TypeScript. Read on the first view: resolving costs a
 * process that makes no view some 20 ms (finding 5161).
 */
let kindsTable: Record<string, number | string | undefined> | undefined
export function viewKinds(): Record<string, number | string | undefined> {
  kindsTable ??= (() => {
    const local = readableHere()
    const dir = adopterTsMorphDir()
    if (dir === undefined) return kindTable(local.ts.SyntaxKind)
    const version = carriedVersion(dir)
    if (version !== undefined && version === local.ts.versionMajorMinor)
      return kindTable(local.ts.SyntaxKind)
    return kindTable((tsMorphsOwnTypescript() ?? local).ts.SyntaxKind)
  })()
  return kindsTable
}

/** The working directory's project's `typescript`, or eess-ts's own where it has none or one eess-ts cannot read. */
function readableHere(): LoadedTypescript {
  try {
    return typescriptFor(join(LOADED_IN, 'package.json'))
  } catch (error) {
    if (!(error instanceof TypescriptUnreadable)) throw error
    return ownTypescript()
  }
}

/** An enum of kinds (`SyntaxKind`) as the table it is at run time: each name's number, each number's name. */
function kindTable(kinds: object): Record<string, number | string | undefined> {
  return Object.fromEntries(
    Object.entries(kinds).filter(
      (e): e is [string, number | string] => typeof e[1] === 'number' || typeof e[1] === 'string',
    ),
  )
}

/** TypeScript's scan of comment ranges, for the view: eess-ts's own, since the scan is the same in every version. */
export function scanningTypescript(): Ts {
  return ownTypescript().ts
}
