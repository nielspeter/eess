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
import { dirname, join, resolve } from 'node:path'
import { realpathSync } from 'node:fs'
import type { ts as tsm } from 'ts-morph'
import { isRecord } from '@nielspeter/eess/internal'
import { member } from './native-read.js'

export type Ts = typeof tsm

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
 * The working directory the process had when this module loaded: the anchor of a read that names no
 * project (a project the caller built by hand, a matcher described outside a rule). A read that names
 * a project is anchored at its tsconfig (bug 0734, the product review's monorepo finding).
 */
const LOADED_IN = process.cwd()
export const WORKING_DIRECTORY = join(LOADED_IN, 'package.json')

// ─── The adopter's ts-morph: one resolver for every number the view writes (bug 0734) ─────────────

/**
 * The adopter's ts-morph, as an anchor (a tsconfig, or a file of the project) resolves it: its folder,
 * the major and minor version of the TypeScript it carries (its `@ts-morph/common`'s manifest, read
 * without loading anything), and that TypeScript, loaded on demand and once per folder.
 */
export interface AdopterTsMorph {
  readonly dir: string
  readonly carried: string | undefined
  typescript(): LoadedTypescript
}
const tsMorphByFolder = new Map<string, AdopterTsMorph>()
const tsMorphByAnchor = new Map<string, AdopterTsMorph | null>()

function adopterTsMorphAt(anchor: string): AdopterTsMorph | undefined {
  const at = dirname(anchor)
  const kept = tsMorphByAnchor.get(at)
  if (kept !== undefined) return kept ?? undefined
  let dir: string | undefined
  try {
    dir = dirname(createRequire(anchor).resolve('ts-morph/package.json'))
  } catch (error) {
    if (!notFound(error)) throw error
  }
  let found: AdopterTsMorph | undefined
  if (dir !== undefined) {
    const folder = dir
    found = tsMorphByFolder.get(folder)
    if (found === undefined) {
      let loaded: LoadedTypescript | undefined
      found = {
        dir: folder,
        carried: carriedVersion(folder),
        typescript: () => {
          if (loaded === undefined) {
            const common = commonOf(folder)
            try {
              loaded = load(join(common, 'dist', 'typescript.js'), common, 'ts-morph')
            } catch (error) {
              if (error instanceof TypescriptUnreadable) throw error
              throw new TypescriptUnreadable(
                `the TypeScript the ts-morph at ${folder} carries (${join(common, 'dist', 'typescript.js')}) cannot be loaded: ${error instanceof Error ? error.message : String(error)}. Fix: reinstall ts-morph`,
              )
            }
          }
          return loaded
        },
      }
      tsMorphByFolder.set(folder, found)
    }
  }
  tsMorphByAnchor.set(at, found ?? null)
  return found
}

/**
 * The adopter's own ts-morph module, loaded only for a caller who asks for a ts-morph project
 * (`project()`'s `_project`, or an element of a file the engine builds no view of, finding 4923), as
 * `anchor` resolves it; `undefined` where none does. eess-ts never loads it otherwise.
 */
export function adopterTsMorph(anchor: string = WORKING_DIRECTORY): unknown {
  const found = adopterTsMorphAt(anchor)
  return found === undefined
    ? undefined
    : createRequire(join(found.dir, 'package.json'))('ts-morph')
}

/**
 * Where eess-ts resolves the ts-morph that makes a ts-morph project of `tsconfig` (`_project`, finding
 * 4923): the project's own (its tsconfig), as its views are numbered; the working directory's where the
 * project resolves none (the caller's, whose ts-morph then numbers what it reads).
 */
export function tsMorphAnchorFor(tsconfig: string): string {
  return adopterTsMorphAt(tsconfig) === undefined ? WORKING_DIRECTORY : tsconfig
}

/**
 * The adopter's ts-morph for the project of `anchor`, as every reader resolves it (bug 0734's one
 * resolver): the one the project resolves; the working directory's where it resolves none, as
 * {@link tsMorphAnchorFor} makes its ts-morph project with, so the views and a project the caller holds
 * answer in one numbering. A rule file whose own ts-morph numbers a value otherwise is refused when
 * the value crosses (`native-numberings.ts`, bug 0736).
 */
export function adopterFor(anchor: string): AdopterTsMorph | undefined {
  return adopterTsMorphAt(anchor) ?? adopterTsMorphAt(WORKING_DIRECTORY)
}

// ─── Whose constants the answers are compared with: the rule file's (bug 0736) ─────────────────────

/**
 * Where the rule file the command line loads or runs now is kept: on `globalThis`, so every copy of
 * eess-ts in one realm reads it. A package manager that installs peers strictly makes two copies of
 * eess-ts for two ts-morph versions, and the copy whose command line runs is then not the copy the
 * rule file imports.
 */
const RULE_FILE = Symbol.for('@nielspeter/eess-ts/rule-file')

/** What {@link RULE_FILE} holds: one object for the realm, read once by each copy, so asking it is a member read. */
interface Running {
  file: string | undefined
}
const isRunning = (v: unknown): v is Running =>
  isRecord(v) && (typeof v['file'] === 'string' || v['file'] === undefined)
const running = ((): Running => {
  const kept: unknown = Reflect.get(globalThis, RULE_FILE)
  if (isRunning(kept)) return kept
  const made: Running = { file: undefined }
  Reflect.set(globalThis, RULE_FILE, made)
  return made
})()

/** The rule file the command line loads or runs now; `undefined` for a rule run any other way. */
export function ruleFileNow(): string | undefined {
  return running.file
}

/**
 * Say the command line loads or runs `file` from now on, until the function this returns is called:
 * by its real path, which Node resolves what the file imports from.
 */
export function enterRuleFile(file: string): () => void {
  const outer = ruleFileNow()
  let real = resolve(file)
  try {
    real = realpathSync(real)
  } catch (error) {
    void error // deliberate: a file that is not there is refused by its import, which names it
  }
  running.file = real
  return () => {
    running.file = outer
  }
}

/** `run`, which runs rules of `file`: {@link enterRuleFile} for as long as it runs. */
export function inRuleFile<T>(file: string, run: () => T): T {
  const leave = enterRuleFile(file)
  try {
    return run()
  } finally {
    leave()
  }
}

/**
 * The anchor of the ts-morph whose constants a rule compares eess-ts's numbers with, as far as
 * eess-ts can see it: the rule file's, where the command line runs one; the working directory's for
 * a rule run any other way, and for a rule file that resolves no ts-morph. It numbers what names no
 * project (a matcher's kinds outside a rule), and is the first ts-morph to read a project the caller
 * built by hand with, which is checked before it is read.
 */
export function readerAnchor(): string {
  const file = ruleFileNow()
  if (file !== read.file) read = { file, anchor: anchorOfReader(file) }
  return read.anchor
}
const anchorOfReader = (file: string | undefined): string =>
  file === undefined ? WORKING_DIRECTORY : tsMorphAnchorFor(file)
let read: { file: string | undefined; anchor: string } = {
  file: undefined,
  anchor: WORKING_DIRECTORY,
}

/** The anchor (tsconfig) each ts-morph project eess-ts made was made from, by the ts-morph it resolves. */
const tsMorphProjectAnchors = new WeakMap<object, string>()

/** Record that eess-ts made `project` with the ts-morph `anchor` resolves ({@link adopterTsMorph}). */
export function madeByTsMorphAt(project: object, anchor: string): void {
  tsMorphProjectAnchors.set(project, anchor)
}

/**
 * The anchor of the ts-morph that made `v` (a ts-morph project, or a node or file of one): the
 * tsconfig eess-ts made its project from (`_project`, finding 4923), so its kinds and its program are
 * read with that ts-morph's TypeScript; {@link readerAnchor} for a project the caller built by hand,
 * whose ts-morph eess-ts cannot see: what is read with it is checked against the project's own
 * numbers first (bug 0736).
 */
export function tsMorphAnchorOf(v: unknown): string {
  const madeFrom = (o: unknown): string | undefined =>
    typeof o === 'object' && o !== null ? tsMorphProjectAnchors.get(o) : undefined
  const getProject = member(v, 'getProject')
  return (
    madeFrom(v) ??
    madeFrom(typeof getProject === 'function' ? Reflect.apply(getProject, v, []) : undefined) ??
    readerAnchor()
  )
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
      `the ts-morph at ${dir} resolves no \`@ts-morph/common\`, whose TypeScript numbers its kinds and flags. Fix: reinstall ts-morph`,
    )
  }
}

/**
 * The major and minor version of the TypeScript the ts-morph in `dir` carries, as its
 * `@ts-morph/common` was built with it (its manifest's `typescript`), read without loading anything;
 * `undefined` where the manifest does not say, and that TypeScript is then loaded to be compared.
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
 * program it reads; the project's own `typescript` (of `anchor`) where no ts-morph resolves.
 */
export function tsMorphTypescript(anchor: string = WORKING_DIRECTORY): LoadedTypescript {
  return adopterTsMorphAt(anchor)?.typescript() ?? typescriptFor(anchor)
}

/**
 * The TypeScript whose numbers the adopter's ts-morph (resolved from `anchor`) writes an enum with,
 * for a value `producer` wrote: `producer` itself where the ts-morph carries the same major and minor
 * version (its TypeScript is then not loaded; the premise is that TypeScript renumbers an enum only
 * in a minor or major release), else that ts-morph's own TypeScript; `undefined` where no ts-morph
 * resolves, and the producer's numbers stand (bug 0734, ADR-025 clause 6).
 */
function numberingFor(anchor: string, producer: Ts): Ts | undefined {
  const theirs = adopterFor(anchor)
  return theirs === undefined ? undefined : carriedBy(theirs, producer)
}

/** The TypeScript `theirs` carries, for a value `producer` wrote: `producer` where it is of the same version. */
export function carriedBy(theirs: AdopterTsMorph, producer: Ts): Ts {
  if (theirs.carried !== undefined && theirs.carried === member(producer, 'versionMajorMinor'))
    return producer
  return theirs.typescript().ts
}

/** An enum of a TypeScript module by its name, as a list of its names and numbers (no reverse entries). */
export function enumOf(ts: unknown, name: string): readonly (readonly [string, number])[] {
  const e = member(ts, name)
  return isRecord(e)
    ? Object.entries(e).flatMap(([k, v]): (readonly [string, number])[] =>
        typeof v === 'number' ? [[k, v]] : [],
      )
    : []
}

/** An enum of kinds (`SyntaxKind`) as the table it is at run time: each name's number, each number's name. */
function kindTable(kinds: unknown): Record<string, number | string | undefined> {
  return isRecord(kinds)
    ? Object.fromEntries(
        Object.entries(kinds).filter(
          (e): e is [string, number | string] =>
            typeof e[1] === 'number' || typeof e[1] === 'string',
        ),
      )
    : {}
}

/**
 * The `SyntaxKind` and version of the `typescript` the project of `anchor` resolves, read from any
 * package that has them (a `typescript` without the checker's API may still number its kinds); eess-ts's
 * own where the project resolves none. `kinds` is `undefined` where the project's has no `SyntaxKind`
 * (TypeScript 7's package exports only its version).
 */
function projectNumbers(anchor: string): { kinds: unknown; minor: unknown; dir: string } {
  const theirs = resolvedFrom(anchor)
  if (theirs === undefined) {
    const own = ownTypescript()
    return { kinds: own.ts.SyntaxKind, minor: own.ts.versionMajorMinor, dir: own.dir }
  }
  const required: unknown = createRequire(theirs.entry)(theirs.entry)
  const kinds = member(required, 'SyntaxKind')
  return {
    kinds: isRecord(kinds) ? kinds : undefined,
    minor: member(required, 'versionMajorMinor'),
    dir: theirs.dir,
  }
}

/**
 * The kind numbers `getKind()` answers for views of the project of `anchor` (its tsconfig): the
 * numbering of the TypeScript the adopter's ts-morph carries, where one resolves from there (ADR-025
 * clause 6: "the `SyntaxKind` number the adopter imports"), read from the project's `typescript` where
 * that is the same version and has a `SyntaxKind` (the ts-morph's TypeScript is then not loaded), else
 * from the ts-morph's own; where no ts-morph resolves, the project's `typescript`'s own, else eess-ts's
 * own where the project resolves none, and refused by name where the project's numbers no kinds
 * (bug 0734, the audit's E1: never another TypeScript's numbers in silence). Kept per anchor's folder.
 */
const kindTables = new Map<string, Record<string, number | string | undefined>>()
export function kindsAt(anchor: string): Record<string, number | string | undefined> {
  const at = dirname(anchor)
  let table = kindTables.get(at)
  if (table === undefined) {
    const theirs = adopterFor(anchor)
    const project = projectNumbers(anchor)
    if (theirs === undefined) {
      if (project.kinds === undefined)
        throw new TypescriptUnreadable(
          `the \`typescript\` at ${project.dir} numbers no kinds (it has no \`SyntaxKind\`), and no ts-morph resolves from ${at} or the working directory to number them. Fix: add \`ts-morph\` to the project's devDependencies (its TypeScript then numbers the kinds), or use a \`typescript\` with TypeScript's JavaScript API`,
        )
      table = kindTable(project.kinds)
    } else
      table =
        project.kinds !== undefined &&
        theirs.carried !== undefined &&
        theirs.carried === project.minor
          ? kindTable(project.kinds)
          : kindTable(theirs.typescript().ts.SyntaxKind)
    kindTables.set(at, table)
  }
  return table
}

/**
 * The kind numbers of a caller's own ts-morph nodes (a project it built by hand, or one `_project`
 * made): those of the TypeScript its ts-morph carries, which numbered them.
 */
const tsMorphKindTables = new Map<string, Record<string, number | string | undefined>>()
export function tsMorphKinds(
  anchor: string = WORKING_DIRECTORY,
): Record<string, number | string | undefined> {
  const at = dirname(anchor)
  let table = tsMorphKindTables.get(at)
  if (table === undefined) {
    table = kindTable(tsMorphTypescript(anchor).ts.SyntaxKind)
    tsMorphKindTables.set(at, table)
  }
  return table
}

/** TypeScript's scan of comment ranges, for the view: eess-ts's own, since the scan is the same in every version. */
export function scanningTypescript(): Ts {
  return ownTypescript().ts
}

/** A comment's kind, numbered by eess-ts's own TypeScript (its scanner), as the view of `anchor` numbers kinds. */
export function commentKind(kind: number, anchor: string): number {
  const own = ownTypescript().ts
  const name = enumOf(own, 'SyntaxKind').find(
    ([k, v]) => v === kind && !/^(First|Last)/.test(k),
  )?.[0]
  const numbered = name === undefined ? undefined : kindsAt(anchor)[name]
  if (typeof numbered !== 'number')
    throw new TypescriptUnreadable(
      `a comment's kind (${name ?? String(kind)}) has no number in the TypeScript the view numbers kinds by`,
    )
  return numbered
}

// ─── Flags and options ───────────────────────────────────────────────────────────────────────────

/** What a translation refuses with: the caller's named error. */
export type Refuse = (why: string) => never

/** Who wrote a value: the checker's TypeScript, and the anchor the adopter's ts-morph resolves from. */
export interface Producer {
  readonly ts: Ts
  readonly anchor: string
}

/** Whether `a` and `b` number every name of the enum `name` alike, kept per pair: no translation then. */
const sameNumbers = new WeakMap<object, WeakMap<object, Map<string, boolean>>>()
export function numberedAlike(a: Ts, b: Ts, name: string): boolean {
  let byB = sameNumbers.get(a)
  if (byB === undefined) sameNumbers.set(a, (byB = new WeakMap<object, Map<string, boolean>>()))
  let byName = byB.get(b)
  if (byName === undefined) byB.set(b, (byName = new Map<string, boolean>()))
  let alike = byName.get(name)
  if (alike === undefined) {
    const theirs = new Map(enumOf(b, name))
    const ours = enumOf(a, name)
    alike = ours.length === theirs.size && ours.every(([k, v]) => theirs.get(k) === v)
    byName.set(name, alike)
  }
  return alike
}

/**
 * Whether `v` is one bit (a flag of its own, not a combination). The sign bit (TypeScript 6's
 * `TypeFlags.Reserved3`, `-2147483648`) is not counted as one, so a value holding it is refused as an
 * unnamed bit: fail-closed.
 */
const oneBit = (v: number): boolean => v > 0 && (v & (v - 1)) === 0

/**
 * A translation's way: the TypeScript a value is written in (`from`), the one it is rewritten in
 * (`to`), and which of the two is the checker's (the other is the adopter's ts-morph's).
 */
interface Way {
  readonly from: Ts
  readonly to: Ts
  readonly checker: Ts
}

/** How a refusal names one TypeScript of a translation: its version and whose it is. */
function whose(way: Way, ts: Ts): string {
  return `TypeScript ${ts.version} (${ts === way.checker ? "the project's checker" : 'your ts-morph'})`
}

/** What compares a value of the enum `name` by name, whatever numbers it. */
export function namedCheck(name: string): string {
  if (name === 'TypeFlags' || name === 'ObjectFlags')
    return "the type's named checks (`type.isUnion()`, `type.isString()`, `type.isClass()`, …)"
  if (name === 'SymbolFlags') return "the symbol's named checks (`symbol.isAlias()`, …)"
  return name === 'SyntaxKind' ? "a node's `getKindName()`" : 'a named check'
}

/** The remedy of a refused translation of the enum `name`. */
function remedy(name: string, way: Way): string {
  const morph = way.from === way.checker ? way.to : way.from
  return ` Fix: compare by name with ${namedCheck(name)}, which never depend on numbering; or install a ts-morph whose TypeScript numbers ${name} as TypeScript ${way.checker.version} does (yours carries ${morph.version}).`
}

/**
 * A flags value (`TypeFlags`, `ObjectFlags`, `SymbolFlags`, `TypeFormatFlags`) written in the
 * numbering of `way.from`, rewritten in that of `way.to`, each set bit by its names. Refused by name,
 * never dropped or guessed, where the value holds: a bit with no name in `from`; a bit none of whose
 * names `to` has as one bit; a bit whose names (aliases) land on different bits in `to`; or a bit of
 * `to` that two bits of `from` land on (the answer could not tell them apart). A bit the value does
 * not hold is never refused.
 */
function flagsBetween(way: Way, name: string, value: number, refuse: Refuse): number {
  const { from, to } = way
  const byBit = new Map<number, string[]>()
  for (const [k, v] of enumOf(from, name)) if (oneBit(v)) byBit.set(v, [...(byBit.get(v) ?? []), k])
  const theirs = new Map(enumOf(to, name))
  const sources = new Map<number, Set<number>>()
  const target = new Map<number, number>()
  const split = new Set<number>()
  for (const [bit, names] of byBit) {
    const landed = new Set(
      names.map((n) => theirs.get(n)).filter((v): v is number => v !== undefined && oneBit(v)),
    )
    if (landed.size > 1) split.add(bit)
    const [only] = landed
    if (only === undefined || landed.size > 1) continue
    target.set(bit, only)
    sources.set(only, new Set([...(sources.get(only) ?? []), bit]))
  }
  let out = 0
  let covered = 0
  for (const [bit, names] of byBit) {
    if ((value & bit) === 0) continue
    covered |= bit
    const flag = `${name}.${names.join('/')}`
    if (split.has(bit))
      refuse(
        `${flag} name one bit in ${whose(way, from)} and different bits in ${whose(way, to)}.` +
          remedy(name, way),
      )
    const there = target.get(bit)
    if (there === undefined)
      refuse(
        `${flag} of ${whose(way, from)} has no counterpart in ${whose(way, to)}.` +
          remedy(name, way),
      )
    if ((sources.get(there)?.size ?? 0) > 1)
      refuse(
        `${flag} of ${whose(way, from)} shares its bit in ${whose(way, to)} with another flag, so the answer could not tell them apart.` +
          remedy(name, way),
      )
    out |= there
  }
  if ((value & ~covered) !== 0)
    refuse(
      `a ${name} value of ${whose(way, from)} holds a bit (${String(value & ~covered)}) that has no name there.` +
        remedy(name, way),
    )
  return out
}

/**
 * The TypeScript whose numbers the adopter's ts-morph writes with, for `p` ({@link numberingFor});
 * one that cannot be read is refused by name, so a caught failure is still counted (ADR-021's
 * refusals), never a silent answer.
 */
export function numberingOf(p: Producer, refuse: Refuse): Ts | undefined {
  try {
    return numberingFor(p.anchor, p.ts)
  } catch (error) {
    return refuse(
      `the TypeScript your ts-morph numbers enums by cannot be read (${error instanceof Error ? error.message : String(error)}), so this value cannot be written in its numbering.`,
    )
  }
}

/**
 * A flags value the checker answers (`TypeFlags` of `getFlags()`, `ObjectFlags`, `SymbolFlags`) in
 * the numbering of the adopter's ts-morph (bug 0734, ADR-025 clause 6): as 1.0.2 answered it, whose
 * checker was ts-morph's own TypeScript. Unchanged where no ts-morph resolves (the project's numbering
 * stands), where it carries the checker's version, or where the two TypeScripts number the enum
 * alike (one comparison per pair).
 */
export function flagsOut(p: Producer, name: string, value: number, refuse: Refuse): number {
  const theirs = numberingOf(p, refuse)
  if (theirs === undefined || theirs === p.ts || numberedAlike(p.ts, theirs, name)) return value
  return flagsBetween({ from: p.ts, to: theirs, checker: p.ts }, name, value, refuse)
}

/** A flags value the adopter passes in (`TypeFormatFlags`, `SymbolFlags`), rewritten in the checker's numbering. */
export function flagsIn(p: Producer, name: string, value: number, refuse: Refuse): number {
  const theirs = numberingOf(p, refuse)
  if (theirs === undefined || theirs === p.ts || numberedAlike(p.ts, theirs, name)) return value
  return flagsBetween({ from: theirs, to: p.ts, checker: p.ts }, name, value, refuse)
}

/** The compiler options whose values TypeScript numbers (`target`, `module`, …), by its option table. */
export function enumOptions(ts: Ts): Map<string, Map<string, number>> {
  const out = new Map<string, Map<string, number>>()
  const declarations = member(ts, 'optionDeclarations')
  if (!Array.isArray(declarations)) return out
  for (const d of declarations) {
    const name = member(d, 'name')
    const type = member(d, 'type')
    if (typeof name === 'string' && type instanceof Map) {
      const values = new Map<string, number>()
      for (const [k, v] of type)
        if (typeof k === 'string' && typeof v === 'number') values.set(k, v)
      out.set(name, values)
    }
  }
  return out
}

/**
 * A program's compiler options in the numbering of the adopter's ts-morph (bug 0734): each option
 * TypeScript numbers (`target`, `module`, `moduleResolution`, `jsx`, …) rewritten by the value's name
 * in TypeScript's option table. A value with no counterpart is refused by name when that option is
 * read, and only then: the other options stay readable. Unchanged where no ts-morph resolves, or where
 * it carries the checker's version.
 */
export function optionsOut<T extends object>(p: Producer, options: T, refuse: Refuse): T {
  const theirs = numberingOf(p, refuse)
  if (theirs === undefined || theirs === p.ts) return options
  const ours = enumOptions(p.ts)
  const there = enumOptions(theirs)
  const out: Record<string, unknown> = Object.fromEntries(Object.entries(options))
  for (const [key, values] of ours) {
    const value = out[key]
    if (typeof value !== 'number') continue
    // Every name of the value (`es6`/`es2015`, `node`/`node10`): the first the other TypeScript knows.
    const names = [...values].filter(([, v]) => v === value).map(([k]) => k)
    const named = names[0]
    const translated = names
      .map((n) => there.get(key)?.get(n))
      .find((v): v is number => v !== undefined)
    if (translated !== undefined) {
      out[key] = translated
      continue
    }
    const why =
      `the option ${key} (${names.join('/') || String(value)}) of TypeScript ${p.ts.version} (the project's checker) has no counterpart in TypeScript ${theirs.version} (your ts-morph).` +
      ` Fix: compare the option by its name in the tsconfig, or install a ts-morph whose TypeScript knows ${named ?? 'it'}.`
    Object.defineProperty(out, key, { enumerable: true, get: () => refuse(why) })
  }
  return answerAs(options, out)
}

/** `out` as the type of `options`, which it copies with translated values (ADR-005: an overload, no cast). */
function answerAs<T>(options: T, out: object): T
function answerAs(options: unknown, out: object): unknown {
  void options
  return out
}
