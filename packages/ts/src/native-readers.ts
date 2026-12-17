/**
 * Whose constants a rule compares eess-ts's numbers with (bug 0736). eess-ts writes every number in the
 * numbering of the ts-morph the rule's project resolves (`native-typescript.ts`, bug 0734); the rule
 * compares it with the enums of a ts-morph its own code imports, which can be another. Two things can
 * be known of that one:
 *
 * - the rule files, where eess-ts's own command line runs them, and so the ts-morph each resolves;
 * - which ts-morphs this thread has loaded. A rule can only compare with the constants of a
 *   ts-morph that was loaded, so a value every loaded one numbers as the answer does cannot be compared
 *   wrong. ts-morph is CommonJS, and Node keeps a CommonJS module in `require.cache` when `import` loads
 *   it too. Node does not document that (its ESM chapter says `require.cache` is not used by `import`),
 *   so `tests/cli/ts-morph-loaded.test.ts` pins it, for each way a rule is commonly run.
 *
 * Where no ts-morph is loaded there are no constants to compare with, and nothing is compared. What the
 * cache cannot show is a constant a bundler wrote into the rule's own file.
 */
import { createRequire } from 'node:module'
import { realpathSync } from 'node:fs'
import { basename, dirname, resolve } from 'node:path'
import { isRecord } from '@nielspeter/eess/internal'
import {
  adopterTsMorphAt,
  anchorIn,
  commonOf,
  manifestOf,
  resolvedTsMorphs,
  tsMorphIn,
  WORKING_DIRECTORY,
  type AdopterTsMorph,
} from './native-typescript.js'
import { callMethod, member } from './native-read.js'

// ─── What every copy of eess-ts in the realm shares ──────────────────────────────────────────────

/**
 * Where the realm's facts are kept: on `globalThis`, as the kernel's registered texts are (ADR-024), so
 * every copy of eess-ts reads them. A package manager that keeps peers apart installs eess-ts once for
 * each ts-morph version, and the copy whose command line runs is then not the copy the rule file imports.
 */
const REALM = Symbol.for('@nielspeter/eess-ts/readers')
/** The shape of the shared object. A change to it is a break. */
const SHAPE_VERSION = 1

interface Realm {
  readonly version: typeof SHAPE_VERSION
  /** The rule file the command line loads or runs now, by its real path. */
  file: string | undefined
  /** Every rule file of the command line's run, by its real path, known before the first is loaded. */
  files: readonly string[]
  /** The modules of a ts-morph that no rule imports, as far as eess-ts loaded them ({@link loadingAside}), by their file. */
  readonly own: Set<string>
}

function isRealm(v: unknown): v is Realm {
  return (
    isRecord(v) &&
    v['version'] === SHAPE_VERSION &&
    (v['file'] === undefined || typeof v['file'] === 'string') &&
    Array.isArray(v['files']) &&
    v['own'] instanceof Set
  )
}

/**
 * The realm's facts, read once by each copy. An object of another shape is another version's and is
 * left as it is: this copy then keeps its own, so it does not know a rule file that version's command
 * line runs, and compares with the loaded ts-morphs, which needs no one's word.
 */
const realm = ((): Realm => {
  const kept: unknown = Reflect.get(globalThis, REALM)
  if (isRealm(kept)) return kept
  const made: Realm = { version: SHAPE_VERSION, file: undefined, files: [], own: new Set() }
  if (kept === undefined) Reflect.set(globalThis, REALM, made)
  return made
})()

/** The rule file the command line loads or runs now; `undefined` for a rule run any other way. */
export function ruleFileNow(): string | undefined {
  return realm.file
}

/** `file` by its real path, which is where Node resolves what it imports from. */
function realOf(file: string): string {
  const named = resolve(file)
  try {
    return realpathSync(named)
  } catch (error) {
    void error // deliberate: a file that is not there is refused by its import, which names it
    return named
  }
}

/**
 * `run`, a run of the command line over the rule files `files`: named before the first is loaded, so
 * which ts-morphs belong to them does not depend on their order.
 */
export async function inRunOf<T>(files: readonly string[], run: () => Promise<T>): Promise<T> {
  const outer = realm.files
  realm.files = files.map(realOf)
  try {
    return await run()
  } finally {
    realm.files = outer
  }
}

/**
 * Say the command line loads or runs `file` from now on, until the function this returns is called: by
 * its real path, which Node resolves what the file imports from. Calls nest (a file that runs inside
 * another's, ended first); two that overlap, each ended while the other still runs, leave the wrong
 * file named. The command line loads its files one after another.
 */
export function enterRuleFile(file: string): () => void {
  const outer = realm.file
  realm.file = realOf(file)
  return () => {
    realm.file = outer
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

// ─── The ts-morphs this thread has loaded ────────────────────────────────────────────────────────

/** The modules this thread has loaded, by their files. A worker thread has its own. */
const modules = createRequire(import.meta.url).cache

/** The folder of the package a built entry (`<folder>/dist/<file>`) is of. */
const folderOf = (entry: string): string => dirname(dirname(entry))

/**
 * The entry modules of the loaded `ts-morph`s, or `@ts-morph/common`s, by their files: known by the
 * package's manifest, not by what its folder is called. `files` are the modules looked through.
 */
const ENTRY = { 'ts-morph': 'ts-morph.js', '@ts-morph/common': 'ts-morph-common.js' } as const
function loadedEntries(name: keyof typeof ENTRY, files = Object.keys(modules)): string[] {
  return files.filter(
    (file) =>
      file.endsWith(ENTRY[name]) && basename(file) === ENTRY[name] && packageAt(file) === name,
  )
}

/** The name of the package `entry` is of, read once. */
const packages = new Map<string, unknown>()
function packageAt(entry: string): unknown {
  if (!packages.has(entry)) packages.set(entry, manifestOf(folderOf(entry)).name)
  return packages.get(entry)
}

let loaded: readonly AdopterTsMorph[] = []
/** The entries of the last pass over the cache, eess-ts's own among them. */
let entries: Readonly<Record<keyof typeof ENTRY, readonly string[]>> = {
  'ts-morph': [],
  '@ts-morph/common': [],
}
let fresh = false

/** Read the loaded ts-morphs again when next asked: at each call back, which may have loaded another. */
export function loadedMayChange(): void {
  fresh = false
}

/**
 * The ts-morphs the caller's code has loaded in this thread, the same list while they are the same; not
 * one that only eess-ts loaded. Read once a call back, and once a synchronous run outside any: reading
 * the cache costs a pass over its files.
 */
function loadedByCaller(): readonly AdopterTsMorph[] {
  if (fresh) return loaded
  fresh = true
  queueMicrotask(loadedMayChange)
  const files = Object.keys(modules)
  entries = {
    'ts-morph': loadedEntries('ts-morph', files),
    '@ts-morph/common': loadedEntries('@ts-morph/common', files),
  }
  const callers = (name: keyof typeof ENTRY): string[] =>
    entries[name].filter((file) => !realm.own.has(file)).map(folderOf)
  const morphs = callers('ts-morph')
  // `@ts-morph/common` holds the enums, and a rule may import it directly: one no loaded ts-morph brought.
  const brought = new Set(morphs.map(commonOf))
  const commons = callers('@ts-morph/common').filter((dir) => !brought.has(dir))
  const now = [...morphs, ...commons].map(tsMorphIn)
  if (now.length !== loaded.length || now.some((m, i) => m !== loaded[i])) loaded = now
  return loaded
}

// ─── The reader ──────────────────────────────────────────────────────────────────────────────────

/** The last answer under the command line, and what it was made of. */
let ofRun:
  | {
      file: string
      files: readonly string[]
      loaded: readonly AdopterTsMorph[]
      readers: readonly AdopterTsMorph[]
    }
  | undefined

/**
 * The ts-morphs a rule may compare eess-ts's numbers with, the same list while they are the same.
 *
 * Under the command line, the rule file's, with each loaded one that no rule file of the run resolves:
 * an import brought that one (a shared condition, a preset, a tool), and it may be the one a rule
 * compares with. One that another rule file resolves is that file's, and not counted. For a rule run any
 * other way, and a rule file that resolves none, every one the caller's code has loaded.
 */
export function readers(): readonly AdopterTsMorph[] {
  const all = loadedByCaller()
  const { file, files } = realm
  if (file === undefined) return all
  if (ofRun === undefined || ofRun.file !== file || ofRun.files !== files || ofRun.loaded !== all) {
    const its = adopterTsMorphAt(file)
    const known = new Set(files.map(adopterTsMorphAt))
    const now = its === undefined ? all : [its, ...all.filter((m) => m !== its && !known.has(m))]
    ofRun = { file, files, loaded: all, readers: now }
  }
  return ofRun.readers
}

/** A loaded ts-morph, and what it exports: the classes a rule that imports it holds. */
interface LoadedTsMorph {
  readonly morph: AdopterTsMorph
  readonly exports: object
}
interface ClassesLoaded {
  readonly seen: readonly LoadedTsMorph[]
  /** The `@ts-morph/common`s no loaded ts-morph brought: a bundler inlined the one that did, it was taken out of the cache, or the caller imports `@ts-morph/common` by itself. */
  readonly unseen: readonly AdopterTsMorph[]
}
/** The last answer, and the readers it was made of; `undefined` when it must be made again. */
let held: { readers: readonly AdopterTsMorph[]; classes: ClassesLoaded } | undefined

/**
 * The ts-morphs whose classes a rule may hold (bug 0748): each reader ({@link readers}) this thread has
 * loaded. Two copies of one version are two here, since their classes are two, while their numbers are
 * one. Where the rule's own code loaded none, the one eess-ts loaded for it (`project()._project`), whose
 * nodes it may hold.
 *
 * With none loaded the answer stands until the next call back's pass over the cache ({@link readers})
 * finds one, since a pass over a large process's modules is too slow for every question. In between only
 * the ts-morphs eess-ts has resolved are looked up by name ({@link resolvedTsMorphs}), so one that a
 * condition loads itself, between two questions, is found where the project, the rule file or the working
 * directory resolves it.
 */
export function classesLoaded(): ClassesLoaded {
  let of = readers()
  if (held !== undefined && held.readers === of) {
    const late = (): boolean => resolvedTsMorphs().some((m) => modules[m.entry] !== undefined)
    if (held.classes.seen.length > 0 || !late()) return held.classes
    loadedMayChange()
    of = readers()
  }
  const every = entries['ts-morph'].flatMap((file): LoadedTsMorph[] => {
    const exports: unknown = modules[file]?.exports
    return typeof exports === 'object' && exports !== null
      ? [{ morph: tsMorphIn(folderOf(file)), exports }]
      : []
  })
  const commons = new Set(entries['@ts-morph/common'].map((file) => tsMorphIn(folderOf(file))))
  const its = every.filter((e) => of.includes(e.morph))
  const classes = {
    seen: its.length > 0 ? its : every,
    unseen: of.filter((m) => commons.has(m)),
  }
  held = { readers: of, classes }
  return classes
}

/** The anchor that numbers what names no project (a matcher's kinds outside a rule): the first reader's; the working directory's where there is none. */
export function readerAnchor(): string {
  const [first] = readers()
  return first === undefined ? WORKING_DIRECTORY : anchorIn(first)
}

/**
 * What is loaded from now until the function this returns is called is loaded for no rule: a ts-morph
 * among it is not one whose constants a rule has imported.
 */
export function loadingAside(): () => void {
  const before = new Set(Object.keys(modules))
  return () => {
    for (const file of Object.keys(modules)) if (!before.has(file)) realm.own.add(file)
    held = undefined
    loadedMayChange()
  }
}

/**
 * The adopter's own ts-morph module, loaded only for a caller who asks for a ts-morph project
 * (`project()`'s `_project`, or an element of a file the engine builds no view of, finding 4923), as
 * `anchor` resolves it; `undefined` where none does. eess-ts never loads it otherwise. What it loads
 * here is marked as eess-ts's own: no rule has imported its constants.
 */
export function adopterTsMorph(anchor: string): unknown {
  const found = adopterTsMorphAt(anchor)
  if (found === undefined) return undefined
  const loadedAside = loadingAside()
  const module: unknown = createRequire(anchorIn(found))('ts-morph')
  loadedAside()
  return module
}

/**
 * The anchor of the ts-morph that made `v` (a ts-morph project, or a node or file of one), so its kinds
 * and its program are read with that ts-morph's TypeScript: the loaded ts-morph whose `Project` it is;
 * {@link readerAnchor} where none is (a ts-morph taken out of the cache, or of another realm), and what
 * is read with it is then checked against the project's own numbers first (`programApart`).
 */
export function tsMorphAnchorOf(v: unknown): string {
  const project: unknown =
    typeof member(v, 'getProject') === 'function' ? callMethod(v, 'getProject') : v
  if (typeof project !== 'object' || project === null) return readerAnchor()
  let anchor = makers.get(project)
  if (anchor === undefined) {
    const maker = loadedEntries('ts-morph').find((file) => {
      const Made = member(modules[file]?.exports, 'Project')
      return typeof Made === 'function' && project instanceof Made
    })
    if (maker === undefined) return readerAnchor()
    anchor = anchorIn(tsMorphIn(folderOf(maker)))
    makers.set(project, anchor)
  }
  return anchor
}
const makers = new WeakMap<object, string>()
