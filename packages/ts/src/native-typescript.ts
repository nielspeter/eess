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
    isRecord(member(v, 'SyntaxKind')) &&
    NEEDED.every((name) => typeof member(v, name) === 'function')
  )
}

/** The error a `typescript` that cannot be read with is refused by: by its path and what it lacks. */
class TypescriptUnreadable extends Error {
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
      `the \`typescript\` at ${dir} is not one eess-ts's checker can read: it lacks ${lacks.join(', ') || 'its `version` or `SyntaxKind`'}`,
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
 * The adopter's own ts-morph, where one resolves from the working directory the process had when this
 * module loaded, as its code would resolve it; `undefined` where none does. eess-ts reads it only to
 * hand back what that ts-morph numbers and makes: its `SyntaxKind`, and a ts-morph project for a
 * caller who asks for one (`project()`'s `_project`). It is the adopter's: eess-ts does not depend on it.
 */
const LOADED_IN = process.cwd()
let adopters: { module: unknown; dir: string } | undefined
export function adopterTsMorph(): unknown {
  return adopterTsMorphRead().module
}
function adopterTsMorphRead(): { module: unknown; dir: string } {
  if (adopters === undefined) {
    const resolver = createRequire(join(LOADED_IN, 'package.json'))
    adopters = { module: undefined, dir: LOADED_IN }
    try {
      const entry = resolver.resolve('ts-morph')
      const module: unknown = resolver(entry)
      adopters = { module, dir: dirname(dirname(entry)) }
    } catch (error) {
      if (!notFound(error)) throw error
    }
  }
  return adopters
}

/**
 * The TypeScript a ts-morph project's program was made with (one `project()` made for a caller who
 * asked for it, or one the caller built by hand): the adopter's ts-morph's, whose nodes and program
 * it reads; the project's own `typescript` (of `from`, else the working directory) where no ts-morph
 * of the adopter's resolves.
 */
export function tsMorphTypescript(from?: string): LoadedTypescript {
  const read = adopterTsMorphRead()
  const theirs = member(read.module, 'ts')
  if (isTypescript(theirs)) return { ts: theirs, origin: 'ts-morph', dir: read.dir }
  return typescriptFor(from ?? join(LOADED_IN, 'package.json'))
}

/**
 * The kind numbers `getKind()` answers, as a table of each name's number and each number's name: the
 * adopter's own ts-morph's `SyntaxKind` where it has one, else the working directory's project's
 * `typescript`'s, else eess-ts's own. Read on the first view: resolving costs a process that makes
 * no view some 20 ms (finding 5161).
 */
let kindsTable: Record<string, number | string | undefined> | undefined
export function viewKinds(): Record<string, number | string | undefined> {
  kindsTable ??= (() => {
    const theirs = member(adopterTsMorph(), 'SyntaxKind')
    if (isRecord(theirs)) return kindTable(theirs)
    return kindTable(typescriptFor(join(LOADED_IN, 'package.json')).ts.SyntaxKind)
  })()
  return kindsTable
}

/** An enum of kinds (`SyntaxKind`) as the table it is at run time: each name's number, each number's name. */
function kindTable(kinds: object): Record<string, number | string | undefined> {
  return Object.fromEntries(
    Object.entries(kinds).filter(
      (e): e is [string, number | string] => typeof e[1] === 'number' || typeof e[1] === 'string',
    ),
  )
}

/** TypeScript's scan of comment ranges, for the view: the working directory's project's `typescript`, else eess-ts's own. */
export function scanningTypescript(): Ts {
  return typescriptFor(join(LOADED_IN, 'package.json')).ts
}
