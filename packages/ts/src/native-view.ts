/**
 * The ts-morph-shaped view a hand-written function receives when the native engine judges its rule
 * (finding 4282, decision record 4340). The engine hands over each file it names once per handle:
 * ts-morph's `getDescendants()` walk rebuilt natively (kind, spans, parent, the node that walks it),
 * each node's role in its parent (`expression`, `arguments`, `name`, …) and each literal's cooked
 * text. A node here answers from that; what needs types (`getType()`, `getSymbol()`,
 * `getBaseClass()`, `getReturnType()`) is asked of TypeScript's own checker, built for the rule's
 * tsconfig on the first such read of a handle (`native-checker.ts`, decision 4344).
 *
 * What it does not answer it refuses by name ({@link EessViewError}): a method that needs the type
 * checker, an accessor asked of a kind whose roles the engine does not read, a method this view
 * does not have. Never a guess. A refusal declines the rule even when the adopter's function catches
 * it ({@link refusals}): a caught refusal must not become a verdict.
 *
 * The file data stays for the handle it was sent to. A node is one object per project, file and node
 * while the file's text is as it was read ({@link HandedFiles}), as ts-morph's is: a node a function
 * keeps is the node the next call, another function or another rule is handed (bug 1144).
 */
import type * as tsMorph from 'ts-morph'
import {
  commentKind,
  kindsAt,
  scanningTypescript,
  TypescriptUnreadable,
} from './native-typescript.js'
import { heldKindsApart, kindsApart } from './native-numberings.js'
import { loadedMayChange, readerAnchor, readers, tsMorphAnchorOf } from './native-readers.js'
import { CLASSES, KINDS, NODE, OBJECTS, PROPERTIES, PROTOS } from './ts-morph-shape.js'
import type { ts } from 'ts-morph'
import type { Checker, SymbolView, TypeView } from './native-checker.js'
import { isRecord, nativeAskRead, registerCacheReset } from '@nielspeter/eess/internal'
import { EESS_TS } from './native-asker.js'
import { descriptionOf, withoutStars, wordsOf, type Words } from './native-jsdoc.js'
import { callMethod } from './native-read.js'
import {
  argumentOutOfRange,
  CLASS_ASKED,
  guard,
  invalidOperation,
  linkTo,
  memberNamed,
  type MemberIs,
} from './native-guard.js'

/** A kind table (`native-typescript.ts`'s `kindsAt`): each name's number, each number's name. */
type KindTable = Record<string, number | string | undefined>

/**
 * A kind number's name in `table`, or the number where it names none: the first of its names, as ts-morph
 * says it, for TypeScript names `AbstractKeyword` `FirstContextualKeyword` too.
 */
const kindNamed = (table: KindTable, kind: number): string =>
  Object.keys(table).find((name) => table[name] === kind) ?? String(kind)

/**
 * The anchor the adopter's ts-morph is resolved from for views of a call's project (bug 0734): its
 * tsconfig (a workspace's first, in codepoint order); for a project built by hand, as its own nodes
 * are read (`tsMorphAnchorOf`); the reader's for none.
 */
function anchorOf(p: ProjectData): string {
  if (p === undefined || p === null) return readerAnchor()
  if ('held' in p) return tsMorphAnchorOf(heldProjectOf(p.held))
  if ('tsconfig' in p) return p.tsconfig
  return [...p.tsconfigs].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))[0] ?? readerAnchor()
}

// ─── A matcher's kinds: the numbers its rule's project's views answer (bug 0736) ──────────────────

/** The project of the call being answered now, and the record of views it is answered from; `undefined` outside any. */
let answering: { readonly project: ProjectData; readonly views: Views | undefined } | undefined

/** `run`, a call back over `project`: the kinds a matcher of eess-ts names in it are numbered as that project's views are. */
export function whileAnswering<T>(project: ProjectData, run: () => T, views?: Views): T {
  const outer = answering
  answering = { project, views }
  loadedMayChange()
  try {
    return run()
  } finally {
    answering = outer
  }
}

/**
 * The kinds `project`'s views are numbered by, for a matcher's: refused by name where the caller
 * built the project by hand and its own nodes are numbered otherwise. With it, the refusal of each
 * kind the rule's file numbers otherwise.
 */
function matcherKindsOf(project: ProjectData): {
  table: KindTable
  apart: ReadonlyMap<number, string> | undefined
} {
  const held =
    project !== undefined && project !== null && 'held' in project
      ? heldProjectOf(project.held)
      : undefined
  const why = held === undefined ? undefined : heldKindsApart(held)
  if (why !== undefined) throw new EessViewError(`a matcher's kinds: ${why}`)
  const anchor = anchorOf(project)
  return { table: kindsFor(anchor), apart: apartFor(anchor) }
}

/**
 * The numbers of the kinds `names` names, as a matcher of eess-ts answers them (`syntaxKinds`): those
 * the views of the call being answered answer, so the two are compared in one table; the reader's
 * outside any call.
 */
export function matcherNumbers(names: readonly string[]): number[] {
  const { table, apart } = matcherKindsOf(answering?.project)
  return names
    .map((name) => table[name])
    .filter((kind) => typeof kind === 'number')
    .map((kind) => agreed(apart, kind, "a matcher's kinds"))
}

/**
 * The names of the kinds `kinds` numbers, a hand-written matcher's for a rule over `project`: read by
 * the table that project's views answer by, and refused where the rule's file numbers one otherwise.
 * A value that names no kind is sent as it is, and the engine declines it.
 */
export function matcherNames(kinds: readonly unknown[], project: ProjectData): string[] {
  const { table, apart } = matcherKindsOf(project)
  const names = new Map<unknown, string>()
  for (const [name, kind] of Object.entries(table))
    if (typeof kind === 'number' && !/^(First|Last)/.test(name) && !names.has(kind))
      names.set(kind, name)
  return kinds.map((k) =>
    typeof k === 'number'
      ? (names.get(agreed(apart, k, "a matcher's kinds")) ?? String(k))
      : String(k),
  )
}

/** The kinds views anchored at `anchor` number otherwise than the rule's file, each with its refusal (bug 0736). */
function apartFor(anchor: string): ReadonlyMap<number, string> | undefined {
  try {
    return kindsApart(anchor)
  } catch (error) {
    if (error instanceof TypescriptUnreadable) throw new EessViewError(error.message)
    throw error
  }
}

/** `kind`, refused as `where` reads it if it is among `apart`. */
function agreed(
  apart: ReadonlyMap<number, string> | undefined,
  kind: number,
  where: string,
): number {
  const why = apart?.get(kind)
  if (why !== undefined) throw new EessViewError(`${where}: ${why}`)
  return kind
}

/** The kind numbers of views anchored at `anchor`; one that cannot be numbered is refused by name. */
function kindsFor(anchor: string): KindTable {
  try {
    return kindsAt(anchor)
  } catch (error) {
    if (error instanceof TypescriptUnreadable) throw new EessViewError(error.message)
    throw error
  }
}

/** How many refusals were thrown in this process: a call that made one is declined, caught or not. */
export let refusals = 0

export class EessViewError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options)
    this.name = 'EessViewError'
    refusals++
  }
}

interface FileData {
  path: string
  text: string
  /** The kinds the nodes are of, as any eess-ts of version 1 may read them; {@link exactKinds} where one is named otherwise there. */
  kinds: string[]
  /** `kinds` as TypeScript has them, sent where the engine named one otherwise for an older eess-ts (bug 1170). */
  exactKinds?: unknown
  k: number[]
  pos: number[]
  start: number[]
  end: number[]
  parent: number[]
  walk: number[]
  roles: string[]
  role: number[]
  covered: Record<string, string[]>
  lit: Record<string, string | null>
}

/**
 * Whether `v` is a file's view as the engine sends it (`eess-plan-1.schema.json`'s `eess-ts-file`):
 * its path and text, and its lists. The lists' members are the schema's, as the engine writes them,
 * and are not each read here: a view is read by index where it is used.
 */
function isFileData(v: unknown): v is FileData {
  if (!isRecord(v) || typeof v['path'] !== 'string' || typeof v['text'] !== 'string') return false
  const lists = ['kinds', 'k', 'pos', 'start', 'end', 'parent', 'walk', 'roles', 'role']
  return lists.every((k) => Array.isArray(v[k])) && isRecord(v['covered']) && isRecord(v['lit'])
}

/** The files of an engine's answer (`files`), each a view as it is sent; anything else is left out. */
export function filesOf(v: unknown): FileData[] {
  return Array.isArray(v) ? v.filter(isFileData) : []
}

/** The project a call names (`project`), read: what {@link ProjectData} allows, else `null`. */
export function projectDataOf(v: unknown): ProjectData {
  if (v === undefined) return undefined
  if (!isRecord(v)) return null
  const { tsconfig, tsconfigs, held } = v
  if (typeof tsconfig === 'string') return { tsconfig }
  if (Array.isArray(tsconfigs))
    return { tsconfigs: tsconfigs.filter((c): c is string => typeof c === 'string') }
  if (typeof held === 'number') return { held }
  return null
}

/**
 * A file's view as it is held: its numbers in typed arrays, a quarter to a half of what V8's arrays
 * of them hold (finding 4523), and the lists every view repeats (`roles`, `covered`) held once.
 */
interface HeldData {
  path: string
  text: string
  kinds: string[]
  k: Uint16Array
  pos: Uint32Array
  start: Uint32Array
  end: Uint32Array
  parent: Int32Array
  walk: Int32Array
  roles: string[]
  role: Uint8Array
  covered: Record<string, string[]>
  lit: Record<string, string | null>
}

/** The `roles` and `covered` of the views held, by their text: each held once. */
const sharedRoles = new Map<string, string[]>()
const sharedCovered = new Map<string, Record<string, string[]>>()
function once<T>(value: T, shared: Map<string, T>): T {
  const key = JSON.stringify(value)
  const held = shared.get(key)
  if (held !== undefined) return held
  shared.set(key, value)
  return value
}

/** Whether a view is already held (its numbers in typed arrays). */
function isHeld(data: FileData | HeldData): data is HeldData {
  return data.k instanceof Uint16Array
}

/**
 * Each file's view as it is held, by its path, while any record of views holds it (finding 4345):
 * a file sent to a handle for a rule's functions and asked again outside any rule
 * (`project().getSourceFiles()`), or sent to two handles, is held once where its text is the same.
 */
const heldByPath = new Map<string, WeakRef<HeldData>>()
function sharedHeld(data: FileData | HeldData): HeldData {
  const kept = heldByPath.get(data.path)?.deref()
  if (kept !== undefined && kept.text === data.text) return kept
  const made = isHeld(data) ? data : held(data)
  heldByPath.set(data.path, new WeakRef(made))
  return made
}

/** `data` as it is held: the same numbers and texts. */
function held(data: FileData): HeldData {
  return {
    path: data.path,
    text: data.text,
    kinds: Array.isArray(data.exactKinds) ? data.exactKinds.map(String) : data.kinds,
    k: Uint16Array.from(data.k),
    pos: Uint32Array.from(data.pos),
    start: Uint32Array.from(data.start),
    end: Uint32Array.from(data.end),
    parent: Int32Array.from(data.parent),
    walk: Int32Array.from(data.walk),
    roles: once(data.roles, sharedRoles),
    role: Uint8Array.from(data.role),
    covered: once(data.covered, sharedCovered),
    lit: data.lit,
  }
}

/** Methods that need TypeScript's language service or more of its checker than this view asks: refused by that reason. */
const CHECKER = new Set([
  'getLocals',
  'getLocal',
  'getDefinitions',
  'getDefinitionNodes',
  'getImplementations',
  'findReferences',
  'findReferencesAsNodes',
  'getDerivedClasses',
  'getLanguageService',
  'getTypeChecker',
  'getReferencingSourceFiles',
  'getReferencingNodesInOtherSourceFiles',
  'getExportSymbols',
])

/** The kinds ts-morph gives `getReturnType()`: its `ReturnTypedNode`s and a call. */
const RETURN_TYPED = new Set([
  'FunctionDeclaration',
  'FunctionExpression',
  'ArrowFunction',
  'MethodDeclaration',
  'MethodSignature',
  'Constructor',
  'GetAccessor',
  'SetAccessor',
  'CallSignature',
  'ConstructSignature',
  'IndexSignature',
  'FunctionType',
  'ConstructorType',
  'CallExpression',
])

/** The kinds ts-morph gives `isAbstract()` (its `AbstractableNode`s). */
const ABSTRACTABLE = new Set([
  'ClassDeclaration',
  'ClassExpression',
  'ConstructorType',
  'GetAccessor',
  'MethodDeclaration',
  'PropertyDeclaration',
  'SetAccessor',
])

/** What `isSupportedClassMember` keeps of a class's members. */
const CLASS_MEMBERS = new Set([
  'MethodDeclaration',
  'PropertyDeclaration',
  'GetAccessor',
  'SetAccessor',
  'Constructor',
  'ClassStaticBlockDeclaration',
])

/** The first node kind and the first JSDoc kind of a kind table. */
const nodeKindFirst = (t: KindTable): number => Number(t['FirstNode'])
const jsdocKindFirst = (t: KindTable): number => Number(t['FirstJSDocNode'])

/**
 * The kind numbers of a file's views: those of the adopter's ts-morph of the call's project. A kind that
 * crosses between the views and the caller, answered or passed in to be compared, is refused by name
 * where a ts-morph the rule may compare it with numbers it otherwise (bug 0736): compared on the first
 * kind that crosses, and again when those ts-morphs are others.
 */
class FileKinds {
  readonly table: KindTable
  private apart: ReadonlyMap<number, string> | undefined
  private comparedWith: ReturnType<typeof readers> | undefined
  constructor(
    private readonly anchor: string,
    private readonly path: string,
  ) {
    this.table = kindsFor(anchor)
  }
  /** `kind`, as `method()` of a view of the file answers or takes it. */
  crossed(kind: number, method: string): number {
    const now = readers()
    if (now !== this.comparedWith) {
      this.apart = apartFor(this.anchor)
      this.comparedWith = now
    }
    return this.apart === undefined
      ? kind
      : agreed(this.apart, kind, `${method}() on a node of ${this.path}`)
  }
}

/**
 * The files of one project as its rules' functions and its caller are handed them (bug 1144): each
 * file's view by its path, whichever handle was sent it and whichever record asked for it, so a node
 * is one object per project, file and node; and what `getSourceFiles()` handed for a file before its
 * view was asked. Another `project()` over the same files is another tree, as another ts-morph project
 * is. Kept as `project()` keeps its projects, until `resetProjectCache()`; a project built by hand's
 * while the caller holds it.
 */
class HandedFiles {
  readonly views = new Map<string, FileView>()
  readonly listed = new Map<string, Listed>()
}

/** A file `getSourceFiles()` handed out before its view was asked: the object handed, and how it is told its view. */
export interface Listed {
  readonly standIn: object
  /** Whether the object stands for `view` from now on: not where it stands for another already, or was listed of another read. */
  readonly standsFor: (root: NodeView, content: string | undefined) => boolean
}

let handedByProject = new Map<string, HandedFiles>()
let handedByHeld = new WeakMap<object, HandedFiles>()
registerCacheReset(() => {
  handedByProject = new Map<string, HandedFiles>()
  handedByHeld = new WeakMap<object, HandedFiles>()
})

/** The files of the project a call names, as they are handed; for a call that names none, or a project no longer held, new ones. */
function handedFilesOf(p: ProjectData): HandedFiles {
  if (p === undefined || p === null) return new HandedFiles()
  if ('held' in p) {
    const tsm = heldProjectOf(p.held)
    if (tsm === undefined) return new HandedFiles()
    const kept = handedByHeld.get(tsm) ?? new HandedFiles()
    handedByHeld.set(tsm, kept)
    return kept
  }
  const key = projectKey(p)
  const kept = handedByProject.get(key) ?? new HandedFiles()
  handedByProject.set(key, kept)
  return kept
}

/**
 * What one file's view hands, each one object for as long as the project keeps the file (bug 1144):
 * its nodes and their comments; and the record of views its nodes ask their project by.
 */
abstract class FileObjects {
  private readonly nodes: (NodeView | undefined)[]
  private readonly comments = new Map<string, CommentRangeView[]>()
  /**
   * What {@link node} hands for the file's `SourceFile` where a project's `getSourceFiles()` handed
   * the file out before its view was asked (finding 6149): the object that list holds, so a node's
   * `getSourceFile()` is the very object the list handed, as ts-morph's is.
   */
  private root: NodeView | undefined
  /** The project's files this is one of; none for a view made without a handle. */
  readonly among: HandedFiles | undefined
  private readContent: string | undefined
  /** The content of the read this view's text was last handed of. */
  get content(): string | undefined {
    return this.readContent
  }

  constructor(
    readonly data: HeldData,
    private handedBy: Views | undefined,
  ) {
    this.among = handedBy?.handed
    this.nodes = new Array<NodeView | undefined>(data.k.length)
  }

  protected abstract viewOf(i: number): NodeView
  protected abstract commentOf(range: ts.CommentRange): CommentRangeView

  /**
   * The record of views this file's nodes ask their project by: the call's being answered now, where
   * it is of this project and holds the file; else the one that handed the file last.
   */
  get owner(): Views | undefined {
    const now = answering?.views
    return now !== undefined && now.handed === this.among && now.holds(this.data)
      ? now
      : this.handedBy
  }

  /**
   * Handed by `views`, of the read whose content is `content`. A record outside any rule keeps the
   * file while that read does: its project is named for good, where a handle's is its last call's.
   */
  handOf(views: Views, content: string | undefined): void {
    if (this.handedBy?.outside !== true || views.outside || this.readContent !== content)
      this.handedBy = views
    this.readContent = content
    const listed = this.among?.listed.get(this.data.path)
    if (this.root === undefined && this.nodes[0] === undefined && listed !== undefined) {
      const { standIn } = listed
      // Bound first: a stand-in read before it stands for a view asks for one.
      if (listed.standsFor(this.made(0), content) && isNativeView(standIn)) this.root = standIn
    }
  }

  /** The view of node `i`: {@link root} for the `SourceFile` where it is set, else {@link made}'s. */
  node(i: number): NodeView {
    if (i === 0 && this.root !== undefined) return this.root
    return this.made(i)
  }

  /** The view's own object for node `i`, made on the first ask. */
  private made(i: number): NodeView {
    let v = this.nodes[i]
    if (v === undefined) {
      v = this.viewOf(i)
      this.nodes[i] = v
    }
    return v
  }

  /** The comments before or after node `i`, as ts-morph's node keeps them: `read` once. */
  commentsOf(
    side: 'leading' | 'trailing',
    i: number,
    read: () => readonly ts.CommentRange[],
  ): CommentRangeView[] {
    const key = `${side} ${String(i)}`
    let kept = this.comments.get(key)
    if (kept === undefined) {
      kept = read().map((r) => this.commentOf(r))
      this.comments.set(key, kept)
    }
    return [...kept]
  }
}

class FileView extends FileObjects {
  /** Each node's children, in walk order: those of `i` are `kidList[kidStart[i]..kidStart[i + 1]]`. */
  private kidStart: Int32Array | undefined
  private kidList: Int32Array | undefined
  private lineStarts: number[] | undefined
  private subtreeEnd: Int32Array | undefined
  private inJsDoc: Uint8Array | undefined
  readonly kindNumber: number[]
  /** The kind numbers of this file's views, and where one crosses to or from the caller. */
  readonly kinds: FileKinds
  /** The nodes by their span, `start` then `end`, then walk order: what {@link at} searches. */
  private bySpan: Int32Array | undefined

  constructor(data: FileData | HeldData, handedBy?: Views) {
    super(sharedHeld(data), handedBy)
    this.kinds = new FileKinds(anchorOf(handedBy?.project), data.path)
    this.kindNumber = this.data.kinds.map((name) => {
      const n = this.kinds.table[name]
      if (typeof n !== 'number')
        throw new EessViewError(`the view names a kind this TypeScript does not have: ${name}`)
      return n
    })
  }

  protected viewOf(i: number): NodeView {
    return viewOf(this, i)
  }

  protected commentOf(range: ts.CommentRange): CommentRangeView {
    return new CommentRangeView(this, range)
  }

  /** Node `i`'s kind number, as ts-morph's `getKind()` answers it. */
  kind(i: number): number {
    return this.kindNumber[this.data.k[i] ?? 0] ?? 0
  }

  /** Node `i`'s kind name, as ts-morph's `getKindName()` answers it. */
  kindName(i: number): string {
    return this.data.kinds[this.data.k[i] ?? 0] ?? ''
  }

  /** The children of node `i`, in walk order (indexed on the first ask). */
  children(i: number): number[] {
    if (this.kidStart === undefined || this.kidList === undefined) {
      const index = childIndex(this.data.walk, this.data.k.length)
      this.kidStart = index.start
      this.kidList = index.list
    }
    if (i < 0 || i >= this.data.k.length) return []
    return Array.from(this.kidList.subarray(this.kidStart[i] ?? 0, this.kidStart[i + 1] ?? 0))
  }

  /** One past the last node of `i`'s subtree, in walk order. */
  end(i: number): number {
    if (this.subtreeEnd === undefined) {
      const n = this.data.k.length
      const ends = new Int32Array(n).fill(n)
      const stack: number[] = []
      for (let j = 0; j < n; j++) {
        const p = this.data.walk[j] ?? -1
        while (stack.length > 0 && stack[stack.length - 1] !== p) ends[stack.pop() ?? 0] = j
        stack.push(j)
      }
      this.subtreeEnd = ends
    }
    return this.subtreeEnd[i] ?? i + 1
  }

  /** Whether the node lies in a JSDoc comment: TypeScript's `forEachChild` does not reach it. */
  jsDoc(i: number): boolean {
    if (this.inJsDoc === undefined) {
      const n = this.data.k.length
      const flags = new Uint8Array(n)
      for (let j = 0; j < n; j++) {
        const p = this.data.walk[j] ?? -1
        flags[j] = (p >= 0 && flags[p] === 1) || this.kindName(j).startsWith('JSDoc') ? 1 : 0
      }
      this.inJsDoc = flags
    }
    return this.inJsDoc[i] === 1
  }

  /** The 1-based line of the text position `at`. */
  line(at: number): number {
    if (this.lineStarts === undefined) {
      const starts = [0]
      const t = this.data.text
      for (let j = 0; j < t.length; j++) if (t.charCodeAt(j) === 10) starts.push(j + 1)
      this.lineStarts = starts
    }
    let lo = 0
    let hi = this.lineStarts.length - 1
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1
      if ((this.lineStarts[mid] ?? 0) <= at) lo = mid
      else hi = mid - 1
    }
    return lo + 1
  }

  /** The role node `i` fills in its parent (`expression`, `arguments`, …), as the engine names it. */
  role(i: number): string {
    return this.data.roles[this.data.role[i] ?? 0] ?? ''
  }

  /** The nodes of `nodes` in node `p`'s subtree, from node `first` on, that `test` keeps. */
  private inSubtree(
    p: number,
    first: number,
    nodes: readonly number[],
    test: (j: number) => boolean,
  ): number[] {
    const last = this.end(p)
    return nodes.filter((j) => j >= first && j < last && test(j))
  }

  /** The nodes of this span, as the span index holds them. */
  private ofSpan(start: number, end: number): number[] {
    this.bySpan ??= spanOrder(this.data.start, this.data.end)
    const order = this.bySpan
    const out: number[] = []
    for (
      let x = firstOfSpan(order, this.data.start, this.data.end, start, end);
      x < order.length;
      x++
    ) {
      const j = order[x] ?? 0
      if (this.data.start[j] !== start || this.data.end[j] !== end) break
      out.push(j)
    }
    return out
  }

  /** Each node's children as TypeScript's `forEachChild` visits them: a node, or a list of them; read on the first ask. */
  private visits: Map<number, (number | number[])[]> | undefined
  /** Node `i`'s children as TypeScript's `forEachChild` visits them (finding 5551). */
  visited(i: number): (number | number[])[] {
    this.visits ??= forEachChildIndex(this)
    return this.visits.get(i) ?? []
  }

  /**
   * The innermost node in node `p`'s subtree (`p` itself included) of this span and one of `kinds`
   * (none: any but a syntax list), the last in walk order: a node the engine names by span, found
   * as ts-morph's descent from `p` finds it (finding 5320).
   */
  innermostIn(p: number, start: number, end: number, kinds: readonly string[]): number | undefined {
    const inside = this.inSubtree(p, p, this.ofSpan(start, end), (j) => this.ofKinds(j, kinds))
    return inside.length === 0 ? undefined : Math.max(...inside)
  }
  /** Whether node `j` is of one of `kinds` (none: any but a syntax list). */
  private ofKinds(j: number, kinds: readonly string[]): boolean {
    const k = this.kindName(j)
    return kinds.length === 0 ? k !== 'SyntaxList' : kinds.includes(k)
  }

  /** The innermost node of this kind and span (the last in the walk), as a checker's node is mapped back. */
  at(kindName: string, start: number, end: number): number | undefined {
    // The last node of this span in walk order with this kind.
    const kinded = this.ofSpan(start, end).filter((j) => this.kindName(j) === kindName)
    return kinded[kinded.length - 1]
  }
}

/**
 * Each node's children, in walk order, from each node's parent in the walk (`walk`, -1 for none):
 * those of `i` are `list[start[i]..start[i + 1]]`.
 */
function childIndex(walk: Int32Array, n: number): { start: Int32Array; list: Int32Array } {
  const start = new Int32Array(n + 1)
  for (let j = 0; j < n; j++) {
    const p = walk[j] ?? -1
    if (p >= 0) start[p + 1] = (start[p + 1] ?? 0) + 1
  }
  for (let j = 0; j < n; j++) start[j + 1] = (start[j + 1] ?? 0) + (start[j] ?? 0)
  const list = new Int32Array(start[n] ?? 0)
  const next = start.slice(0, n)
  for (let j = 0; j < n; j++) {
    const p = walk[j] ?? -1
    if (p >= 0) {
      const at = next[p] ?? 0
      list[at] = j
      next[p] = at + 1
    }
  }
  return { start, list }
}

/**
 * ts-morph's `nodeHasName()` of a declaration's name node: an identifier's text, or a binding
 * pattern's (`const { a, b: [c] } = …`) of any of its elements, each element's name read off the
 * walk (after its `:`, else its first name or pattern; an omitted element has none).
 */
function bindsName(nameNode: NodeView | undefined, name: string): boolean {
  if (nameNode === undefined) return false
  const kind = nameNode.getKindName()
  if (kind !== 'ObjectBindingPattern' && kind !== 'ArrayBindingPattern')
    return nameNode.getText() === name
  const list = nameNode.getChildren().find((c) => c.getKindName() === 'SyntaxList')
  return (list?.getChildren() ?? []).some((element) => {
    if (element.getKindName() !== 'BindingElement') return false
    const kids = element.getChildren()
    const colon = kids.findIndex((c) => c.getKindName() === 'ColonToken')
    const own = colon >= 0 ? kids[colon + 1] : kids.find((c) => BINDING_NAMES.has(c.getKindName()))
    return bindsName(own, name)
  })
}
/** What a binding element's name can be. */
const BINDING_NAMES = new Set(['Identifier', 'ObjectBindingPattern', 'ArrayBindingPattern'])

/**
 * Each node's children as TypeScript's `forEachChild` visits them, which no role of the walk says
 * (it visits the nodes TypeScript's node holds, not its punctuation, and a list as a list): the
 * engine answers which node of the walk `forEachChild` visits from its parent
 * (`forEachChildVisits`, one `1` or `0` a node, finding 5956's E15), a syntax list standing for a
 * list of the nodes of it so marked. An answer that does not cover the walk is refused by name,
 * never guessed (finding 5551).
 */
function forEachChildIndex(f: FileView): Map<number, (number | number[])[]> {
  const n = f.data.k.length
  const text = f.data.text
  // The text crosses beside the request; one that holds half of a surrogate pair alone, inside it.
  const beside = !/\p{Surrogate}/u.test(text)
  const node = {
    file: f.data.path,
    text: beside ? { $text: 0 } : text,
    kind: 'SourceFile',
    start: 0,
    end: text.length,
  }
  const call = { op: 'call', function: 'forEachChildVisits', args: [{ $node: node }] }
  const line = nativeAskRead(EESS_TS, 'forEachDescendant()', call, undefined, beside ? [text] : [])
  const marks: unknown = line['value']
  if (typeof marks !== 'string' || marks.length !== n)
    throw new EessViewError(
      `forEachDescendant() on ${f.data.path}: the engine did not answer which nodes forEachChild visits`,
    )
  const out = new Map<number, (number | number[])[]>()
  for (let i = 0; i < n; i++) {
    const visits: (number | number[])[] = []
    for (const c of f.children(i)) {
      if (f.kindName(c) === 'SyntaxList') visits.push(f.children(c).filter((j) => marks[j] === '1'))
      else if (marks[c] === '1') visits.push(c)
    }
    out.set(i, visits)
  }
  return out
}

/**
 * TypeScript's `isDeclarationFileName()` (what its parser sets `isDeclarationFile` by): a declaration
 * extension, or a `.ts` file whose base name holds `.d.` (an arbitrary extension's declarations).
 */
function isDeclarationFileName(path: string): boolean {
  if (['.d.ts', '.d.mts', '.d.cts'].some((ext) => path.endsWith(ext))) return true
  return path.endsWith('.ts') && path.slice(path.lastIndexOf('/') + 1).lastIndexOf('.d.') >= 0
}

/** The nodes by their span, `start` then `end`, then walk order. */
function spanOrder(starts: Uint32Array, ends: Uint32Array): Int32Array {
  const order = new Int32Array(starts.length)
  for (let j = 0; j < order.length; j++) order[j] = j
  order.sort(
    (a, b) => (starts[a] ?? 0) - (starts[b] ?? 0) || (ends[a] ?? 0) - (ends[b] ?? 0) || a - b,
  )
  return order
}

/** The first place in `order` (by span) of a node at or after the span `start`..`end`. */
function firstOfSpan(
  order: Int32Array,
  starts: Uint32Array,
  ends: Uint32Array,
  start: number,
  end: number,
): number {
  const before = (a: number): boolean => {
    const as = starts[a] ?? 0
    const ae = ends[a] ?? 0
    return as < start || (as === start && ae < end)
  }
  let lo = 0
  let hi = order.length
  while (lo < hi) {
    const mid = (lo + hi) >> 1
    if (before(order[mid] ?? 0)) lo = mid + 1
    else hi = mid
  }
  return lo
}

/** The children of `i` that fill `role`, through its lists. */
function filling(f: FileView, i: number, role: string): number[] {
  const out: number[] = []
  for (const c of f.children(i)) {
    if (f.kindName(c) === 'SyntaxList') {
      for (const e of f.children(c)) if (f.role(e) === role) out.push(e)
    } else if (f.role(c) === role) out.push(c)
  }
  return out
}

// The engine sends positions in UTF-16 code units, as ts-morph's are.
const SLICE = (f: FileView, from: number, to: number): string => f.data.text.slice(from, to)

/** A comment range's class by ts-morph's name, below {@link CommentRangeView}: what a printer names it by ({@link linkTo}). */
class CommentRangeNamed {
  static readonly name = 'CommentRange'
}

/** ts-morph's `CommentRange` over a view's file: its position, end, width, kind and text. */
class CommentRangeView extends CommentRangeNamed {
  readonly #file: FileView
  readonly #range: ts.CommentRange
  constructor(file: FileView, range: ts.CommentRange) {
    super()
    this.#file = file
    this.#range = range
  }
  /** ts-morph's `CommentRange.getPos()`, over the view's file. */
  getPos(): number {
    return this.#range.pos
  }
  /** ts-morph's `CommentRange.getEnd()`, over the view's file. */
  getEnd(): number {
    return this.#range.end
  }
  /** ts-morph's `CommentRange.getWidth()`, over the view's file. */
  getWidth(): number {
    return this.#range.end - this.#range.pos
  }
  /** ts-morph's `CommentRange.getKind()`, over the view's file: numbered as the view numbers kinds. */
  getKind(): number {
    try {
      const kind = commentKind(this.#range.kind, anchorOf(this.#file.owner?.project))
      return this.#file.kinds.crossed(kind, 'getKind')
    } catch (error) {
      if (error instanceof TypescriptUnreadable) throw new EessViewError(error.message)
      throw error
    }
  }
  /** ts-morph's `CommentRange.getText()`, over the view's file. */
  getText(): string {
    return SLICE(this.#file, this.#range.pos, this.#range.end)
  }
}

/** What a caller has a `…OrThrow` method say where it finds nothing. */
type Message = string | (() => string)
/** `found`, or what ts-morph's `…OrThrow` methods throw where there is none. */
function orThrow<T>(found: T | undefined, message: Message | undefined, expected: Message): T {
  if (found !== undefined) return found
  const says = message ?? expected
  throw invalidOperation(typeof says === 'function' ? says() : says)
}

/** A view's kind number, as the view's own reads compare it: it crosses to no caller. */
const kindOf = (v: NodeCore): number => v._file.kind(v._i)

/** Refuse the member `asked` of the node `v` by name: what the native view does not answer, and why. */
function refuseOn(v: NodeCore, asked: string, why: string): never {
  throw new EessViewError(
    `${asked} on a ${v.getKindName()} (${v._file.data.path}:${String(v.getStartLineNumber())}): ${why}`,
  )
}

/** What stands in for each node's `compilerNode`, by the node's view. */
const compilerNodes = new WeakMap<NodeCore, object>()
/** {@link NodeCore.compilerNode}: an object that refuses each way its members are read (bug 0743). */
function compilerNodeOf(v: NodeCore): object {
  let standIn = compilerNodes.get(v)
  if (standIn === undefined) {
    const refuse = (member: string): never =>
      refuseOn(
        v,
        `compilerNode${member}`,
        'the native view has no TypeScript compiler node (decision 4340)',
      )
    // What ts-morph's guards of its own comment nodes read (`Node.isCommentStatement()`): no other node has it.
    const comment = (): boolean => v.getKindName().endsWith('CommentTrivia')
    standIn = new Proxy(
      {},
      {
        get: (_t, k) =>
          k === 'then' || (k === '_commentKind' && !comment())
            ? undefined
            : refuse(`.${String(k)}`),
        has: (_t, k) => refuse(`.${String(k)}`),
        getOwnPropertyDescriptor: (_t, k) => refuse(`.${String(k)}`),
        ownKeys: () => refuse(''),
      },
    )
    compilerNodes.set(v, standIn)
  }
  return standIn
}

/** What marks a view of a node as eess-ts's own: its prototype answers for ts-morph's class (bug 0748). */
const VIEW = Symbol('a view of a node')

/**
 * A node of the native view, as eess-ts reads ts-morph's `Node` (decision 4340). Its methods are
 * ts-morph's, one class per part of that surface (the walk, the tree, the roles, the statements,
 * the members, what the checker answers), each built on the one before it: `NodeView` is the whole.
 */
export class NodeCore {
  constructor(
    readonly _file: FileView,
    readonly _i: number,
  ) {}

  get [VIEW](): true {
    return true
  }

  /** Refuse `method()` on this node by name: what the native view does not answer, and why. */
  protected refuse(method: string, why: string): never {
    return refuseOn(this, `${method}()`, why)
  }

  /** The child that fills `role`, for a kind whose roles the engine reads. */
  protected one(method: string, role: string): NodeView | undefined {
    const covered = this._file.data.covered[this.getKindName()]
    if (covered === undefined || !covered.includes(role)) {
      this.refuse(method, `the native view does not read the ${role} of a ${this.getKindName()}`)
    }
    const at = filling(this._file, this._i, role)[0]
    return at === undefined ? undefined : this._file.node(at)
  }

  /** The children that fill `role`, for a kind whose roles the engine reads. */
  protected many(method: string, role: string): NodeView[] {
    const covered = this._file.data.covered[this.getKindName()]
    if (covered === undefined || !covered.includes(role)) {
      this.refuse(method, `the native view does not read the ${role} of a ${this.getKindName()}`)
    }
    return filling(this._file, this._i, role).map((j) => this._file.node(j))
  }

  /**
   * `Node.isNode()` reads it, so it is an object, one per view of a node, as ts-morph's is; anything
   * that reads a member of it, or asks which it has, is refused (bug 0743).
   */
  get compilerNode(): object {
    return compilerNodeOf(this)
  }

  /** The rule's checker and this node's counterpart in its program; refused by name where there is none. */
  protected checked<T>(method: string, read: (c: Checker, n: ts.Node) => T): T {
    const views = this._file.owner
    if (views === undefined)
      this.refuse(method, 'this view was made without a handle, so it has no type checker')
    const c = views.checker((why) => this.refuse(method, why))
    return read(c, c.nodeOf(this, method))
  }

  // ─── What the walk answers ──────────────────────────────
  /** ts-morph's `Node.getKind()`, as the native view answers it. */
  getKind(): number {
    return this._file.kinds.crossed(kindOf(this), 'getKind')
  }
  /** ts-morph's `Node.getKindName()`, as the native view answers it. */
  getKindName(): string {
    return this._file.kindName(this._i)
  }
  /** ts-morph's `Node.isKind()`, as the native view answers it. */
  isKind(kind: number): boolean {
    return kindOf(this) === this._file.kinds.crossed(kind, 'isKind')
  }
  /** ts-morph's `Node.asKind()`, as the native view answers it. */
  asKind(kind: number): this | undefined {
    return kindOf(this) === this._file.kinds.crossed(kind, 'asKind') ? this : undefined
  }
  /** ts-morph's `Node.asKindOrThrow()`, as the native view answers it. */
  asKindOrThrow(kind: number): this {
    if (kindOf(this) !== this._file.kinds.crossed(kind, 'asKindOrThrow'))
      throw invalidOperation(
        `Expected the node to be of kind ${kindNamed(this._file.kinds.table, kind)}, but it was ${this.getKindName()}.`,
      )
    return this
  }
  /** ts-morph's `Node.getPos()`, as the native view answers it. */
  getPos(): number {
    // ts-morph's comment nodes start where the comment does; their full start is the walk's.
    if (this.getKindName().endsWith('CommentTrivia')) return this.getStart()
    return this._file.data.pos[this._i] ?? 0
  }
  /** ts-morph's `Node.getFullStart()`, as the native view answers it. */
  getFullStart(): number {
    return this._file.data.pos[this._i] ?? 0
  }
  /** ts-morph's `Node.getStart()`, as the native view answers it. */
  getStart(includeJsDocComments?: boolean): number {
    if (includeJsDocComments === true)
      this.refuse('getStart', 'getStart(true) is not read by the native view')
    return this._file.data.start[this._i] ?? 0
  }
  /** ts-morph's `Node.getEnd()`, as the native view answers it. */
  getEnd(): number {
    return this._file.data.end[this._i] ?? 0
  }
  /** ts-morph's `Node.getWidth()`, as the native view answers it. */
  getWidth(): number {
    return this.getEnd() - this.getStart()
  }
  /** ts-morph's `Node.getText()`, as the native view answers it. */
  getText(includeJsDocComments?: boolean): string {
    if (includeJsDocComments === true)
      this.refuse('getText', 'getText(true) is not read by the native view')
    return SLICE(this._file, this.getStart(), this.getEnd())
  }
  /** ts-morph's `Node.getFullText()`, as the native view answers it. */
  getFullText(): string {
    return SLICE(this._file, this.getFullStart(), this.getEnd())
  }
  /**
   * ts-morph's `Node.getLeadingCommentRanges()`, as the native view answers it: TypeScript's own
   * scan of the file's text from the node's full start (a comment node's own range excluded).
   */
  getLeadingCommentRanges(): CommentRangeView[] {
    if (this.getKindName() === 'SourceFile') return []
    return this._file.commentsOf('leading', this._i, () => {
      const found =
        scanningTypescript().getLeadingCommentRanges(this._file.data.text, this.getFullStart()) ??
        []
      return this.getKindName().endsWith('CommentTrivia')
        ? found.filter((r) => r.pos < this.getPos())
        : found
    })
  }
  /** ts-morph's `Node.getTrailingCommentRanges()`, as the native view answers it: TypeScript's own scan from the node's end. */
  getTrailingCommentRanges(): CommentRangeView[] {
    if (this.getKindName() === 'SourceFile') return []
    return this._file.commentsOf(
      'trailing',
      this._i,
      () =>
        scanningTypescript().getTrailingCommentRanges(this._file.data.text, this.getEnd()) ?? [],
    )
  }
  /** ts-morph's `Node.getStartLineNumber()`, as the native view answers it. */
  getStartLineNumber(includeJsDocComments?: boolean): number {
    if (includeJsDocComments === true)
      this.refuse('getStartLineNumber', 'getStartLineNumber(true) is not read by the native view')
    return this._file.line(this.getStart())
  }
  /** ts-morph's `Node.getEndLineNumber()`, as the native view answers it. */
  getEndLineNumber(): number {
    return this._file.line(this.getEnd())
  }
}

/**
 * What an import or export declaration, clause or specifier answers: read off the walk, whose
 * kinds and tokens are TypeScript's own (finding 5160: no program is built for them, so a rule
 * that reads only these builds no TypeScript program).
 */
class NodeImports extends NodeCore {
  /** The walk's children of node `i` that are syntax: comments and JSDoc left out. */
  private syntaxKids(i: number = this._i): number[] {
    return this._file.children(i).filter((j) => !NOT_SYNTAX.has(this._file.kindName(j)))
  }
  /** The first child of node `i` of a kind. */
  private kidOf(i: number, kind: string): number | undefined {
    return this.syntaxKids(i).find((j) => this._file.kindName(j) === kind)
  }
  /** The elements of node `i`'s list (`{ a, b }`'s specifiers), its commas left out. */
  private listOf(i: number): number[] {
    const list = this.kidOf(i, 'SyntaxList')
    return list === undefined
      ? []
      : this.syntaxKids(list).filter((j) => this._file.kindName(j) !== 'CommaToken')
  }
  /** A specifier's names: its `propertyName` then its `name`, or its `name` alone; no keyword, nor the `*` its line starts with in a comment. */
  private specifierNames(): number[] {
    return this.syntaxKids().filter((j) => !SPECIFIER_KEYWORDS.has(this._file.kindName(j)))
  }
  /**
   * ts-morph's `isTypeOnly()` of an import or export declaration, clause or specifier, or an
   * `import … = require()`: whether it is written with `type` (an import declaration: its clause).
   * The clause of a comment's `@import` is type-only whatever it says.
   */
  isTypeOnly(): boolean {
    const kind = this.getKindName()
    if (!TYPE_ONLY_KINDS.has(kind)) return this.refuse('isTypeOnly', `not a method of a ${kind}`)
    const parent = this._file.data.parent[this._i] ?? -1
    if (kind === 'ImportClause' && this._file.kindName(parent) === 'JSDocImportTag') return true
    const holder = kind === 'ImportDeclaration' ? this.kidOf(this._i, 'ImportClause') : this._i
    return holder !== undefined && this.kidOf(holder, 'TypeKeyword') !== undefined
  }
  /** ts-morph's `ImportDeclaration.getNamedImports()`, as the native view answers it. */
  getNamedImports(): NodeView[] {
    return this.namedOf('getNamedImports', 'ImportDeclaration')
  }
  /** ts-morph's `ImportDeclaration.getDefaultImport()`, as the native view answers it. */
  getDefaultImport(): NodeView | undefined {
    if (this.getKindName() !== 'ImportDeclaration')
      return this.refuse('getDefaultImport', `not a method of a ${this.getKindName()}`)
    const clause = this.kidOf(this._i, 'ImportClause')
    const name = clause === undefined ? undefined : this.kidOf(clause, 'Identifier')
    return name === undefined ? undefined : this._file.node(name)
  }
  /** ts-morph's `ImportDeclaration.getNamespaceImport()`: the namespace's identifier. */
  getNamespaceImport(): NodeView | undefined {
    return this.namespaceOf('getNamespaceImport', 'ImportDeclaration')
  }
  /** ts-morph's `ExportDeclaration.getNamedExports()`, as the native view answers it. */
  getNamedExports(): NodeView[] {
    return this.namedOf('getNamedExports', 'ExportDeclaration')
  }
  /** ts-morph's `ExportDeclaration.getNamespaceExport()`, as the native view answers it. */
  getNamespaceExport(): NodeView | undefined {
    return this.namespaceOf('getNamespaceExport', 'ExportDeclaration')
  }
  /** ts-morph's specifier `getAliasNode()`: the new name of `a as b`, else none. */
  getAliasNode(): NodeView | undefined {
    const kind = this.getKindName()
    if (kind !== 'ImportSpecifier' && kind !== 'ExportSpecifier')
      return this.refuse('getAliasNode', `not a method of a ${kind}`)
    const names = this.specifierNames()
    const alias = names.length === 2 ? names[1] : undefined
    return alias === undefined ? undefined : this._file.node(alias)
  }
  /**
   * ts-morph's `getName()` of an import or export specifier (the name it imports or exports, its
   * `propertyName` where it renames it) or of `* as ns` (the namespace's name).
   */
  protected clauseName(): string | undefined {
    const kind = this.getKindName()
    const names =
      kind === 'ImportSpecifier' || kind === 'ExportSpecifier'
        ? this.specifierNames()
        : this.syntaxKids().filter((j) => this._file.kindName(j) === 'Identifier')
    const first =
      kind === 'ImportSpecifier' || kind === 'ExportSpecifier' ? names[0] : names[names.length - 1]
    if (first === undefined) return undefined
    const name = this._file.node(first)
    // `import { "a b" as x }`: the string's own text.
    return name.getKindName() === 'StringLiteral' ? name.getLiteralText() : name.getText()
  }
  /**
   * ts-morph's `SourceFile.getImportStringLiterals()`: the module specifiers TypeScript's binder
   * collected for the file (`compilerNode.imports`), from the program of the call's project, each
   * as its view (finding 4674).
   */
  getImportStringLiterals(): NodeView[] {
    if (this._i !== 0) return this.refuse('getImportStringLiterals', 'a method of a SourceFile')
    const views = this._file.owner
    if (views === undefined)
      return this.refuse('getImportStringLiterals', 'a view outside any handle names no program')
    const c = views.checker((why) => this.refuse('getImportStringLiterals', why))
    const imports: unknown = Reflect.get(c.nodeOf(this, 'getImportStringLiterals'), 'imports')
    if (!Array.isArray(imports))
      return this.refuse(
        'getImportStringLiterals',
        "the program's source file holds no binder imports",
      )
    return imports
      .filter(isCompilerNode)
      .map((literal) => c.viewOf(literal, 'getImportStringLiterals'))
  }
  /**
   * The bindings of an import declaration (`{ a, b }` or `* as ns`) or the clause of an export
   * declaration; refused by name on any other node, where ts-morph has no such method.
   */
  private clauseOf(method: string, declaration: ModuleStatement): number | undefined {
    if (this.getKindName() !== declaration)
      return this.refuse(method, `not a method of a ${this.getKindName()}`)
    if (declaration === 'ExportDeclaration')
      return this.kidOf(this._i, 'NamedExports') ?? this.kidOf(this._i, 'NamespaceExport')
    const clause = this.kidOf(this._i, 'ImportClause')
    return clause === undefined
      ? undefined
      : (this.kidOf(clause, 'NamedImports') ?? this.kidOf(clause, 'NamespaceImport'))
  }
  /** The specifiers of a declaration's `{ … }`, each as its view; none for `* as ns` or no clause. */
  private namedOf(method: string, declaration: ModuleStatement): NodeView[] {
    const clause = this.clauseOf(method, declaration)
    if (clause === undefined) return []
    const kind = this._file.kindName(clause)
    return kind === 'NamedImports' || kind === 'NamedExports'
      ? this.listOf(clause).map((j) => this._file.node(j))
      : []
  }
  /** A declaration's `* as ns`: the import's identifier, or the export's clause, as ts-morph answers each. */
  private namespaceOf(method: string, declaration: ModuleStatement): NodeView | undefined {
    const clause = this.clauseOf(method, declaration)
    if (clause === undefined) return undefined
    const kind = this._file.kindName(clause)
    if (kind === 'NamespaceImport') {
      const name = this.kidOf(clause, 'Identifier')
      return name === undefined ? undefined : this._file.node(name)
    }
    return kind === 'NamespaceExport' ? this._file.node(clause) : undefined
  }
}

/** What ts-morph's `forEachDescendant()` hands each callback beside the node: skip its children, stop, or go up. */
interface Traversal {
  stop(): void
  up(): void
  skip(): void
}

/** The UTF-16 code units of a line feed and a carriage return, which end a line. */
const LINE_FEED = 0x0a
const CARRIAGE_RETURN = 0x0d

/**
 * ts-morph's `Node.forEachDescendant()` walk over a file view's nodes (finding 5551): each
 * descendant TypeScript's `forEachChild` reaches, in its order, each list to the list callback where
 * one is given (an empty list never); a truthy answer stops the walk and is returned, and the
 * traversal a callback is handed skips a node's children, stops, or goes up, `up` answered at the
 * level that asked it. ts-morph's own walk, its state in one object.
 */
class DescendantWalk {
  private stopped = false
  private wentUp = false
  /** What the walk answers where a callback stopped it, and where one went up. */
  private readonly stopReturnValue = {}
  private readonly upReturnValue = {}

  constructor(
    private readonly file: FileView,
    private readonly cbNode: (node: NodeView, traversal: Traversal) => unknown,
    private readonly cbNodeArray:
      | ((nodes: NodeView[], traversal: Traversal) => unknown)
      | undefined,
  ) {}

  /** The walk below node `i`: the first truthy answer of a callback, or `undefined`. */
  from(i: number): unknown {
    const finalResult = this.childrenOf(i)
    return finalResult === this.stopReturnValue ? undefined : finalResult
  }

  /** What every callback is handed to stop the walk or go up, one pair for the walk. */
  private readonly controls = {
    stop: (): void => {
      this.stopped = true
    },
    up: (): void => {
      this.wentUp = true
    },
  }

  /** The traversal handed to a callback, its `skip` the caller's. */
  private traversal(skip: () => void): Traversal {
    return { ...this.controls, skip }
  }

  /** ts-morph's `Node.forEachChild()` of node `i`. */
  private childrenOf(i: number): unknown {
    for (const visit of this.file.visited(i)) {
      const returnValue = this.visit(visit)
      if (returnValue) return returnValue === this.upReturnValue ? undefined : returnValue
    }
    return undefined
  }

  /** One child as `forEachChild` visits it: a node, or a list, to the list callback where one is given. */
  private visit(visit: number | number[]): unknown {
    if (typeof visit === 'number') return this.answeredUp(this.node(visit))
    if (this.cbNodeArray !== undefined)
      return visit.length === 0 ? undefined : this.answeredUp(this.list(this.cbNodeArray, visit))
    for (const j of visit) {
      const returnValue = this.answeredUp(this.node(j))
      if (returnValue) return returnValue
    }
    return undefined
  }

  /** A callback's answer, `up` answered at the level that asked it. */
  private answeredUp(returnValue: unknown): unknown {
    if (!this.wentUp) return returnValue
    this.wentUp = false
    return returnValue || this.upReturnValue
  }

  /** Node `j` to the node callback, then its children unless the callback skipped them, stopped or went up. */
  private node(j: number): unknown {
    if (this.stopped) return this.stopReturnValue
    let skip = false
    const returnValue = this.cbNode(
      this.file.node(j),
      this.traversal(() => {
        skip = true
      }),
    )
    if (returnValue) return returnValue
    if (this.stopped) return this.stopReturnValue
    if (skip || this.wentUp) return undefined
    return this.childrenOf(j)
  }

  /** A list to the list callback, then each of its nodes' children unless the callback skipped them. */
  private list(
    cbNodeArray: (nodes: NodeView[], traversal: Traversal) => unknown,
    js: number[],
  ): unknown {
    if (this.stopped) return this.stopReturnValue
    let skip = false
    const returnValue = cbNodeArray(
      js.map((j) => this.file.node(j)),
      this.traversal(() => {
        skip = true
      }),
    )
    if (returnValue) return returnValue
    if (skip) return undefined
    for (const j of js) {
      if (this.stopped) return this.stopReturnValue
      if (this.wentUp) return undefined
      const inner = this.childrenOf(j)
      if (inner) return inner
    }
    return undefined
  }
}

/** The walk's nodes that are no syntax of their parent: comments and JSDoc. */
const NOT_SYNTAX = new Set(['JSDoc', 'SingleLineCommentTrivia', 'MultiLineCommentTrivia'])
/** The keywords of a specifier that are none of its names: `type`, `as`. */
const SPECIFIER_KEYWORDS = new Set(['TypeKeyword', 'AsKeyword', 'AsteriskToken'])

/** The two module statements whose clauses a view reads. */
type ModuleStatement = 'ImportDeclaration' | 'ExportDeclaration'

/** The node's place in its file's tree: its file, parent, ancestors, children and descendants. */
class NodeTree extends NodeImports {
  /** ts-morph's `Node.getSourceFile()`, as the native view answers it. */
  getSourceFile(): NodeView {
    return this._file.node(0)
  }
  /**
   * ts-morph's `Node.getProject()`: the project the call names, which answers `getCompilerOptions()`
   * from its TypeScript program (the one the type reads use, built on the first read) and refuses
   * anything else by name (finding 4674). One object per handle and project, as ts-morph's project
   * is one object.
   */
  getProject(): object {
    const views = this._file.owner
    if (views === undefined)
      return this.refuse('getProject', 'a view outside any handle names no project')
    const refuse = (why: string): never => this.refuse('getProject', why)
    views.stillHolds(this._file, refuse)
    return views.projectView(refuse)
  }
  /**
   * ts-morph's `onModified()`: a view never changes (the engine sends a changed file as another
   * view), so a listener it is given is never called; the view is answered, as ts-morph answers.
   */
  onModified(): this {
    return this
  }
  /** ts-morph's `Node.getParent()`, as the native view answers it. */
  getParent(): NodeView | undefined {
    const p = this._file.data.parent[this._i] ?? -1
    return p < 0 ? undefined : this._file.node(p)
  }
  /** ts-morph's `Node.getParentOrThrow()`, as the native view answers it. */
  getParentOrThrow(): NodeView {
    const p = this.getParent()
    if (p === undefined) throw invalidOperation('Expected to find a parent.')
    return p
  }
  /** ts-morph's `Node.getParentIfKind()`, as the native view answers it. */
  getParentIfKind(kind: number): NodeView | undefined {
    this._file.kinds.crossed(kind, 'getParentIfKind')
    const p = this.getParent()
    return p !== undefined && kindOf(p) === kind ? p : undefined
  }
  /** ts-morph's `Node.getAncestors()`, as the native view answers it. */
  getAncestors(): NodeView[] {
    const out: NodeView[] = []
    for (let p = this.getParent(); p !== undefined; p = p.getParent()) out.push(p)
    return out
  }
  /** ts-morph's `Node.getFirstAncestor()`, as the native view answers it. */
  getFirstAncestor(condition?: (n: NodeView) => boolean): NodeView | undefined {
    for (let p = this.getParent(); p !== undefined; p = p.getParent())
      if (condition === undefined || condition(p)) return p
    return undefined
  }
  /** ts-morph's `Node.getFirstAncestorByKind()`, as the native view answers it. */
  getFirstAncestorByKind(kind: number): NodeView | undefined {
    this._file.kinds.crossed(kind, 'getFirstAncestorByKind')
    return this.getFirstAncestor((p) => kindOf(p) === kind)
  }
  /** ts-morph's `Node.getChildren()`, as the native view answers it. */
  getChildren(): NodeView[] {
    return this._file.children(this._i).map((j) => this._file.node(j))
  }
  /** ts-morph's `Node.getChildCount()`, as the native view answers it. */
  getChildCount(): number {
    return this._file.children(this._i).length
  }
  /** ts-morph's `Node.getDescendants()`, as the native view answers it. */
  getDescendants(): NodeView[] {
    const out: NodeView[] = []
    for (let j = this._i + 1; j < this._file.end(this._i); j++) out.push(this._file.node(j))
    return out
  }
  /** ts-morph's `Node.getDescendantsOfKind()`, as the native view answers it. */
  getDescendantsOfKind(kind: number): NodeView[] {
    return this._descendantsOfKind(this._file.kinds.crossed(kind, 'getDescendantsOfKind'))
  }
  /** {@link getDescendantsOfKind} of a kind as the view numbers it. */
  _descendantsOfKind(kind: number): NodeView[] {
    const f = this._file
    // ts-morph searches a node kind by `forEachChild`, which skips JSDoc; a token or JSDoc kind by
    // `getChildren()` (`useParseTreeSearchForKind`).
    const parse =
      kind >= nodeKindFirst(f.kinds.table) &&
      kind < jsdocKindFirst(f.kinds.table) &&
      this.getKindName() !== 'SyntaxList'
    const out: NodeView[] = []
    for (let j = this._i + 1; j < f.end(this._i); j++) {
      if (f.kind(j) !== kind) continue
      if (parse && f.jsDoc(j)) continue
      out.push(f.node(j))
    }
    return out
  }
  /** ts-morph's `Node.getFirstDescendantByKind()`, as the native view answers it. */
  getFirstDescendantByKind(kind: number): NodeView | undefined {
    return this._descendantsOfKind(this._file.kinds.crossed(kind, 'getFirstDescendantByKind'))[0]
  }
  /**
   * ts-morph's `Node.forEachDescendant()`: each descendant TypeScript's `forEachChild` reaches, in
   * its order, each list to `cbNodeArray` where one is given (an empty list never); a truthy answer
   * stops the walk and is returned, and `traversal` skips a node's children, stops, or goes up
   * (finding 5551). ts-morph's own walk, over the view's nodes.
   */
  forEachDescendant(
    cbNode: (node: NodeView, traversal: Traversal) => unknown,
    cbNodeArray?: (nodes: NodeView[], traversal: Traversal) => unknown,
  ): unknown {
    return new DescendantWalk(this._file, cbNode, cbNodeArray).from(this._i)
  }
  /** ts-morph's `Node.getChildrenOfKind()`, as the native view answers it. */
  getChildrenOfKind(kind: number): NodeView[] {
    this._file.kinds.crossed(kind, 'getChildrenOfKind')
    if (
      kind >= nodeKindFirst(this._file.kinds.table) &&
      kind < jsdocKindFirst(this._file.kinds.table)
    )
      this.refuse(
        'getChildrenOfKind',
        'a node kind is searched by forEachChild, which the native view does not read yet',
      )
    return this.getChildren().filter((c) => kindOf(c) === kind)
  }
}

/** The children the engine reads by role (`expression`, `arguments`, `name`, …), as ts-morph names them. */
class NodeRoles extends NodeTree {
  // ─── What the roles answer ──────────────────────────────
  /** ts-morph's `Node.getExpression()`, as the native view answers it. */
  getExpression(): NodeView | undefined {
    return this.one('getExpression', 'expression')
  }
  /** ts-morph's `Node.getExpressionOrThrow()`, as the native view answers it. */
  getExpressionOrThrow(): NodeView {
    const e = this.getExpression()
    if (e === undefined) throw invalidOperation('Expected to find an expression.')
    return e
  }
  /** ts-morph's `Node.getArguments()`, as the native view answers it. */
  getArguments(): NodeView[] {
    return this.many('getArguments', 'arguments')
  }
  /** ts-morph's `Node.getTypeArguments()`, as the native view answers it. */
  getTypeArguments(): NodeView[] {
    return this.many('getTypeArguments', 'typeArguments')
  }
  /** ts-morph's `Node.getArgumentExpression()`, as the native view answers it. */
  getArgumentExpression(): NodeView | undefined {
    return this.one('getArgumentExpression', 'argumentExpression')
  }
  /** ts-morph's `Node.getNameNode()`, as the native view answers it. */
  getNameNode(): NodeView | undefined {
    const name = this.one('getNameNode', 'name')
    // A parameter of a JSDoc function type has none, where ts-morph throws.
    if (name === undefined && this.getKindName() === 'Parameter')
      this.refuse(
        'getNameNode',
        "a parameter with no name (a JSDoc function type's) is not read by the native view",
      )
    return name
  }
  /** ts-morph's `Node.getName()`, as the native view answers it. */
  getName(): string | undefined {
    const kind = this.getKindName()
    if (NAMED_BY_PROGRAM.has(kind)) return this.clauseName()
    if (kind === 'ModuleDeclaration') return this.moduleName()
    return kind === 'Parameter'
      ? this.getNameNode()?.getText()
      : this.one('getName', 'name')?.getText()
  }
  /**
   * ts-morph's `ModuleDeclaration.getName()`: a `declare module 'x'`'s string as written, else the
   * names of the namespace and of each it nests (`namespace A.B`), joined by dots; each name read
   * off the walk, TypeScript's `name` (finding 5551).
   */
  private moduleName(): string {
    const nameOf = (m: NodeView): NodeView | undefined =>
      m
        .getChildren()
        .find((c) => c.getKindName() === 'Identifier' || c.getKindName() === 'StringLiteral')
    const first = nameOf(this._file.node(this._i))
    if (first === undefined)
      return this.refuse('getName', 'a namespace whose name the native view does not find')
    if (first.getKindName() === 'StringLiteral') return first.getText()
    const names: string[] = []
    for (
      let m: NodeView | undefined = this._file.node(this._i);
      m !== undefined;
      m = m.getChildren().find((c) => c.getKindName() === 'ModuleDeclaration')
    ) {
      names.push(
        nameOf(m)?.getText() ??
          this.refuse('getName', 'a nested namespace whose name the native view does not find'),
      )
    }
    return names.join('.')
  }
  /** ts-morph's `Node.getInitializer()`, as the native view answers it. */
  getInitializer(): NodeView | undefined {
    return this.one('getInitializer', 'initializer')
  }
  /** ts-morph's `Node.getTypeNode()`, as the native view answers it. */
  getTypeNode(): NodeView | undefined {
    return this.one('getTypeNode', 'type')
  }
  /** ts-morph's `Node.getElements()`, as the native view answers it. */
  getElements(): NodeView[] {
    return this.many('getElements', 'elements')
  }
  /** ts-morph's `Node.getParameters()`, as the native view answers it. */
  getParameters(): NodeView[] {
    return this.many('getParameters', 'parameters')
  }
  /** ts-morph's `Node.getBody()`, as the native view answers it. */
  getBody(): NodeView | undefined {
    return this.one('getBody', 'body')
  }
}

/** The operands of binary and template expressions, and the statements a body holds. */
class NodeOperands extends NodeRoles {
  /** ts-morph's `Node.getLeft()`, as the native view answers it. */
  getLeft(): NodeView | undefined {
    return this.one('getLeft', 'left')
  }
  /** ts-morph's `Node.getRight()`, as the native view answers it. */
  getRight(): NodeView | undefined {
    return this.one('getRight', 'right')
  }
  /** ts-morph's `Node.getOperatorToken()`, as the native view answers it. */
  getOperatorToken(): NodeView | undefined {
    return this.one('getOperatorToken', 'operatorToken')
  }
  /** ts-morph's `Node.getHead()`, as the native view answers it. */
  getHead(): NodeView | undefined {
    return this.one('getHead', 'head')
  }
  /** ts-morph's `Node.getTemplateSpans()`, as the native view answers it. */
  getTemplateSpans(): NodeView[] {
    return this.many('getTemplateSpans', 'templateSpans')
  }
  /** ts-morph's `Node.getLiteral()`, as the native view answers it. */
  getLiteral(): NodeView | undefined {
    return this.one('getLiteral', 'literal')
  }
  /**
   * ts-morph's `StatementedNode.getStatements()`, as the native view answers it: a source file's,
   * a block's and a clause's by their roles; a namespace's, its innermost body's (`namespace A.B {}`:
   * `B`'s block); a module block's and a static block's off the walk; a function's, its body's when
   * that is a block, else none (finding 5551).
   */
  getStatements(): NodeView[] {
    const kind = this.getKindName()
    if (kind === 'ModuleDeclaration') {
      let body = this.walkBody()
      while (body !== undefined && body.getKindName() === 'ModuleDeclaration')
        body = body.walkBody()
      return body === undefined ? [] : body.getStatements()
    }
    if (kind === 'ModuleBlock') return this.walkElements('OpenBraceToken')
    if (kind === 'ClassStaticBlockDeclaration') return this.walkBody()?.getStatements() ?? []
    if (BODIED_STATEMENTS.has(kind)) {
      const body = this.getBody()
      return body?.getKindName() === 'Block' ? body.getStatements() : []
    }
    return this.many('getStatements', 'statements')
  }
  /**
   * The body TypeScript's node holds, read off the walk: a namespace's block or the namespace its
   * dotted name nests (`namespace A.B`), a static block's block; its last child of such a kind.
   */
  protected walkBody(): NodeView | undefined {
    const kids = this._file.children(this._i)
    const last = kids[kids.length - 1]
    return last !== undefined && WALK_BODIES.has(this._file.kindName(last))
      ? this._file.node(last)
      : undefined
  }
  /** The elements of the list after the first child of kind `token` (a block's statements), its comments left out. */
  protected walkElements(token: string): NodeView[] {
    const kids = this._file.children(this._i)
    const at = kids.findIndex((c) => this._file.kindName(c) === token)
    const list = at < 0 ? undefined : kids[at + 1]
    if (list === undefined || this._file.kindName(list) !== 'SyntaxList') return []
    return this._file
      .children(list)
      .filter((c) => !NOT_ELEMENTS.has(this._file.kindName(c)))
      .map((c) => this._file.node(c))
  }
}

/** The kinds ts-morph gives `StatementedNode`'s methods whose statements are their body's (a block), else none. */
const BODIED_STATEMENTS = new Set([
  'ArrowFunction',
  'Constructor',
  'FunctionDeclaration',
  'FunctionExpression',
  'GetAccessor',
  'MethodDeclaration',
  'SetAccessor',
])
/** The kinds ts-morph gives `StatementedNode`'s methods (`getStatements()`, `getFunctions()`, `getVariableDeclarations()`, …). */
const STATEMENTED = new Set([
  ...BODIED_STATEMENTS,
  'SourceFile',
  'Block',
  'CaseClause',
  'DefaultClause',
  'ModuleBlock',
  'ModuleDeclaration',
  'ClassStaticBlockDeclaration',
])
/** The kinds ts-morph gives `isExported()` (its `ExportableNode`s). */
const EXPORTABLE = new Set([
  'ClassDeclaration',
  'EnumDeclaration',
  'FunctionDeclaration',
  'ImportEqualsDeclaration',
  'InterfaceDeclaration',
  'ModuleDeclaration',
  'TypeAliasDeclaration',
  'VariableDeclaration',
  'VariableStatement',
])
/** The kinds ts-morph gives `isAsync()` (its `AsyncableNode`s). */
const ASYNCABLE = new Set([
  'ArrowFunction',
  'FunctionDeclaration',
  'FunctionExpression',
  'MethodDeclaration',
])
/** The kinds ts-morph gives `getScope()` defaulting to `public` (its `ScopedNode`s). */
const SCOPED = new Set([
  'Constructor',
  'GetAccessor',
  'MethodDeclaration',
  'PropertyDeclaration',
  'SetAccessor',
])
/** The scopes a modifier writes, and the JSDoc tag that writes it in JavaScript, in the order `getScope()` reads them. */
const WRITTEN_SCOPES = [
  ['PrivateKeyword', 'JSDocPrivateTag', 'private'],
  ['ProtectedKeyword', 'JSDocProtectedTag', 'protected'],
  ['PublicKeyword', 'JSDocPublicTag', 'public'],
] as const
/** The kinds ts-morph gives `hasDeclareKeyword()` (its `AmbientableNode`s). */
const AMBIENTABLE = new Set([
  'ClassDeclaration',
  'EnumDeclaration',
  'FunctionDeclaration',
  'InterfaceDeclaration',
  'ModuleDeclaration',
  'PropertyDeclaration',
  'TypeAliasDeclaration',
  'VariableStatement',
])
/** The kinds whose modifiers the engine names no role for, and whose first list can be nothing else. */
const MODIFIERS_LEAD = new Set([
  'ConstructorType',
  'ImportEqualsDeclaration',
  'IndexSignature',
  'ModuleDeclaration',
  'TypeParameter',
  'VariableDeclarationList',
])
/** The declarations ts-morph takes for ambient with no `declare`. */
const AMBIENT_ALWAYS = new Set(['InterfaceDeclaration', 'TypeAliasDeclaration'])
/** The nodes a JSDoc comment's words are of, where a link is among them. */
const JSDOC_WORDS = new Set(['JSDocText', 'JSDocLink', 'JSDocLinkCode', 'JSDocLinkPlain'])
/** The bodies a namespace or a static block holds, as the walk's last child. */
const WALK_BODIES = new Set(['ModuleBlock', 'ModuleDeclaration', 'Block'])
/** What a statement list holds that is no statement: ts-morph's comment nodes, JSDoc, commas. */
const NOT_ELEMENTS = new Set([
  'SingleLineCommentTrivia',
  'MultiLineCommentTrivia',
  'JSDoc',
  'CommaToken',
])

/** The roles of statements and expressions: blocks, clauses, branches, declarations, templates. */
class NodeStatements extends NodeOperands {
  /** ts-morph's `Node.getTryBlock()`, as the native view answers it. */
  getTryBlock(): NodeView | undefined {
    return this.one('getTryBlock', 'tryBlock')
  }
  /** ts-morph's `Node.getCatchClause()`, as the native view answers it. */
  getCatchClause(): NodeView | undefined {
    return this.one('getCatchClause', 'catchClause')
  }
  /** ts-morph's `Node.getFinallyBlock()`, as the native view answers it. */
  getFinallyBlock(): NodeView | undefined {
    return this.one('getFinallyBlock', 'finallyBlock')
  }
  /** ts-morph's `Node.getVariableDeclaration()`, as the native view answers it. */
  getVariableDeclaration(): NodeView | undefined {
    return this.one('getVariableDeclaration', 'variableDeclaration')
  }
  /** ts-morph's `Node.getBlock()`, as the native view answers it. */
  getBlock(): NodeView | undefined {
    return this.one('getBlock', 'block')
  }
  /** ts-morph's `Node.getThenStatement()`, as the native view answers it. */
  getThenStatement(): NodeView | undefined {
    return this.one('getThenStatement', 'thenStatement')
  }
  /** ts-morph's `Node.getElseStatement()`, as the native view answers it. */
  getElseStatement(): NodeView | undefined {
    return this.one('getElseStatement', 'elseStatement')
  }
  /** ts-morph's `Node.getImportClause()`, as the native view answers it. */
  getImportClause(): NodeView | undefined {
    return this.one('getImportClause', 'importClause')
  }
  /** ts-morph's `Node.getCaseBlock()`, as the native view answers it. */
  getCaseBlock(): NodeView | undefined {
    return this.one('getCaseBlock', 'caseBlock')
  }
  /** ts-morph's `Node.getClauses()`, as the native view answers it. */
  getClauses(): NodeView[] {
    return this.many('getClauses', 'clauses')
  }
  /** ts-morph's `Node.getCondition()`, as the native view answers it. */
  getCondition(): NodeView | undefined {
    return this.one('getCondition', 'condition')
  }
  /** ts-morph's `Node.getWhenTrue()`, as the native view answers it. */
  getWhenTrue(): NodeView | undefined {
    return this.one('getWhenTrue', 'whenTrue')
  }
  /** ts-morph's `Node.getWhenFalse()`, as the native view answers it. */
  getWhenFalse(): NodeView | undefined {
    return this.one('getWhenFalse', 'whenFalse')
  }
  /** ts-morph's `Node.getOperand()`, as the native view answers it. */
  getOperand(): NodeView | undefined {
    return this.one('getOperand', 'operand')
  }
  /** ts-morph's `Node.getDeclarationList()`, as the native view answers it. */
  getDeclarationList(): NodeView | undefined {
    return this.one('getDeclarationList', 'declarationList')
  }
  /** A variable statement's declarations are its list's (`VariableStatement.getDeclarations()`). */
  getDeclarations(): NodeView[] {
    if (this.getKindName() === 'VariableStatement')
      return this.getDeclarationList()?.getDeclarations() ?? []
    return this.many('getDeclarations', 'declarations')
  }
  /** ts-morph's `Node.getStatement()`, as the native view answers it. */
  getStatement(): NodeView | undefined {
    return this.one('getStatement', 'statement')
  }
  /** ts-morph's `Node.getIncrementor()`, as the native view answers it. */
  getIncrementor(): NodeView | undefined {
    return this.one('getIncrementor', 'incrementor')
  }
  /** ts-morph's `Node.getTag()`, as the native view answers it. */
  getTag(): NodeView | undefined {
    return this.one('getTag', 'tag')
  }
  /** ts-morph's `Node.getTemplate()`, as the native view answers it. */
  getTemplate(): NodeView | undefined {
    return this.one('getTemplate', 'template')
  }
}

/** JSX's roles and initializers. */
class NodeParts extends NodeStatements {
  /** ts-morph's `Node.getLabel()`, as the native view answers it. */
  getLabel(): NodeView | undefined {
    return this.one('getLabel', 'label')
  }
  /** ts-morph's `Node.getOpeningElement()`, as the native view answers it. */
  getOpeningElement(): NodeView | undefined {
    return this.one('getOpeningElement', 'openingElement')
  }
  /** ts-morph's `Node.getClosingElement()`, as the native view answers it. */
  getClosingElement(): NodeView | undefined {
    return this.one('getClosingElement', 'closingElement')
  }
  /** ts-morph's `Node.getJsxChildren()`, as the native view answers it. */
  getJsxChildren(): NodeView[] {
    return this.many('getJsxChildren', 'jsxChildren')
  }
  /** ts-morph's `Node.getTagNameNode()`, as the native view answers it. */
  getTagNameNode(): NodeView | undefined {
    return this.one('getTagNameNode', 'tagName')
  }
  /** An opening tag's attributes: its attributes node's properties (`JsxOpeningElement.getAttributes()`). */
  getAttributes(): NodeView[] {
    return this.one('getAttributes', 'attributes')?.many('getAttributes', 'properties') ?? []
  }
  /** ts-morph's `Node.getInitializerIfKind()`, as the native view answers it. */
  getInitializerIfKind(kind: number): NodeView | undefined {
    this._file.kinds.crossed(kind, 'getInitializerIfKind')
    const i = this.getInitializer()
    return i !== undefined && kindOf(i) === kind ? i : undefined
  }
  /** ts-morph's `Node.getInitializerIfKindOrThrow()`, as the native view answers it. */
  getInitializerIfKindOrThrow(kind: number): NodeView {
    const i = this.getInitializerIfKind(kind)
    if (i === undefined)
      throw invalidOperation(
        `Expected to find an initializer of kind ${kindNamed(this._file.kinds.table, kind)}.`,
      )
    return i
  }
}

/** Class members, modifiers, module specifiers and literals. */
class NodeModifiers extends NodeParts {
  /**
   * A class's members as ts-morph's `getMembers()` gives them: methods, properties, accessors,
   * constructors and static blocks; outside an ambient context, a method or constructor with no
   * body (an overload signature) only when abstract (`getAllMembers`, `isSupportedClassMember`).
   */
  getMembers(): NodeView[] {
    const all = this.many('getMembers', 'members')
    const kind = this.getKindName()
    if (kind !== 'ClassDeclaration' && kind !== 'ClassExpression') return all
    const ambient = this.ambient()
    return all.filter((m) => {
      const k = m.getKindName()
      if (!CLASS_MEMBERS.has(k)) return false
      if (ambient || (k !== 'MethodDeclaration' && k !== 'Constructor')) return true
      return (
        m.getBody() !== undefined ||
        (k === 'MethodDeclaration' && m.hasModifierNamed('AbstractKeyword'))
      )
    })
  }
  /** The node's modifier keywords: the list its first child is (after its JSDoc), where that holds modifiers. */
  private modifierKinds(): string[] {
    return this.leadingList().map((c) => this._file.kindName(c))
  }
  /** The nodes of the list that is the node's first child, its JSDoc left out; none where that is no list. */
  private leadingList(): number[] {
    const first = this._file.children(this._i).find((c) => this._file.kindName(c) !== 'JSDoc')
    if (first === undefined || this._file.kindName(first) !== 'SyntaxList') return []
    return this._file.children(first)
  }
  /** The node's modifiers, decorators included, as TypeScript 5's `modifiers` holds them. */
  getModifiers(): NodeView[] {
    if (MODIFIERS_LEAD.has(this.getKindName()))
      return this.leadingList().map((c) => this._file.node(c))
    return this.many('getModifiers', 'modifiers')
  }
  /** ts-morph's `Node.getDecorators()`, as the native view answers it. */
  getDecorators(): NodeView[] {
    return this.getModifiers().filter((m) => m.getKindName() === 'Decorator')
  }
  /** ts-morph's `Node.hasModifierNamed()`, as the native view answers it. */
  hasModifierNamed(kind: string): boolean {
    return this.modifierKinds().includes(kind)
  }
  /** ts-morph's `ModifierableNode.hasModifier()`: a modifier of this text (`'static'`), or of this kind. */
  hasModifier(textOrKind: string | number): boolean {
    if (typeof textOrKind === 'string')
      return this.getModifiers().some((m) => m.getText() === textOrKind)
    this._file.kinds.crossed(textOrKind, 'hasModifier')
    return this.getModifiers().some((m) => kindOf(m) === textOrKind)
  }
  /** ts-morph's `ModifierableNode.getFirstModifierByKind()`, as the native view answers it. */
  getFirstModifierByKind(kind: number): NodeView | undefined {
    this._file.kinds.crossed(kind, 'getFirstModifierByKind')
    return this.getModifiers().find((m) => kindOf(m) === kind)
  }
  /** ts-morph's `ModifierableNode.getFirstModifierByKindOrThrow()`, as the native view answers it. */
  getFirstModifierByKindOrThrow(kind: number, message?: Message): NodeView {
    return orThrow(
      this.getFirstModifierByKind(kind),
      message,
      () => `Expected a modifier of syntax kind: ${kindNamed(this._file.kinds.table, kind)}`,
    )
  }
  /** The first modifier of the kind named so. */
  protected keyword(kind: string): NodeView | undefined {
    return this.getModifiers().find((m) => m.getKindName() === kind)
  }
  /**
   * ts-morph's `AbstractableNode.isAbstract()`: an `abstract` among the node's modifiers, of the
   * kinds ts-morph gives the method; of any other kind refused by name, where ts-morph has no such
   * method (finding 5512).
   */
  isAbstract(): boolean {
    if (!ABSTRACTABLE.has(this.getKindName()))
      this.refuse('isAbstract', `not a method of a ${this.getKindName()}`)
    return this.hasModifierNamed('AbstractKeyword')
  }
  /**
   * TypeScript's ambient context, as ts-morph reads it: a declaration file, or a `declare`, an
   * interface or a type alias, the node itself or around it.
   */
  protected ambient(): boolean {
    if (isDeclarationFileName(this._file.data.path)) return true
    const declares = (n: NodeModifiers): boolean =>
      n.hasModifierNamed('DeclareKeyword') || AMBIENT_ALWAYS.has(n.getKindName())
    if (declares(this)) return true
    for (let n = this.getParent(); n !== undefined; n = n.getParent()) if (declares(n)) return true
    return false
  }
  /** ts-morph's `Node.getModuleSpecifier()`, as the native view answers it. */
  getModuleSpecifier(): NodeView | undefined {
    return this.one('getModuleSpecifier', 'moduleSpecifier')
  }
  /** ts-morph's `Node.getModuleSpecifierValue()`, as the native view answers it. */
  getModuleSpecifierValue(): string | undefined {
    return this.getModuleSpecifier()?.getLiteralText()
  }
  /**
   * ts-morph's `getModuleSpecifierSourceFile()`: the source file the specifier's symbol is declared
   * by, from TypeScript's checker (decision 4344); a file this handle holds no view of is asked of
   * the engine (`ViewWanted`).
   */
  getModuleSpecifierSourceFile(): NodeView | undefined {
    const kind = this.getKindName()
    if (kind !== 'ImportDeclaration' && kind !== 'ExportDeclaration')
      this.refuse(
        'getModuleSpecifierSourceFile',
        'the native view does not answer this method of a ' + kind,
      )
    const specifier = this.getModuleSpecifier()
    if (specifier === undefined) return undefined
    return specifier.checked('getModuleSpecifierSourceFile', (c, n) =>
      c.moduleSourceFile(n, 'getModuleSpecifierSourceFile'),
    )
  }
  /** ts-morph's `Node.getModuleSpecifierSourceFileOrThrow()`, as the native view answers it. */
  getModuleSpecifierSourceFileOrThrow(message?: string): NodeView {
    const sf = this.getModuleSpecifierSourceFile()
    if (sf === undefined)
      throw invalidOperation(message ?? `A module specifier source file was expected.`)
    return sf
  }
  /** ts-morph's `Node.getLiteralText()`, as the native view answers it. */
  getLiteralText(): string {
    const name = this.getKindName()
    if (
      ![
        'StringLiteral',
        'NoSubstitutionTemplateLiteral',
        'TemplateHead',
        'TemplateMiddle',
        'TemplateTail',
      ].includes(name)
    ) {
      this.refuse(
        'getLiteralText',
        'the native view reads the text of string and template literals only',
      )
    }
    const v = this._file.data.lit[String(this._i)]
    if (typeof v !== 'string') this.refuse('getLiteralText', 'a literal the engine has no text for')
    return v
  }
  /** ts-morph's `Node.getLiteralValue()`, as the native view answers it. */
  getLiteralValue(): string {
    const name = this.getKindName()
    if (name !== 'StringLiteral' && name !== 'NoSubstitutionTemplateLiteral') {
      this.refuse('getLiteralValue', 'the native view reads the value of string literals only')
    }
    return this.getLiteralText()
  }
}

/** A class's and a file's members, by kind. */
class NodeMembers extends NodeModifiers {
  // A class's and a file's members by kind.
  /** ts-morph's `Node.getProperties()`, as the native view answers it. */
  getProperties(): NodeView[] {
    const kind = this.getKindName()
    // A class's are its property declarations (`ClassLikeDeclarationBase.getProperties()`).
    if (kind === 'ClassDeclaration' || kind === 'ClassExpression')
      return this.getMembers().filter((m) => m.getKindName() === 'PropertyDeclaration')
    return this.many('getProperties', 'properties')
  }
  /** ts-morph's `Node.getMethods()`, as the native view answers it. */
  getMethods(): NodeView[] {
    return this.getMembers().filter((m) => m.getKindName() === 'MethodDeclaration')
  }
  /** ts-morph's `Node.getConstructors()`, as the native view answers it. */
  getConstructors(): NodeView[] {
    return this.getMembers().filter((m) => m.getKindName() === 'Constructor')
  }
  /**
   * ts-morph leaves an overload signature out (a declaration with no body, implemented by a later
   * one of its name): measured for a file's functions; a class's overloads are refused, unmeasured.
   */
  private noOverloads(method: string, list: NodeView[], measured: boolean): NodeView[] {
    const key = (n: NodeView): string =>
      n.getKindName() === 'Constructor' ? 'constructor' : (n.getName() ?? '')
    const out = list.filter(
      (n, at) =>
        n.getBody() !== undefined ||
        !list.slice(at + 1).some((m) => key(m) === key(n) && m.getBody() !== undefined),
    )
    if (out.length !== list.length && !measured)
      this.refuse(method, 'a class with overload signatures is not read by the native view yet')
    return out
  }
  /** ts-morph's `Node.getProperty()`, as the native view answers it. */
  getProperty(name: string): NodeView | undefined {
    const pool =
      this.getKindName() === 'ObjectLiteralExpression'
        ? this.getProperties()
        : this.getMembers().filter((m) => m.getKindName() === 'PropertyDeclaration')
    return pool.find((p) => p.getName() === name)
  }
  /** ts-morph's `Node.getHeritageClauses()`, as the native view answers it. */
  getHeritageClauses(): NodeView[] {
    return this.many('getHeritageClauses', 'heritageClauses')
  }
  /** ts-morph's `Node.getExtends()`, as the native view answers it. */
  getExtends(): NodeView | undefined {
    const clause = this.getHeritageClauses().find(
      (h) => h.one('getToken', 'token')?.getKindName() === 'ExtendsKeyword',
    )
    return clause?.many('getTypeNodes', 'types')[0]
  }
  /** ts-morph's `SourceFile.getClasses()`, as the native view answers it. */
  getClasses(): NodeView[] {
    return this.statementsOf('getClasses', 'ClassDeclaration')
  }
  /**
   * ts-morph's `SourceFile.getClass(nameOrFindFunction)`, as the native view answers it: the first
   * of `getClasses()` named so (one with a name node, ts-morph's `nodeHasName`), or that the
   * function finds (finding 4345: an adopter's own test reads a file `project()` gives it so).
   */
  getClass(nameOrFind: string | ((c: NodeView) => boolean)): NodeView | undefined {
    const classes = this.getClasses()
    if (typeof nameOrFind !== 'string') return classes.find(nameOrFind)
    return classes.find((c) => c.getNameNode() !== undefined && c.getName() === nameOrFind)
  }
  /** ts-morph's `SourceFile.getFunctions()`, as the native view answers it. */
  getFunctions(): NodeView[] {
    return this.noOverloads(
      'getFunctions',
      this.statementsOf('getFunctions', 'FunctionDeclaration'),
      true,
    )
  }
  /** ts-morph's `SourceFile.getImportDeclarations()`, as the native view answers it. */
  getImportDeclarations(): NodeView[] {
    return this.statementsOf('getImportDeclarations', 'ImportDeclaration')
  }
  /** ts-morph's `SourceFile.getExportDeclarations()`, as the native view answers it (finding 4791). */
  getExportDeclarations(): NodeView[] {
    return this.statementsOf('getExportDeclarations', 'ExportDeclaration')
  }
  /**
   * The statements of `kind` of a node ts-morph gives `StatementedNode`'s methods (`getClasses()`,
   * `getFunctions()`: any of them, finding 5551); a module's imports and exports, a source file's.
   */
  private statementsOf(method: string, kind: string): NodeView[] {
    const statemented =
      kind === 'ImportDeclaration' || kind === 'ExportDeclaration'
        ? this.getKindName() === 'SourceFile'
        : STATEMENTED.has(this.getKindName())
    if (!statemented) this.refuse(method, "the native view reads a source file's statements only")
    return this.getStatements().filter((s) => s.getKindName() === kind)
  }
}

/** Variable statements, accessors, and what a declaration's modifiers say: exported, async, its scope, ambient. */
class NodeDeclarations extends NodeMembers {
  /** ts-morph's `StatementedNode.getVariableStatements()`: the statements that are variable statements (finding 5551). */
  getVariableStatements(): NodeView[] {
    if (!STATEMENTED.has(this.getKindName()))
      this.refuse('getVariableStatements', `not a method of a ${this.getKindName()}`)
    return this.getStatements().filter((s) => s.getKindName() === 'VariableStatement')
  }
  /** ts-morph's `StatementedNode.getVariableDeclarations()`: each variable statement's declarations, in order (finding 5551). */
  getVariableDeclarations(): NodeView[] {
    if (!STATEMENTED.has(this.getKindName()))
      this.refuse('getVariableDeclarations', `not a method of a ${this.getKindName()}`)
    return this.getVariableStatements().flatMap((s) => s.getDeclarations())
  }
  /**
   * ts-morph's `VariableDeclaration.getVariableStatement()`: its list's parent where that is a
   * variable statement; and `StatementedNode.getVariableStatement(nameOrFindFunction)`: the first
   * variable statement that declares the name or that the function finds (finding 5551).
   */
  getVariableStatement(nameOrFind?: string | ((s: NodeView) => boolean)): NodeView | undefined {
    if (this.getKindName() === 'VariableDeclaration') {
      const grandParent = this.getParentOrThrow().getParentOrThrow()
      return grandParent.getKindName() === 'VariableStatement' ? grandParent : undefined
    }
    if (!STATEMENTED.has(this.getKindName()))
      this.refuse('getVariableStatement', `not a method of a ${this.getKindName()}`)
    const statements = this.getVariableStatements()
    if (typeof nameOrFind === 'string')
      return statements.find((s) =>
        s.getDeclarations().some((d) => bindsName(d.getNameNode(), nameOrFind)),
      )
    // ts-morph hands what is not a name to `Array.prototype.find`, which throws for no function.
    if (typeof nameOrFind !== 'function')
      throw new TypeError(`${String(nameOrFind)} is not a function`)
    return statements.find(nameOrFind)
  }
  /**
   * ts-morph's `getGetAccessors()`: a class's get accessors among `getMembers()`, an interface's or
   * a type literal's among its members, read off the walk (finding 5551).
   */
  getGetAccessors(): NodeView[] {
    return this.accessorsOf('getGetAccessors', 'GetAccessor')
  }
  /** ts-morph's `getSetAccessors()`: as {@link getGetAccessors}, the set accessors (findings 5550, 5551). */
  getSetAccessors(): NodeView[] {
    return this.accessorsOf('getSetAccessors', 'SetAccessor')
  }
  private accessorsOf(method: string, kind: string): NodeView[] {
    const own = this.getKindName()
    if (own === 'InterfaceDeclaration' || own === 'TypeLiteral')
      return this.walkElements('OpenBraceToken').filter((m) => m.getKindName() === kind)
    if (own !== 'ClassDeclaration' && own !== 'ClassExpression')
      this.refuse(method, `not a method of a ${own}`)
    return this.getMembers().filter((m) => m.getKindName() === kind)
  }
  /**
   * ts-morph's `ExportableNode.isExported()`: written `export` (a variable declaration: its
   * statement), else whether the source file's symbol exports the node's symbol or an alias of it,
   * from TypeScript's checker (decision 4344). A variable statement has no symbol: not exported
   * unless written so (finding 5551).
   */
  isExported(): boolean {
    const kind = this.getKindName()
    if (!EXPORTABLE.has(kind)) this.refuse('isExported', `not a method of a ${kind}`)
    const holder = kind === 'VariableDeclaration' ? this.getVariableStatement() : this
    if (holder?.hasModifierNamed('ExportKeyword') === true) return true
    if (kind === 'VariableStatement') return false
    return this.checked('isExported', (c, n) => c.exportedBySymbol(n))
  }
  /** ts-morph's `AsyncableNode.isAsync()`: an `async` among the node's modifiers (finding 5551). */
  isAsync(): boolean {
    if (!ASYNCABLE.has(this.getKindName()))
      this.refuse('isAsync', `not a method of a ${this.getKindName()}`)
    return this.hasModifierNamed('AsyncKeyword')
  }
  /**
   * ts-morph's `getScope()`: `private`, `protected` or `public` as the node's modifiers say; with
   * none, a class member's is `public` (`ScopedNode`), a parameter's none unless it is `readonly`
   * (`ScopeableNode`). In a JavaScript file a member's own JSDoc tags count as its modifiers
   * (`@private`, `@protected`, `@public`), as TypeScript's effective modifier flags read them
   * (finding 5551).
   */
  getScope(): 'public' | 'protected' | 'private' | undefined {
    const kind = this.getKindName()
    if (!SCOPED.has(kind) && kind !== 'Parameter')
      this.refuse('getScope', `not a method of a ${kind}`)
    const written = this.writtenScope(kind)
    if (written !== undefined) return written
    if (kind === 'Parameter') return this.hasModifierNamed('ReadonlyKeyword') ? 'public' : undefined
    return 'public'
  }
  /** The scope the node's modifiers write, in that order; in JavaScript a member's own JSDoc tags too. */
  protected writtenScope(kind: string): 'public' | 'protected' | 'private' | undefined {
    const tagged = (tag: string): boolean =>
      kind !== 'Parameter' && /\.[cm]?jsx?$/.test(this._file.data.path) && this.jsDocTagged(tag)
    for (const [keyword, tag, scope] of WRITTEN_SCOPES)
      if (this.hasModifierNamed(keyword) || tagged(tag)) return scope
    return undefined
  }
  /** Whether a JSDoc comment of the node's own holds a tag of this kind. */
  private jsDocTagged(tag: string): boolean {
    const f = this._file
    return f.children(this._i).some((d) => {
      if (f.kindName(d) !== 'JSDoc') return false
      for (let j = d + 1; j < f.end(d); j++) if (f.kindName(j) === tag) return true
      return false
    })
  }
  /** ts-morph's `AmbientableNode.hasDeclareKeyword()`: a `declare` among the node's modifiers (finding 5551). */
  hasDeclareKeyword(): boolean {
    if (!AMBIENTABLE.has(this.getKindName()))
      this.refuse('hasDeclareKeyword', `not a method of a ${this.getKindName()}`)
    return this.hasModifierNamed('DeclareKeyword')
  }
}

/**
 * The modifiers of a class's member and of a parameter one by one, each as ts-morph asks it (bug 1274).
 * A kind whose ts-morph node lacks a method has none here either ({@link kindOfView}).
 */
class NodeMemberKeywords extends NodeDeclarations {
  /** ts-morph's `isStatic()`: a member's `static`, and any static block. */
  isStatic(): boolean {
    if (this.getKindName() === 'ClassStaticBlockDeclaration') return true
    return this.hasModifierNamed('StaticKeyword')
  }
  /** ts-morph's `StaticableNode.getStaticKeyword()`. */
  getStaticKeyword(): NodeView | undefined {
    return this.keyword('StaticKeyword')
  }
  /** ts-morph's `StaticableNode.getStaticKeywordOrThrow()`. */
  getStaticKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getStaticKeyword(), message, 'Expected to find a static keyword.')
  }
  /** ts-morph's `ReadonlyableNode.isReadonly()`. */
  isReadonly(): boolean {
    return this.hasModifierNamed('ReadonlyKeyword')
  }
  /** ts-morph's `ReadonlyableNode.getReadonlyKeyword()`. */
  getReadonlyKeyword(): NodeView | undefined {
    return this.keyword('ReadonlyKeyword')
  }
  /** ts-morph's `ReadonlyableNode.getReadonlyKeywordOrThrow()`. */
  getReadonlyKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getReadonlyKeyword(), message, 'Expected to find a readonly keyword.')
  }
  /** ts-morph's `AbstractableNode.getAbstractKeyword()`. */
  getAbstractKeyword(): NodeView | undefined {
    return this.keyword('AbstractKeyword')
  }
  /** ts-morph's `AbstractableNode.getAbstractKeywordOrThrow()`. */
  getAbstractKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getAbstractKeyword(), message, 'Expected to find an abstract keyword.')
  }
  /** ts-morph's `OverrideableNode.hasOverrideKeyword()`. */
  hasOverrideKeyword(): boolean {
    return this.hasModifierNamed('OverrideKeyword')
  }
  /** ts-morph's `OverrideableNode.getOverrideKeyword()`. */
  getOverrideKeyword(): NodeView | undefined {
    return this.keyword('OverrideKeyword')
  }
  /** ts-morph's `OverrideableNode.getOverrideKeywordOrThrow()`. */
  getOverrideKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getOverrideKeyword(), message, 'Expected to find an override keyword.')
  }
  /** ts-morph's `PropertyDeclaration.hasAccessorKeyword()`. */
  hasAccessorKeyword(): boolean {
    return this.hasModifierNamed('AccessorKeyword')
  }
  /** ts-morph's `hasScopeKeyword()`: a scope written, by a modifier or by a JavaScript member's JSDoc tag. */
  hasScopeKeyword(): boolean {
    return this.writtenScope(this.getKindName()) !== undefined
  }
  /** ts-morph's `ScopeableNode.getScopeKeyword()`, a parameter's. */
  getScopeKeyword(): NodeView | undefined {
    return this.getModifiers().find((m) =>
      WRITTEN_SCOPES.some(([keyword]) => keyword === m.getKindName()),
    )
  }
  /** ts-morph's `ParameterDeclaration.isParameterProperty()`: a scope, `readonly` or `override` makes it one. */
  isParameterProperty(): boolean {
    return this.getScope() !== undefined || this.isReadonly() || this.hasOverrideKeyword()
  }
}

/** The modifiers any declaration may have one by one: `async`, `declare`, `export` and `default` (bug 1274). */
class NodeKeywords extends NodeMemberKeywords {
  /** ts-morph's `AsyncableNode.getAsyncKeyword()`. */
  getAsyncKeyword(): NodeView | undefined {
    return this.keyword('AsyncKeyword')
  }
  /** ts-morph's `AsyncableNode.getAsyncKeywordOrThrow()`. */
  getAsyncKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getAsyncKeyword(), message, 'Expected to find an async keyword.')
  }
  /** ts-morph's `AmbientableNode.getDeclareKeyword()`. */
  getDeclareKeyword(): NodeView | undefined {
    return this.keyword('DeclareKeyword')
  }
  /** ts-morph's `AmbientableNode.getDeclareKeywordOrThrow()`. */
  getDeclareKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getDeclareKeyword(), message, 'Expected to find a declare keyword.')
  }
  /** ts-morph's `AmbientableNode.isAmbient()`: written so, or in what is. */
  isAmbient(): boolean {
    return this.ambient()
  }
  /** What holds the node's `export` and `default`: a variable declaration's statement, as ts-morph reads them. */
  private exported(kind: string): NodeView | undefined {
    return this.getKindName() === 'VariableDeclaration'
      ? this.getVariableStatement()?.keyword(kind)
      : this.keyword(kind)
  }
  /** ts-morph's `ExportGetableNode.hasExportKeyword()`. */
  hasExportKeyword(): boolean {
    return this.exported('ExportKeyword') !== undefined
  }
  /** ts-morph's `ExportGetableNode.getExportKeyword()`. */
  getExportKeyword(): NodeView | undefined {
    return this.exported('ExportKeyword')
  }
  /** ts-morph's `ExportGetableNode.getExportKeywordOrThrow()`. */
  getExportKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getExportKeyword(), message, 'Expected to find an export keyword.')
  }
  /** ts-morph's `ExportGetableNode.hasDefaultKeyword()`. */
  hasDefaultKeyword(): boolean {
    return this.exported('DefaultKeyword') !== undefined
  }
  /** ts-morph's `ExportGetableNode.getDefaultKeyword()`. */
  getDefaultKeyword(): NodeView | undefined {
    return this.exported('DefaultKeyword')
  }
  /** ts-morph's `ExportGetableNode.getDefaultKeywordOrThrow()`. */
  getDefaultKeywordOrThrow(message?: Message): NodeView {
    return orThrow(this.getDefaultKeyword(), message, 'Expected to find a default keyword.')
  }
}

/** A node's JSDoc comments, and what a comment and a tag of it say (bug 1274). */
class NodeJsDoc extends NodeKeywords {
  /** ts-morph's `JSDocableNode.getJsDocs()`: the JSDoc comments TypeScript gives the node, in order. */
  getJsDocs(): NodeView[] {
    return this.childrenNamed((kind) => kind === 'JSDoc')
  }
  /** ts-morph's `JSDoc.getTags()`. */
  getTags(): NodeView[] {
    return this.childrenNamed((kind) => /^JSDoc.*Tag$/.test(kind))
  }
  /** ts-morph's `JSDoc.isMultiLine()`. */
  isMultiLine(): boolean {
    return this.getText().includes('\n')
  }
  /** ts-morph's `JSDoc.getInnerText()`. */
  getInnerText(): string {
    return withoutStars(this.getText())
  }
  /** ts-morph's `JSDoc.getDescription()`: what stands before the first tag. */
  getDescription(): string {
    const [first] = this.getTags()
    const { text } = this._file.data
    return descriptionOf(text, this.getStart(), this.getEnd(), first?.getStart())
  }
  /** ts-morph's `getTagNameNode()` of a JSDoc tag, and of a JSX element's. */
  override getTagNameNode(): NodeView | undefined {
    if (!this.getKindName().startsWith('JSDoc')) return super.getTagNameNode()
    const [name] = this.childrenNamed((kind) => kind === 'Identifier')
    return name ?? this.refuse('getTagNameNode', 'a tag the engine read no name of')
  }
  /** ts-morph's `JSDocTag.getTagName()`. */
  getTagName(): string | undefined {
    return this.getTagNameNode()?.getText()
  }
  /** ts-morph's `getComment()` of a comment and of a tag: its text, or its nodes where a link is among them. */
  getComment(): string | NodeView[] | undefined {
    const words = this.words('getComment')
    return words.nodes ? this.childrenNamed((kind) => JSDOC_WORDS.has(kind)) : words.text
  }
  /** ts-morph's `getCommentText()` of a comment and of a tag. */
  getCommentText(): string | undefined {
    return this.words('getCommentText').text
  }
  /** What TypeScript's parser makes of the words of this comment, or of this tag. */
  private words(method: string): Words {
    const isDoc = this.getKindName() === 'JSDoc'
    const doc = isDoc ? this : this.getAncestors().find((a) => a.getKindName() === 'JSDoc')
    const { text } = this._file.data
    const found =
      doc === undefined
        ? undefined
        : wordsOf(text, doc.getStart(), doc.getEnd(), isDoc ? undefined : this.getStart())
    return found ?? this.refuse(method, 'a comment TypeScript reads otherwise when it stands alone')
  }
  /** The node's children in the walk whose kind is one `of` names. */
  private childrenNamed(of: (kind: string) => boolean): NodeView[] {
    const f = this._file
    return f
      .children(this._i)
      .filter((j) => of(f.kindName(j)))
      .map((j) => f.node(j))
  }
}

/** What TypeScript's checker answers of a node, and what a source file answers of its path. */
export class NodeView extends NodeJsDoc {
  // ─── What TypeScript's checker answers (decision 4344) ────
  /** ts-morph's `Node.getType()`, as the native view answers it. */
  getType(): TypeView {
    return this.checked('getType', (c, n) => c.type(c.checker.getTypeAtLocation(n)))
  }
  /**
   * ts-morph's `SourceFile.getExportedDeclarations()`: the engine's answer for a `project()` or a
   * `workspace()`, with no TypeScript program (finding 5160); a project built by hand's program's.
   */
  getExportedDeclarations(): Map<string, NodeView[]> {
    if (this.getKindName() !== 'SourceFile')
      return this.refuse('getExportedDeclarations', `not a method of a ${this.getKindName()}`)
    const views = this._file.owner
    const native = views?.natively()
    if (views !== undefined && native !== undefined) {
      const refuse = (why: string): never => this.refuse('getExportedDeclarations', why)
      views.stillHolds(this._file, refuse)
      return nativeExportedDeclarations(views, this._file.data.path, native, refuse)
    }
    return this.checked('getExportedDeclarations', (c, n) =>
      checkers().exported(c, n, 'getExportedDeclarations'),
    )
  }
  /** ts-morph's `Node.getSymbol()`, as the native view answers it. */
  getSymbol(): SymbolView | undefined {
    return this.checked('getSymbol', (c, n) => c.symbolAt(n))
  }
  /** ts-morph's `Node.getSymbolOrThrow()`, as the native view answers it. */
  getSymbolOrThrow(message?: string): SymbolView {
    const s = this.getSymbol()
    if (s === undefined) throw invalidOperation(message ?? 'Expected to find a symbol.')
    return s
  }
  /** ts-morph's `Node.getBaseClass()`, as the native view answers it. */
  getBaseClass(): NodeView | undefined {
    const kind = this.getKindName()
    if (kind !== 'ClassDeclaration' && kind !== 'ClassExpression')
      this.refuse('getBaseClass', 'the native view does not answer this method of a ' + kind)
    return this.checked('getBaseClass', (c, n) => c.baseClass(n, 'getBaseClass'))
  }
  /** ts-morph's `Node.getBaseClassOrThrow()`, as the native view answers it. */
  getBaseClassOrThrow(message?: string): NodeView {
    const b = this.getBaseClass()
    if (b === undefined)
      throw invalidOperation(
        message ?? `Expected to find the base class of ${this.getName() ?? ''}.`,
      )
    return b
  }
  /** ts-morph's `Node.getBaseTypes()`, as the native view answers it. */
  getBaseTypes(): TypeView[] {
    const kind = this.getKindName()
    if (
      kind !== 'ClassDeclaration' &&
      kind !== 'ClassExpression' &&
      kind !== 'InterfaceDeclaration'
    )
      this.refuse('getBaseTypes', 'the native view does not answer this method of a ' + kind)
    return this.getType().getBaseTypes()
  }
  /** ts-morph's `Node.getReturnType()`, as the native view answers it. */
  getReturnType(): TypeView {
    if (!RETURN_TYPED.has(this.getKindName()))
      this.refuse(
        'getReturnType',
        'the native view does not answer this method of a ' + this.getKindName(),
      )
    return this.checked('getReturnType', (c, n) => c.type(c.returnType(n)))
  }

  // ─── A source file ──────────────────────────────────────
  /**
   * ts-morph's `SourceFile.getLineAndColumnAtPos(pos)`: the 1-based line (the newlines before `pos`)
   * and column (from the line's start, after a newline or a carriage return) of a place in the
   * file's text; a place outside it throws ts-morph's error (finding 5551).
   */
  getLineAndColumnAtPos(pos: number): { line: number; column: number } {
    if (this.getKindName() !== 'SourceFile')
      this.refuse('getLineAndColumnAtPos', `not a method of a ${this.getKindName()}`)
    const text = this.getFullText()
    if (pos < 0 || pos > text.length) throw argumentOutOfRange('pos', pos, [0, text.length])
    let line = 1
    for (let i = 0; i < pos; i++) if (text.charCodeAt(i) === LINE_FEED) line++
    let start = pos
    while (start > 0) {
      const previous = text.charCodeAt(start - 1)
      if (previous === LINE_FEED || previous === CARRIAGE_RETURN) break
      start--
    }
    return { line, column: pos - start + 1 }
  }
  /** ts-morph's `SourceFile.isDeclarationFile()`: TypeScript's reading of the file's name (`.d.ts`, `.d.mts`, `.d.cts`, `.d.<ext>.ts`) (finding 5551). */
  isDeclarationFile(): boolean {
    return isDeclarationFileName(this.getFilePath())
  }
  /** ts-morph's `SourceFile.getFilePath()`, as the native view answers it. */
  getFilePath(): string {
    if (this.getKindName() !== 'SourceFile') this.refuse('getFilePath', 'not a source file')
    return this._file.data.path
  }
  /** ts-morph's `SourceFile.getBaseName()`, as the native view answers it. */
  getBaseName(): string {
    const p = this.getFilePath()
    return p.slice(p.lastIndexOf('/') + 1)
  }
  /** ts-morph's `SourceFile.getBaseNameWithoutExtension()`, as the native view answers it. */
  getBaseNameWithoutExtension(): string {
    const b = this.getBaseName()
    const dot = b.lastIndexOf('.')
    return dot <= 0 ? b : b.slice(0, dot)
  }
  /** ts-morph's `SourceFile.getExtension()`, as the native view answers it. */
  getExtension(): string {
    const b = this.getBaseName()
    for (const ext of ['.d.ts', '.d.mts', '.d.cts']) if (b.endsWith(ext)) return ext
    const dot = b.lastIndexOf('.')
    return dot <= 0 ? '' : b.slice(dot)
  }
}

/**
 * The members ts-morph's node of a kind has (finding 5571): the own members of each prototype on the
 * chain of the class ts-morph wraps a node of that kind in, as stock's nodes are ts-morph's. Read from
 * `ts-morph-shape.ts`, which `scripts/ts-morph-shape.mjs` reads from ts-morph itself (bug 0725:
 * eess-ts loads no ts-morph); a kind it does not name has `Node`'s members, as ts-morph wraps none.
 */
const kindMembers = new Map<string, Set<string>>()
function membersOfKind(kindName: string): Set<string> {
  let names = kindMembers.get(kindName)
  if (names === undefined) {
    names = new Set<string>()
    for (const p of (KINDS[kindName] ?? NODE).split(' '))
      for (const n of (PROTOS[Number(p)] ?? '').split(' ')) if (n !== '') names.add(n)
    kindMembers.set(kindName, names)
  }
  return names
}

/** ts-morph's properties among the members `ts-morph-shape.ts` names: read, not called (bug 0743). */
const properties = new Set(PROPERTIES.split(' '))
const namedIn = (names: ReadonlySet<string>, name: string): MemberIs =>
  names.has(name) ? (properties.has(name) ? 'property' : 'method') : 'absent'

/** The members of ts-morph's `Type`, `Symbol`, `CommentRange` and `Project`, each read once. */
const objectMembers = new Map<string, ReadonlySet<string>>()
/** What ts-morph's object of the class `of` has by `name` (bug 0743). */
export function memberOfObject(of: keyof typeof OBJECTS, name: string): MemberIs {
  let names = objectMembers.get(of)
  if (names === undefined) {
    names = new Set(OBJECTS[of].split(' '))
    objectMembers.set(of, names)
  }
  return namedIn(names, name)
}

/**
 * Each member of ts-morph's `CommentRange` the view does not answer, made on the view's own class to
 * refuse by name (bug 0743): a property when it is read, a method when it is called. A range stands
 * behind no proxy, which could not be cloned (`structuredClone()`), as ts-morph's own can.
 */
for (const name of OBJECTS.CommentRange.split(' ')) {
  if (name in CommentRangeView.prototype) continue
  const is = memberOfObject('CommentRange', name)
  const refuse = (): never => {
    throw new EessViewError(
      `${memberNamed(name, is)} on a CommentRange: the native view does not answer this ${is} (decision 4340)`,
    )
  }
  Object.defineProperty(
    CommentRangeView.prototype,
    name,
    is === 'method' ? { value: refuse } : { get: refuse },
  )
}

linkTo('CommentRange', CommentRangeView.prototype, CommentRangeNamed, (why) => {
  throw new EessViewError(`${CLASS_ASKED} on a CommentRange: ${why}`)
})

/** Every member of every node class ts-morph exports: a view's member outside it is the host's own helper. */
let anyNodeMembers: Set<string> | undefined
function nodeMembers(): Set<string> {
  anyNodeMembers ??= new Set(PROTOS.flatMap((p) => p.split(' ')).filter((n) => n !== ''))
  return anyNodeMembers
}

/**
 * The name of the class ts-morph makes a comment node of, by what holds the comment; any other holder's
 * is a statement's.
 */
const COMMENT_CLASSES: Readonly<Record<string, string>> = {
  ClassDeclaration: 'CommentClassElement',
  ClassExpression: 'CommentClassElement',
  InterfaceDeclaration: 'CommentTypeElement',
  TypeLiteral: 'CommentTypeElement',
  ObjectLiteralExpression: 'CommentObjectLiteralElement',
  EnumDeclaration: 'CommentEnumMember',
}

/** The name of the class ts-morph makes node `i` of `file` of (bug 0748). */
function classNameOfNode(file: FileView, i: number, kindName: string): string {
  if (!kindName.endsWith('CommentTrivia')) return CLASSES[kindName] ?? 'Node'
  return COMMENT_CLASSES[file.kindName(file.data.parent[i] ?? -1)] ?? 'CommentStatement'
}

/** The view's class for each class of ts-morph's nodes, by its name: what `constructor` is while no ts-morph is loaded. */
const namedClasses = new Map<string, typeof NodeView>()
function namedClassOf(className: string): typeof NodeView {
  let cls = namedClasses.get(className)
  if (cls === undefined) {
    cls = class extends NodeView {}
    Object.defineProperty(cls, 'name', { value: className })
    namedClasses.set(className, cls)
  }
  return cls
}

/** The class of the views of one kind and ts-morph class, and the guard they all stand behind. */
interface KindOfView {
  readonly View: typeof NodeView
  readonly guard: ProxyHandler<NodeView>
}

/**
 * The class of a view of a node of `kindName` (finding 5571): `NodeView`, with each member ts-morph's
 * node of that kind lacks, where the view answers it for other kinds, made `undefined` on the class's
 * own prototype, as it is on ts-morph's node (`sf.getName?.()`); the view's own helpers (members no
 * ts-morph node class has) stay. One class per kind, made on the first view of it; a comment's kind has
 * one for each class ts-morph makes its nodes of.
 */
const kindsOfView = new Map<string, Map<string, KindOfView>>()
function kindOfView(kindName: string, className: string): KindOfView {
  let ofKind = kindsOfView.get(kindName)
  if (ofKind === undefined) {
    ofKind = new Map()
    kindsOfView.set(kindName, ofKind)
  }
  let found = ofKind.get(className)
  if (found === undefined) {
    const Named = namedClassOf(className)
    const View = class extends Named {}
    Object.defineProperty(View.prototype, 'constructor', { value: Named })
    const has = membersOfKind(kindName)
    const nodes = nodeMembers()
    for (
      let p: unknown = NodeView.prototype;
      typeof p === 'object' && p !== null && p !== Object.prototype;
      p = Object.getPrototypeOf(p)
    ) {
      for (const m of Object.getOwnPropertyNames(p)) {
        if (m !== 'constructor' && nodes.has(m) && !has.has(m))
          Object.defineProperty(View.prototype, m, {
            value: undefined,
            writable: true,
            configurable: true,
            enumerable: false,
          })
      }
    }
    found = { View, guard: guardOf(kindName, className) }
    ofKind.set(className, found)
  }
  return found
}

/**
 * The guard of the views of a kind (decisions 4340, finding 5571): a member ts-morph's node of the kind
 * has is the view's, or refused by name where the view does not answer it, never `undefined`; a member
 * ts-morph's node of the kind lacks is `undefined`, as on ts-morph's node.
 */
const guardOf = (kindName: string, className: string): ProxyHandler<NodeView> =>
  guard<NodeView>({
    className,
    is: (k) => namedIn(membersOfKind(kindName), k),
    refuse: (k, is, t) => {
      const why = CHECKER.has(k)
        ? "it needs TypeScript's type checker, which the native engine does not run (decision 4340)"
        : `the native view does not answer this ${is} (decision 4340)`
      throw new EessViewError(
        `${memberNamed(k, is)} on a ${t.getKindName()} (${t._file.data.path}): ${why}`,
      )
    },
    refuseClass: (t, why) => refuseOn(t, CLASS_ASKED, why),
  })

/** A node, behind its kind's guard. */
function viewOf(file: FileView, i: number): NodeView {
  const kindName = file.kindName(i)
  const of = kindOfView(kindName, classNameOfNode(file, i, kindName))
  return new Proxy(new of.View(file, i), of.guard)
}

/**
 * eess-ts's `ArchFunction` over a function the engine selected (decision record 4340): `getNode()`
 * is the node eess-ts's own `fromFunctionDeclaration`/`fromMethodDeclaration`/… name, the body and
 * parameters come from the function-like node (`fn`: the arrow of a `const f = () => …`), and the
 * name is the one the engine gives the function in its findings, which is eess-ts's;
 * `getReturnType()` is TypeScript's checker's. What the view cannot answer it refuses by name.
 */
export function viewFunction(
  node: object,
  fn: object | undefined,
  name: string | undefined,
  facts: { exported?: boolean; async?: boolean; scope?: 'public' | 'protected' | 'private' } = {},
): unknown {
  // `node` and `fn` are views, or the caller's own ts-morph nodes where it built the project by
  // hand (`heldNodes`): each method is the node's own, called as eess-ts's `ArchFunction` calls it.
  const refuse = (asked: string, why: string): never => {
    throw new EessViewError(
      `${asked} on the function ${name ?? '<anonymous>'} (${String(callMethod(callMethod(node, 'getSourceFile'), 'getFilePath'))}:${String(callMethod(node, 'getStartLineNumber'))}): ${why}`,
    )
  }
  const target = {
    getName: (): string | undefined => name,
    getSourceFile: (): unknown => callMethod(node, 'getSourceFile'),
    getNode: (): object => node,
    getStartLineNumber: (): unknown => callMethod(node, 'getStartLineNumber'),
    getBody: (): unknown => callMethod(fn, 'getBody'),
    // eess-ts's `ArchFunction.getReturnType()`: the function-like node's, from TypeScript's checker.
    getReturnType: (): unknown =>
      fn === undefined
        ? refuse('getReturnType()', 'a function the native view has no function-like node of')
        : callMethod(fn, 'getReturnType'),
    getParameters: (): unknown =>
      fn === undefined
        ? refuse('getParameters()', 'a function the native view has no function-like node of')
        : callMethod(fn, 'getParameters'),
    isExported: (): boolean =>
      facts.exported === undefined
        ? refuse('isExported()', 'the native view does not read it here')
        : facts.exported,
    getScope: (): 'public' | 'protected' | 'private' =>
      facts.scope === undefined
        ? refuse('getScope()', 'the native view does not read it here')
        : facts.scope,
    isAsync: (): boolean => {
      if (facts.async !== undefined) return facts.async
      const k = callMethod(fn, 'getKindName')
      // An accessor cannot be `async` (bug 0321), nor a constructor.
      if (fn === undefined || k === 'GetAccessor' || k === 'SetAccessor' || k === 'Constructor')
        return false
      return callMethod(fn, 'hasModifierNamed', 'AsyncKeyword') === true
    },
  }
  // Every member of eess-ts's own `ArchFunction` is answered above: any other is none it has, and no
  // ts-morph adds one.
  return target
}

/**
 * The nodes of the kind named `name` under the view `v`, as `getDescendantsOfKind` finds them: by the
 * view's own number for it, which crosses to no caller. Typed as the nodes they stand in for (decision
 * 4340), as an overload, not an `as`.
 */
export function viewDescendantsNamed(v: NodeCore, name: string): tsMorph.Node[]
export function viewDescendantsNamed(v: NodeCore, name: string): unknown[] {
  const kind = v._file.kinds.table[name]
  return isNativeView(v) && typeof kind === 'number' ? v._descendantsOfKind(kind) : []
}

/**
 * Whether `v` is a native view (finding 5320: a view is searched by its own index, having no
 * `getChildAtPos()`): by its mark, as `instanceof` asks for ts-morph's class (bug 0748).
 */
export function isNativeView(v: unknown): v is NodeView {
  return typeof v === 'object' && v !== null && Reflect.get(v, VIEW) === true
}

/**
 * The innermost node under the view `v` of this span and one of `kinds` (none: any but a syntax
 * list), from the view's index of its nodes by span (finding 5320); `undefined` for none, or where
 * `v` is no view. Typed as the node it stands in for (decision 4340), as an overload, not an `as`.
 */
export function viewNodeAt(
  v: tsMorph.Node,
  start: number,
  end: number,
  kinds: readonly string[],
): tsMorph.Node | undefined
export function viewNodeAt(
  v: unknown,
  start: number,
  end: number,
  kinds: readonly string[],
): unknown {
  if (!isNativeView(v)) return undefined
  const j = v._file.innermostIn(v._i, start, end, kinds)
  return j === undefined ? undefined : v._file.node(j)
}

/**
 * A native view as eess-ts's recorded tokens identify the ts-morph node they are asked of
 * (`core/recorded.ts`, finding 5530): its kind, file, span and line, and its name where the view
 * reads one, read off the view without asking what it refuses (a refusal, even one caught, declines
 * the call back it is made in); and its project: the project view its `getProject()` answers for
 * the project its handle names, or the caller's own ts-morph project where that is one it built by
 * hand. `undefined` for anything that is not a native view.
 */
export function viewElementOf(
  v: unknown,
): { node: Record<string, unknown>; project: object | undefined } | undefined {
  if (!isNativeView(v)) return undefined
  const kind = v.getKindName()
  const named =
    NAMED_BY_PROGRAM.has(kind) ||
    kind === 'ModuleDeclaration' ||
    (v._file.data.covered[kind]?.includes('name') === true &&
      (kind !== 'Parameter' || filling(v._file, v._i, 'name').length > 0))
  const name = named ? v.getName() : undefined
  const node = {
    kind,
    file: v._file.data.path,
    pos: v.getPos(),
    start: v.getStart(),
    end: v.getEnd(),
    line: v.getStartLineNumber(),
    ...(typeof name === 'string' ? { name } : {}),
  }
  const views = v._file.owner
  const p = views?.project
  if (views === undefined || p === undefined || p === null) return { node, project: undefined }
  if ('held' in p) return { node, project: heldProjectOf(p.held) }
  return {
    node,
    project: views.projectView((why) => {
      throw new EessViewError(`getProject() on a ${kind} (${v._file.data.path}): ${why}`)
    }),
  }
}

/** The project a call names: where the type checker is built (decision 4344). */
type ProjectData =
  | { tsconfig: string }
  | { tsconfigs: string[] }
  | { held: number }
  | null
  | undefined

/**
 * A project the caller built by hand, in hand: its stand-in (`{ tsConfigPath, _project,
 * getSourceFiles }`) and the ts-morph project its `_project` gave, where that has a `getProgram()`.
 */
interface HeldHand {
  stand: object
  tsm: object | undefined
}

/** Where a plan's `{"held": {"id"}}` holds its project in hand: not enumerable, so never sent or copied. */
const HAND = Symbol('the project built by hand, in hand')

/** A plan's `{"held": {"id"}}` for the project numbered `id`, holding it in hand for as long as the plan (finding 6028). */
export function heldRef(id: number, hand: HeldHand): Record<string, unknown> {
  const ref: Record<string, unknown> = { id }
  Object.defineProperty(ref, HAND, { value: hand, enumerable: false })
  return ref
}

/** The projects built by hand that `refs` (each a `{"held": {"id"}}`) hold in hand, by their numbers. */
export function handsOf(refs: readonly Record<string, unknown>[]): Map<number, HeldHand> {
  const out = new Map<number, HeldHand>()
  for (const ref of refs) {
    const hand: unknown = Reflect.get(ref, HAND)
    const id = ref['id']
    if (
      typeof id === 'number' &&
      isRecord(hand) &&
      typeof hand['stand'] === 'object' &&
      hand['stand'] !== null
    )
      out.set(id, {
        stand: hand['stand'],
        tsm: typeof hand['tsm'] === 'object' && hand['tsm'] !== null ? hand['tsm'] : undefined,
      })
  }
  return out
}

/**
 * The projects built by hand the requests being made, asked and answered now name, innermost last,
 * each by the number its plan names it with: held strongly while the request is (they are its
 * caller's argument), and by nothing once it is done. No project built by hand is named by its
 * number in a table of `WeakRef`s: a `WeakRef` made or read keeps its target until the job ends,
 * so a job that judged many projects (a test runner's file of tests) kept every one of them
 * (finding 6028).
 */
const inHand: ReadonlyMap<number, HeldHand>[] = []

/** `run`, the projects built by hand of `hands` in hand while it runs. */
export function withHeld<T>(hands: ReadonlyMap<number, HeldHand>, run: () => T): T {
  if (hands.size === 0) return run()
  inHand.push(hands)
  try {
    return run()
  } finally {
    inHand.pop()
  }
}

/** The project built by hand numbered `id` that a request being made, asked or answered now holds in hand. */
export function heldHand(id: number): HeldHand | undefined {
  for (let i = inHand.length - 1; i >= 0; i--) {
    const hand = inHand[i]?.get(id)
    if (hand !== undefined) return hand
  }
  return undefined
}

/** The caller's ts-morph project of the project built by hand numbered `id`, where a request now holds it in hand. */
export function heldProjectOf(id: number): object | undefined {
  return heldHand(id)?.tsm
}

/**
 * The number a rule named the ts-morph project the caller built by hand with ({@link holdProject});
 * none where it named none, or more than one stand-in names it (finding 5616).
 */
export function heldIdOf(project: object): number | undefined {
  const ids = numbersOf.get(project)
  return ids?.size === 1 ? ids.keys().next().value : undefined
}

/**
 * A `{"held": {"id"}}` for the ts-morph project `project` the caller built by hand, holding it in
 * hand (with the stand-in that named it), as {@link heldIdOf} numbers it; none where it does not.
 */
export function heldRefOf(project: object): Record<string, unknown> | undefined {
  const ids = numbersOf.get(project)
  if (ids?.size !== 1) return undefined
  const [entry] = ids
  return entry === undefined ? undefined : heldRef(entry[0], { stand: entry[1], tsm: project })
}

/**
 * The numbers each ts-morph project built by hand is named by, each with the stand-in that names
 * it, looked up by the project (no `WeakRef` read, finding 6022): kept while the caller holds the
 * project.
 */
const numbersOf = new WeakMap<object, Map<number, object>>()
/** The ts-morph project each stand-in last named, so a stand-in whose `_project` changed names the old one no more. */
const projectOfStand = new WeakMap<object, object>()

/** Name the ts-morph project `tsm` by `id`, the number of its stand-in `stand`, while the caller holds it. */
export function holdProject(id: number, stand: object, tsm: object): void {
  const was = projectOfStand.get(stand)
  if (was === tsm) return
  if (was !== undefined) numbersOf.get(was)?.delete(id)
  projectOfStand.set(stand, tsm)
  const ids = numbersOf.get(tsm) ?? new Map<number, object>()
  ids.set(id, stand)
  numbersOf.set(tsm, ids)
}

/**
 * What `table` keeps for the project built by hand that `id` names, by the caller's ts-morph project,
 * then `id`: made by `make` over that project on the first ask; none where it is no longer held.
 */
function heldKept<V>(
  table: WeakMap<object, Map<number, V>>,
  id: number,
  make: (tsm: object) => V,
): V | undefined {
  const tsm = heldProjectOf(id)
  if (tsm === undefined) return undefined
  let byId = table.get(tsm)
  if (byId === undefined) {
    byId = new Map()
    table.set(tsm, byId)
  }
  let kept = byId.get(id)
  if (kept === undefined) {
    kept = make(tsm)
    byId.set(id, kept)
  }
  return kept
}

/** What a handle's views hold between calls ({@link Views}' fields, split off so each class stays within eess's class-length rule). */
class ViewsState {
  protected readonly files = new Map<string, FileView>()
  protected readonly checkers = new Map<string, Checker>()
  /**
   * The checkers of the projects built by hand, by the caller's ts-morph project, then the number a
   * plan names it by: each holds that project and its program, so it goes when the caller drops the
   * project, as stock keeps none of it then (finding 6014).
   */
  protected heldCheckers = new WeakMap<object, Map<number, Checker>>()
  /** Each project view a node's `getProject()` answered for a project built by hand, by the caller's ts-morph project, then its number (finding 6014). */
  protected readonly heldViews = new WeakMap<object, Map<number, object>>()
  /**
   * Whether a file was sent again with another text, or every view forgotten ({@link Views.forget}):
   * a program read before may hold the old text.
   */
  protected changed = false
  /**
   * The engine's read the views in hand are of, by its content (spike 0726): a call back's or a
   * selection's (the engine's `content`), or the list's outside any rule. An answer about the
   * project of another read is refused ({@link Views.sameRead}); `undefined` where the engine names
   * none (a project built by hand).
   */
  protected readContent: string | undefined
  get content(): string | undefined {
    return this.readContent
  }
  set content(c: string | undefined) {
    // A project's checker is of the read it was built under: another read of the project drops it,
    // and the next reads the disk again (spike 0726 finding 9). Per project, so a handle that judges
    // two projects in turn keeps each one's.
    const p = this.callProject
    if (c !== undefined && p !== undefined && p !== null && !('held' in p)) {
      const key = projectKey(p)
      const was = this.readByProject.get(key)
      if (was !== undefined && was !== c) {
        this.checkers.delete(key)
        this.changed = true
      }
      this.readByProject.set(key, c)
    }
    this.readContent = c
  }
  /** The content each project's views and checker were last of, by the project's key. */
  protected readonly readByProject = new Map<string, string>()
  /**
   * How each view came: `sent` by the engine with a call back or a selection (it then holds the
   * text the engine judged the call's project on, `Sent::meet`), or asked for, of the read whose
   * content it names; either way the content of the read it came from.
   */
  protected readonly readOf = new Map<string, { content: string | undefined; sent: boolean }>()
  protected outsideRule = false
  /** Whether these are the views of a project's files outside any rule (`getSourceFiles()`). */
  get outside(): boolean {
    return this.outsideRule
  }
  set outside(on: boolean) {
    this.outsideRule = on
  }
  protected callProject: ProjectData
  private handedFiles = new HandedFiles()
  /** The files of the project of the call in progress, as they are handed. */
  get handed(): HandedFiles {
    return this.handedFiles
  }
  /** The project of the call in progress. */
  get project(): ProjectData {
    return this.callProject
  }
  set project(p: ProjectData) {
    this.callProject = p
    this.handedFiles = handedFilesOf(p)
  }
  /** The files a checker named in this call that this handle holds no view of, each with the program's text: asked of the engine. */
  readonly wanted = new Map<string, string>()
  protected inCall = false
  protected fetcher: Fetcher | undefined
  /** Whether a call back is in progress: a file a checker names then is asked for with `wants` unless {@link fetched} has it. */
  get calling(): boolean {
    return this.inCall
  }
  set calling(on: boolean) {
    this.inCall = on
  }
  protected reads: NativeProjectReads | undefined
  /** How the engine is asked what a project's file exports and which files a project holds (finding 5160). */
  get native(): NativeProjectReads | undefined {
    return this.reads
  }
  set native(r: NativeProjectReads | undefined) {
    this.reads = r
  }
  /**
   * How the views a checker names are asked of the engine now (`{"fileViews"}`: read from the disk,
   * or from `texts`, the program's text of a file the disk does not hold, finding 5610).
   */
  get fetch(): Fetcher | undefined {
    return this.fetcher
  }
  set fetch(f: Fetcher | undefined) {
    this.fetcher = f
  }
  /**
   * Forget every view, and the checkers built beside them (spike 0726): the engine says so first,
   * with a call or a selection (`"forget": true`), where the project it judges holds another text of
   * a file it sent these views, and sends again what it hands after.
   */
  forget(): void {
    this.files.clear()
    this.readOf.clear()
    this.checkers.clear()
    this.heldCheckers = new WeakMap()
    this.changed = true
  }
  /** Refuse an answer of the read whose content is `content` where the views in hand are of another. */
  sameRead(content: string | undefined, refuse: (why: string) => never): void {
    if (this.readContent !== undefined && content !== this.readContent) refuse(this.otherRead())
  }
  /** Why an answer of another read is refused: the project changed since the views in hand were read. */
  protected otherRead(): string {
    if (this.outsideRule)
      return 'the project changed on the disk since getSourceFiles() listed it: list its files again'
    return this.inCall
      ? 'the project changed while the rule ran: run the rule again'
      : "the project changed on the disk since the engine read this rule's elements: ask for them again"
  }
}

/**
 * How views are asked of the engine (`{"fileViews"}`), with the call's project where it reads one:
 * the views, the content of the read that served them (a file the read holds is its read's text,
 * spike 0726), and why the engine refused the project, if it did.
 */
type Fetcher = (
  paths: readonly string[],
  texts?: ReadonlyMap<string, string>,
) => { files: FileData[]; content: string | undefined; refused?: string }

/**
 * Each file's view, by path, for the handle that sent it: a file sent again replaces its view. The
 * type checkers built for this handle's projects stay beside them, by tsconfig, and go with them; a
 * file sent again with another text drops them (the program read the disk before), and the next is
 * built over a program of its own, which reads the disk again (finding 4521).
 */
export class Views extends ViewsState {
  /**
   * The project of the call as the engine reads it, where the engine answers its exports and files
   * (a `project()`'s or a `workspace()`'s, with no TypeScript program); none for a project built by
   * hand, whose own program answers.
   */
  natively(): { tsconfig: string } | { tsconfigs: string[] } | undefined {
    const p = this.project
    if (this.native === undefined || p === undefined || p === null || 'held' in p) return undefined
    return p
  }
  /**
   * Refuse an element whose view the handle no longer holds (forgotten, or sent again with another
   * text): it is of an older read than any answer about its project now (spike 0726).
   */
  stillHolds(file: FileView, refuse: (why: string) => never): void {
    // Named for the element, inside a call back too: running the rule again does not renew it.
    if (this.natively() !== undefined && !this.holds(file.data))
      refuse(
        "the project changed on the disk since the engine read this element: ask for the rule's elements again",
      )
  }
  /** Whether this holds the text of the file held as `data`. */
  holds(data: HeldData): boolean {
    return this.files.get(data.path)?.data === data
  }
  /**
   * The views of the files at `paths` that this handle holds none of, or holds one asked for of
   * another read than `content`'s, asked of the engine now, as the read of the call's project holds
   * them; an answer of another read is refused. A view the engine sent is kept: it is of a text the
   * read holds (`Sent::meet`).
   */
  fetchPaths(
    paths: readonly string[],
    content: string | undefined,
    refuse: (why: string) => never,
  ): void {
    const missing = paths.filter((p) => {
      if (!this.files.has(p)) return true
      const from = this.readOf.get(p)
      return from !== undefined && !from.sent && from.content !== content
    })
    if (this.fetcher === undefined || missing.length === 0) return
    const got = this.fetcher(missing)
    if (got.refused !== undefined) refuse(got.refused)
    if (got.content !== content) refuse(this.otherRead())
    for (const data of got.files) this.add(data, { content: got.content, sent: false })
  }
  /** The view of `path` asked of the engine now, as {@link fetchAll} asks it. */
  fetched(path: string, text: string): FileView | undefined {
    this.fetchAll([{ fileName: path, text }])
    return this.files.get(path)
  }
  /**
   * The views of `files` (each the program's path and text) asked of the engine now, together.
   * Inside a call back only a view of the program's text is held: a handle of its own answers while
   * the call's judges, and any other file is left to `wants`, which asks the whole call again
   * (finding 5152).
   */
  fetchAll(files: readonly { fileName: string; text: string }[]): void {
    if (this.fetcher === undefined || files.length === 0) return
    const texts = new Map(files.map((f) => [f.fileName, f.text]))
    const got = this.fetcher([...texts.keys()], texts)
    if (got.refused !== undefined) throw new EessViewError(got.refused)
    if (
      this.readContent !== undefined &&
      got.content !== undefined &&
      got.content !== this.readContent
    )
      throw new EessViewError(this.otherRead())
    for (const data of got.files)
      if (!this.inCall || texts.get(data.path) === data.text)
        this.add(data, { content: got.content, sent: false })
  }
  /**
   * Hold a file's view: as the engine sent it with a call or a selection (`from` left out, of the
   * views' read), or asked for, of the read `from` names; a file sent again with another text drops
   * the checkers.
   */
  add(data: FileData | HeldData, from?: { content: string | undefined; sent: boolean }): void {
    this.readOf.set(data.path, from ?? { content: this.readContent, sent: true })
    const before = this.files.get(data.path)
    if (before !== undefined && before.data.text !== data.text) {
      this.checkers.clear()
      this.heldCheckers = new WeakMap()
      this.changed = true
    }
    const view = this.viewed(data, this.readOf.get(data.path)?.content)
    for (const c of this.checkers.values()) this.share(view, c)
    const held = this.heldChecker()
    if (held !== undefined) this.share(view, held)
    this.files.set(data.path, view)
  }
  /** The project's one view of `data`'s file with this text, whoever handed it before (bug 1144); made where there is none. */
  private viewed(data: FileData | HeldData, content: string | undefined): FileView {
    const { views } = this.handed
    let view = views.get(data.path)
    if (view === undefined || view.data.text !== data.text) {
      view = new FileView(data, this)
      views.set(data.path, view)
    }
    view.handOf(this, content)
    return view
  }
  /**
   * The checker of the call's project built by hand, where one was made. No other project's is
   * reached (finding 6022), and the call's is the one its request holds in hand (finding 6028).
   */
  private heldChecker(): Checker | undefined {
    const p = this.project
    if (p === undefined || p === null || !('held' in p)) return undefined
    const tsm = heldProjectOf(p.held)
    return tsm === undefined ? undefined : this.heldCheckers.get(tsm)?.get(p.held)
  }
  /**
   * The view of `path` the project's functions were handed (a handle's, sent for a rule), held here
   * too without asking the engine again (finding 4345), where this holds none and that one is of the
   * read whose content is `content` (spike 0726). Whether one of another read is there, whose nodes
   * may be the caller's already: its text is to be asked before anything stands in for the file.
   */
  takeKnown(path: string, content: string | undefined): boolean {
    if (this.files.has(path)) return false
    const f = this.handed.views.get(path)
    if (f === undefined) return false
    if (content === undefined || f.content !== content) return true
    this.add(f.data, { content, sent: false })
    return false
  }
  /** The view's text, the program's own where its file there has the same: held once (finding 4523). */
  private share(view: FileView, c: Checker): void {
    const sf = c.program.getSourceFile(view.data.path)
    if (sf !== undefined && sf.text === view.data.text) view.data.text = sf.text
  }
  /** The view of the file at `path`, if this handle was sent one: the project's of the call in progress, of the text another project's call may have brought. */
  file(path: string): FileView | undefined {
    const f = this.files.get(path)
    if (f === undefined || f.among === this.handed) return f
    const from = this.readOf.get(path)
    // Sent for another project's call, a view holds this one's text too (`Sent::meet`).
    const mine = this.viewed(f.data, from?.sent === false ? from.content : this.content)
    this.files.set(path, mine)
    return mine
  }
  /** Each project view a node's `getProject()` answered, by the project the call names. */
  private readonly projectViews = new Map<string, object>()
  /**
   * The project view a node's `getProject()` answers for the project the call names, one per
   * project (ts-morph's project is one object); `refuse` says why there is none.
   */
  projectView(refuse: (why: string) => never): object {
    const p = this.project
    if (p === undefined || p === null) return refuse('the engine named no project for this call')
    const made = (): object =>
      projectViewOf(this, p, () =>
        this.checker((why) => {
          throw new EessViewError(`getCompilerOptions() of the project: ${why}`)
        }),
      )
    const held = 'held' in p ? heldKept(this.heldViews, p.held, made) : undefined
    if (held !== undefined) return held
    const key = projectKey(p)
    let view = this.projectViews.get(key)
    if (view === undefined) {
      view = made()
      this.projectViews.set(key, view)
    }
    return view
  }

  /**
   * The type checker of the project the call names, built on its first read and kept beside the
   * views: a `project()`'s, a `workspace()`'s (finding 4791) or a project the caller built by hand;
   * `refuse` says why there is none.
   */
  checker(refuse: (why: string) => never): Checker {
    const p = this.project
    if (p === undefined || p === null)
      return refuse('the engine named no project for this call, so there is no type checker to ask')
    if ('held' in p)
      // A project the caller built by hand: its own program answers, as stock's reads do, kept
      // while the caller holds the project (finding 6014).
      return (
        heldKept(this.heldCheckers, p.held, (tsm) => {
          const made = checkers().held(projectKey(p), this, tsm)
          for (const view of this.files.values()) this.share(view, made)
          return made
        }) ?? refuse('the project built by hand that this call names is no longer held')
      )
    const key = projectKey(p)
    const kept = this.checkers.get(key)
    if (kept !== undefined) return kept
    const made =
      'tsconfigs' in p
        ? checkers().workspace(p.tsconfigs, this, this.changed)
        : checkers().build(p.tsconfig, this, this.changed)
    this.checkers.set(key, made)
    for (const view of this.files.values()) this.share(view, made)
    return made
  }
  /** The view of node `i` of the file at `path`. */
  node(path: string, i: number): NodeView {
    const f = this.file(path)
    if (f === undefined)
      throw new EessViewError(`the engine named a file it sent no view of: ${path}`)
    return f.node(i)
  }
}

/** A node of TypeScript's own AST, read from a field the compiler API does not type. */
function isCompilerNode(v: unknown): v is ts.Node {
  return (
    isRecord(v) &&
    typeof v['kind'] === 'number' &&
    typeof v['pos'] === 'number' &&
    typeof v['end'] === 'number'
  )
}

/** The kinds whose `getName()` is a clause's name: a specifier's, a namespace's. */
const NAMED_BY_PROGRAM = new Set([
  'ImportSpecifier',
  'ExportSpecifier',
  'NamespaceExport',
  'NamespaceImport',
])

/** The kinds ts-morph answers `isTypeOnly()` for. */
const TYPE_ONLY_KINDS = new Set([
  'ImportDeclaration',
  'ImportClause',
  'ImportSpecifier',
  'ExportDeclaration',
  'ExportSpecifier',
  'ImportEqualsDeclaration',
])

/** How a handle's checkers are made: `Checker.build`, `.workspace` and `.held`, registered by `native-checker.ts`, which imports this module. */
interface CheckerMakers {
  exported: (c: Checker, sf: ts.Node, method: string) => Map<string, NodeView[]>
  build: (tsconfig: string, views: Views, ownProgram: boolean) => Checker
  workspace: (tsconfigs: readonly string[], views: Views, ownProgram: boolean) => Checker
  held: (name: string, views: Views, project: object) => Checker
  options: (tsconfigs: readonly string[]) => ts.CompilerOptions
  /** A checker's program's options, written in the numbering of the adopter's ts-morph (bug 0734). */
  programOptions: (c: Checker) => ts.CompilerOptions
}

/**
 * What the engine answers of a project's files natively (finding 5160): a file's exported
 * declarations, each `[file, kind, start, end]` (UTF-16), and the project's files; a decline is
 * refused by its reason.
 */
interface NativeProjectReads {
  exports: (
    path: string,
    project: object,
    refuse: (why: string) => never,
  ) => { exports: [string, [string, string, number, number][]][]; content: string | undefined }
  files: (
    project: object,
    refuse: (why: string) => never,
  ) => { paths: string[]; content: string | undefined }
}

/** ts-morph's `getExportedDeclarations()` of the file at `path`, as the engine answers it for `views`' handle, each declaration as its view. */
function nativeExportedDeclarations(
  views: Views,
  path: string,
  project: { tsconfig: string } | { tsconfigs: string[] },
  refuse: (why: string) => never,
): Map<string, NodeView[]> {
  const reads = views.native
  if (reads === undefined) return refuse('the engine is not asked here')
  // The exports of the read the views in hand are of, mapped onto that read's views (bug 0727).
  const { exports, content } = reads.exports(path, project, refuse)
  views.sameRead(content, refuse)
  views.fetchPaths([...new Set(exports.flatMap(([, ds]) => ds.map((d) => d[0])))], content, refuse)
  const out = new Map<string, NodeView[]>()
  for (const [name, ds] of exports) {
    out.set(
      name,
      ds.map(([file, kind, start, end]) => {
        const view =
          views.file(file) ??
          refuse(`the engine named a declaration in ${file}, whose view it did not send`)
        const i = kind === 'SourceFile' ? 0 : view.at(kind, start, end)
        return i === undefined
          ? refuse(
              `the engine named a ${kind} at ${file}:${String(start)}-${String(end)} that has no node in its view`,
            )
          : view.node(i)
      }),
    )
  }
  return out
}

/** ts-morph's `Project.getSourceFiles()` of the call's project, as the engine answers it for `views`' handle, each as its view. */
function nativeProjectFiles(
  views: Views,
  project: { tsconfig: string } | { tsconfigs: string[] },
  refuse: (why: string) => never,
): NodeView[] {
  const reads = views.native
  if (reads === undefined) return refuse('the engine is not asked here')
  // The files of the read the views in hand are of, each as that read holds it (bug 0720).
  const { paths, content } = reads.files(project, refuse)
  views.sameRead(content, refuse)
  views.fetchPaths(paths, content, refuse)
  return paths.map((path) =>
    (views.file(path) ?? refuse(`the engine did not send the view of ${path}`)).node(0),
  )
}

/** What a project the engine names is kept by: its tsconfig, its workspace's in one order (a call names them as written, a list sorted), or its number. */
function projectKey(p: NonNullable<ProjectData>): string {
  if ('held' in p) return `(held ${String(p.held)})`
  return 'tsconfig' in p ? p.tsconfig : `(workspace ${[...p.tsconfigs].sort().join(', ')})`
}

/** The tsconfigs of each project view of a `project()` or a `workspace()`, by the view (finding 4345). */
const viewTsconfigs = new WeakMap<object, { tsconfigs: readonly string[]; workspace: boolean }>()

/**
 * The tsconfigs a project view a node's `getProject()` answered stands for, and whether it is a
 * `workspace()`'s, as eess-ts reads a ts-morph project `project()` or `workspace()` made
 * (`loadedTsconfigsOf`, `workspaceTsconfigsOf`); `undefined` for any other object.
 */
export function projectViewTsconfigs(
  project: object,
): { tsconfigs: readonly string[]; workspace: boolean } | undefined {
  return viewTsconfigs.get(project)
}

/** What the project of a native view answers, by ts-morph's names ({@link projectViewOf}). */
class ProjectView {
  static readonly name = 'Project'
  constructor(
    readonly getCompilerOptions: () => unknown,
    readonly getSourceFiles: () => unknown,
  ) {}
}
const projectGuard = guard<ProjectView>({
  className: 'Project',
  is: (k) => memberOfObject('Project', k),
  refuse: (k, is) => {
    throw new EessViewError(
      `${memberNamed(k, is)} on the project of a native view: the native view answers getCompilerOptions() and getSourceFiles() only (decision 4340)`,
    )
  },
  refuseClass: (_, why) => {
    throw new EessViewError(`${CLASS_ASKED} on the project of a native view: ${why}`)
  },
})

/**
 * The project view a node's `getProject()` answers: ts-morph's `Project.getCompilerOptions()`, the
 * options its program was made with (a `project()`'s or a `workspace()`'s as TypeScript reads its
 * tsconfig, with no program built; a project built by hand's, `ofChecker`'s), and its
 * `getSourceFiles()`; every other method refused by name.
 */
function projectViewOf(
  views: Views,
  p: NonNullable<ProjectData>,
  ofChecker: () => Checker,
): object {
  const tsconfigs = 'tsconfig' in p ? [p.tsconfig] : 'tsconfigs' in p ? p.tsconfigs : undefined
  const answers = new ProjectView(
    /** ts-morph's `Project.getCompilerOptions()`: the options its program was made with. */
    () =>
      tsconfigs === undefined
        ? checkers().programOptions(ofChecker())
        : checkers().options(tsconfigs),
    /**
     * ts-morph's `Project.getSourceFiles()`: the project's files, each as its view (finding 4791);
     * the engine's list where it reads the project (finding 5160), else the program's.
     */
    () => {
      const refuse = (why: string): never => {
        throw new EessViewError(`getSourceFiles() on the project of a native view: ${why}`)
      }
      const native = views.natively()
      return native === undefined
        ? ofChecker().sourceFiles('getSourceFiles')
        : nativeProjectFiles(views, native, refuse)
    },
  )
  const view = new Proxy(answers, projectGuard)
  if (tsconfigs !== undefined) viewTsconfigs.set(view, { tsconfigs, workspace: 'tsconfigs' in p })
  return view
}
let makers: CheckerMakers | undefined
/** `native-checker.ts`'s makers, registered when it loads. */
export function registerCheckers(m: CheckerMakers): void {
  makers = m
}
function checkers(): CheckerMakers {
  if (makers === undefined) throw new EessViewError('the type checker module is not loaded')
  return makers
}
