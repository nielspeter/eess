/**
 * eess-ts's exported functions that read or judge, called by their caller, answered by the engine
 * (finding 5209): `{"op":"call","function","args"}` (`eess_ts_native::called`). The host sends the
 * arguments as data; a ts-morph node the caller holds as its file's text, its kind and its span, so
 * the engine reads it where the caller's own project has it. What the function writes on stderr is
 * written here; what it throws is thrown as eess-ts threw it; what the engine cannot answer is
 * declined by name (ADR-025 clause 5).
 */
import { randomUUID } from 'node:crypto'
import type { Node } from 'ts-morph'
import { EESS_TS } from './native-asker.js'
import { isNativeView, viewDescendantsNamed, viewNodeAt } from './native-view.js'
import { callerKinds } from './native-numberings.js'
import {
  NativeHostError,
  nativeAskRead,
  nativeHandle,
  nativeThrownOf,
} from '@nielspeter/eess/internal'

/** A ts-morph source file, as a {@link NodeLike} reads it. */
interface FileLike extends NodeLike {
  getFilePath(): string
  getFullText(): string
}

/** A thing the caller handed in that has the members of a ts-morph node. */
interface NodeLike {
  getSourceFile(): FileLike
  getKindName(): string
  getStart(): number
  getEnd(): number
}

/**
 * The innermost node under `root` the engine names by its span (`getStart()`, `getEnd()`) and the
 * kinds it can be (none: any but a syntax list), found from `root` down through the child that holds
 * the span: ts-morph's `getChildAtPos()`, which wraps only the nodes on the way; of a native view,
 * which has no such method, the view's own index of its nodes by span. The caller's own node, handed back (finding 5320);
 * `undefined` where `root` holds none.
 */
export function heldNodeAt(
  root: Node,
  start: number,
  end: number,
  kinds: readonly string[],
): Node | undefined {
  const viewed = isNativeView(root)
  if (viewed) return viewNodeAt(root, start, end, kinds)
  let found: Node | undefined
  let next: Node | undefined = root
  while (next !== undefined) {
    const at: Node = next
    const kind = at.getKindName()
    if (
      at.getStart() === start &&
      at.getEnd() === end &&
      (kinds.length === 0 ? kind !== 'SyntaxList' : kinds.includes(kind))
    )
      found = at
    next = at.getChildAtPos(start)
  }
  return found
}

/**
 * The caller's nodes of `kinds` under `root`, by their span (`start:end`), for many lookups in one
 * file: one walk per kind (`getDescendantsOfKind`, which wraps only the nodes of that kind; a native
 * view answers it as ts-morph's node does), where a descent each ({@link heldNodeAt}) would walk
 * down from the file for every node (finding 5320).
 */
export function heldNodesOf(root: Node, kinds: readonly string[]): Map<string, Node> {
  const found = new Map<string, Node>()
  for (const name of kinds)
    for (const n of descendantsNamed(root, name))
      found.set(`${String(n.getStart())}:${String(n.getEnd())}`, n)
  return found
}

/**
 * `root.getDescendantsOfKind()` of the kind named `name` (bug 0725), in its order: the kind numbered
 * as the view numbers kinds (the adopter's ts-morph's), each node's kind read back by its name, so a
 * node another TypeScript numbered is never taken for one of that kind; by its name alone in a file
 * of the caller's that a ts-morph eess-ts cannot see numbered (bug 0736).
 */
export function descendantsNamed(root: Node, name: string): Node[] {
  // A view's kinds are numbered as its file's project's ts-morph numbers them; a caller's own ts-morph
  // node as the TypeScript of its ts-morph does (bug 0734).
  if (isNativeView(root)) return viewDescendantsNamed(root, name)
  const kinds = callerKinds(root.getSourceFile())
  if (kinds === undefined) return root.getDescendants().filter((n) => n.getKindName() === name)
  const kind = kinds[name]
  if (typeof kind !== 'number') return []
  return root.getDescendantsOfKind(kind).filter((n) => n.getKindName() === name)
}

/** A ts-morph node as the engine reads it: its file's text, its kind and its span. */
export function nodeArg(node: NodeLike): Record<string, unknown> {
  const sf = node.getSourceFile()
  return {
    $node: {
      file: sf.getFilePath(),
      text: sf.getFullText(),
      kind: node.getKindName(),
      start: node.getStart(),
      end: node.getEnd(),
    },
  }
}

/**
 * `fn(node, ...rest)` answered by the engine, `node`'s file named by the version of its text the
 * handle keeps (bug 0703): its text crosses the first time this handle is asked about that version
 * of the file object, and only its number and version after, so a call costs what its node does,
 * not what its file does, and the engine reads the file once a version. A handle that does not keep
 * the version (one cleared, or one that let it go under its bound) answers `heldMissing`, and the
 * text is sent again. A new version is named when the file object's text changes (an edit in
 * memory). A text holding half of a surrogate pair alone, which cannot cross beside the request,
 * is sent inside it with every call, as {@link nodeArg} sends it.
 */
export function nativeTsCallOn(fn: string, node: NodeLike, rest: readonly unknown[] = []): unknown {
  const sf = node.getSourceFile()
  const text = sf.getFullText()
  const file = sf.getFilePath()
  let held = heldVersions.get(sf)
  // A new version when the text changes, or the path (a file moved in memory, which the engine
  // parses by its extension). Read once a version: whether the text is well formed is a walk of it.
  if (held === undefined || held.text !== text || held.file !== file) {
    held = {
      id: held?.id ?? nextHeldId++,
      version: (held?.version ?? 0) + 1,
      file,
      text,
      wellFormed: wellFormed(text),
      keptBy: new WeakSet(),
    }
    heldVersions.set(sf, held)
  }
  if (!held.wellFormed) return nativeTsCall(fn, [nodeArg(node), ...rest])
  const { id, version, keptBy } = held
  const $node = {
    file,
    held: { realm: HELD_REALM, id, version },
    kind: node.getKindName(),
    start: node.getStart(),
    end: node.getEnd(),
  }
  const ask = (send: boolean): Record<string, unknown> =>
    nativeAskRead(
      EESS_TS,
      `${fn}()`,
      {
        op: 'call',
        function: fn,
        args: [send ? { $node: { ...$node, text: { $text: 0 } } } : { $node }, ...rest],
      },
      undefined,
      send ? [text] : [],
    )
  const handle = nativeHandle()
  let line = ask(!keptBy.has(handle))
  if (Array.isArray(line['heldMissing'])) {
    line = ask(true)
    // The handle keeps what the request it answers sent: missing again is a defect, never a value.
    if (Array.isArray(line['heldMissing']))
      throw new NativeHostError(
        `the engine was sent ${file} for ${fn}() and answered that it does not keep it`,
      )
  }
  keptBy.add(handle)
  const threw: unknown = line['threw']
  if (typeof threw === 'object' && threw !== null) throw thrownOf(threw)
  return line['value']
}

/**
 * Each ts-morph source file object's number, the version of its path and text the engine is named,
 * that path and text, whether the text is well formed, and the handles sent that version (bug 0703): kept with the file object, as eess-ts keeps a
 * file's answers ({@link askedOfFile}).
 */
const heldVersions = new WeakMap<
  object,
  {
    id: number
    version: number
    file: string
    text: string
    wellFormed: boolean
    keptBy: WeakSet<object>
  }
>()
let nextHeldId = 1
/**
 * This module's realm: the files it numbers are named with it, as two copies of eess-ts in one
 * process share the library's handles and each numbers its own files from one.
 */
const HELD_REALM = randomUUID()

/**
 * What a function the engine answered threw, or a rule it judged (finding 5513), as eess-ts threw it:
 * the kernel's reading (`thrownOf`, findings 5322, 5340, 5341).
 */
export const thrownOf = nativeThrownOf

/**
 * `fn(...args)` answered by the engine: its value. `texts`: the file texts `args` name by their
 * places (`{"$text": i}`), handed beside the request (finding 5725).
 */
export function nativeTsCall(fn: string, args: readonly unknown[], texts?: string[]): unknown {
  const line = nativeAskRead(
    EESS_TS,
    `${fn}()`,
    { op: 'call', function: fn, args },
    undefined,
    texts,
  )
  const threw: unknown = line['threw']
  if (typeof threw === 'object' && threw !== null) throw thrownOf(threw)
  return line['value']
}

/**
 * {@link nativeTsCall} of `fn` over a source file the caller holds (`nodeArg(sourceFile)`, then
 * `rest`), its answer kept for that file object while its text is the text the engine read: the
 * engine reads a file once per question, as ts-morph's own walks were cached on its nodes (finding
 * 5320). `key` tells apart the questions asked of one file.
 */
export function askedOfFile(
  sourceFile: NodeLike,
  fn: string,
  key: string,
  rest: readonly unknown[] = [],
): unknown {
  const text = sourceFile.getSourceFile().getFullText()
  // By the function, then the key: no text is joined per ask (finding 5686).
  const ofFn = answersOf(sourceFile, fn)
  const held = ofFn.get(key)
  if (held !== undefined && held.text === text) return held.value
  const value = nativeTsCall(fn, [nodeArg(sourceFile), ...rest])
  ofFn.set(key, { text, value })
  return value
}
const fileAnswers = new WeakMap<
  object,
  Map<string, Map<string, { text: string; value: unknown }>>
>()

/**
 * `fn`'s answer for `sourceFile` where the engine reads many files in one request (finding 5705):
 * the files of the caller's ts-morph project (`getProject()`) are asked in batches, this file
 * first, then the project's next files not yet answered, each batch twice the last (1, 2, 4, …),
 * so a pass over a project's files costs a dozen requests, and a caller who asks a few files has
 * no more than twice those read. Each file's answer is kept for its file object while its text is
 * the text the engine read, as {@link askedOfFile} keeps it. `null` where the engine did not read
 * the file here: the caller asks it alone.
 */
export function askedOfProjectFile(sourceFile: FileLike, fn: string): unknown {
  const text = sourceFile.getFullText()
  const held = answersOf(sourceFile, fn).get('')
  if (held !== undefined && held.text === text) return held.value
  const batch = batchFrom(sourceFile, text, fn)
  // Each text crosses beside the request, not inside its JSON (finding 5725); one that holds half
  // of a surrogate pair alone, which a string handed beside it cannot carry, inside it as before.
  const texts: string[] = []
  const nodes = batch.map((b) => {
    let named: unknown = b.text
    if (wellFormed(b.text)) {
      named = { $text: texts.length }
      texts.push(b.text)
    }
    return {
      $node: {
        file: b.file.getFilePath(),
        text: named,
        kind: 'SourceFile',
        start: 0,
        end: b.text.length,
      },
    }
  })
  const answer = nativeTsCall(fn, [nodes], texts)
  let own: unknown = null
  for (let i = 0; i < batch.length; i++) {
    const value: unknown = Array.isArray(answer) ? answer[i] : null
    const b = batch[i]
    if (b === undefined || value === null || value === undefined) continue
    answersOf(b.file, fn).set('', { text: b.text, value })
    if (i === 0) own = value
  }
  return own
}

/**
 * Whether `text` holds no half of a surrogate pair alone: `String.prototype.isWellFormed` (ES2024,
 * past this package's `lib`), else a search for one.
 */
export const wellFormed: (text: string) => boolean = (() => {
  const native: unknown = Reflect.get(String.prototype, 'isWellFormed')
  if (typeof native === 'function')
    return (text: string) => Reflect.apply(native, text, []) === true
  return (text: string) => !/\p{Surrogate}/u.test(text)
})()

/** The files of the next batch of `fn` asked of `sourceFile`'s project, `sourceFile` first. */
function batchFrom(
  sourceFile: FileLike,
  text: string,
  fn: string,
): Array<{ file: FileLike; text: string }> {
  const batch = [{ file: sourceFile, text }]
  const getProject: unknown = Reflect.get(sourceFile, 'getProject')
  const project: unknown =
    typeof getProject === 'function' ? Reflect.apply(getProject, sourceFile, []) : undefined
  if (typeof project !== 'object' || project === null) return batch
  let sizes = batchSizes.get(project)
  if (sizes === undefined) {
    sizes = new Map<string, number>()
    batchSizes.set(project, sizes)
  }
  const size = sizes.get(fn) ?? 1
  sizes.set(fn, size * 2)
  if (size === 1) return batch
  const getSourceFiles: unknown = Reflect.get(project, 'getSourceFiles')
  const files: unknown =
    typeof getSourceFiles === 'function' ? Reflect.apply(getSourceFiles, project, []) : []
  if (!Array.isArray(files)) return batch
  const at = files.indexOf(sourceFile)
  for (let k = 1; k < files.length && batch.length < size; k++) {
    const file: unknown = files[(at + k) % files.length]
    if (!isFileLike(file) || file === sourceFile) continue
    const its = file.getFullText()
    if (answersOf(file, fn).get('')?.text === its) continue
    batch.push({ file, text: its })
  }
  return batch
}
/** How many files the next batch of each function asks of a project. */
const batchSizes = new WeakMap<object, Map<string, number>>()

function isFileLike(v: unknown): v is FileLike {
  return (
    typeof v === 'object' &&
    v !== null &&
    typeof Reflect.get(v, 'getFullText') === 'function' &&
    typeof Reflect.get(v, 'getFilePath') === 'function'
  )
}

/** The answers kept for `file` of `fn`, by key. */
function answersOf(file: object, fn: string): Map<string, { text: string; value: unknown }> {
  let asked = fileAnswers.get(file)
  if (asked === undefined) {
    asked = new Map<string, Map<string, { text: string; value: unknown }>>()
    fileAnswers.set(file, asked)
  }
  let ofFn = asked.get(fn)
  if (ofFn === undefined) {
    ofFn = new Map<string, { text: string; value: unknown }>()
    asked.set(fn, ofFn)
  }
  return ofFn
}

/** An entry's span in an engine's answer: an entry `{start, end, …}`. */
type SpanOf = (v: unknown) => readonly [unknown, unknown] | undefined
const fieldSpan: SpanOf = (v) =>
  typeof v === 'object' && v !== null ? [Reflect.get(v, 'start'), Reflect.get(v, 'end')] : undefined

/**
 * How many places of a flat answer the entry at `at` takes (at least one), or `0` where none is
 * there: an answer that is not one ends there.
 */
export type WidthOf = (answer: readonly unknown[], at: number) => number

/** Each entry's place in `answer`, a flat list of entries each `width` long. */
export function placesIn(answer: readonly unknown[], width: WidthOf): number[] {
  const places: number[] = []
  for (let i = 0; i < answer.length; ) {
    const w = width(answer, i)
    if (!(w >= 1)) break
    places.push(i)
    i += w
  }
  return places
}

/**
 * The place in `answer`, a flat list of entries `start, end, …` each `width` long
 * (`collectCallsOfFiles`, finding 5725), of the entry whose span is the node's, or `undefined`:
 * found by the node's end, and by its start too only where two entries end at one place, as
 * {@link entryFor} finds an entry. A flat answer is half the objects to make and read (finding 5725).
 */
export function placeFor(
  answer: readonly unknown[],
  node: NodeLike,
  width: WidthOf,
): number | undefined {
  let at = placeByEnd.get(answer)
  if (at === undefined) {
    at = new Map<number, number | typeof SHARED_END>()
    for (const i of placesIn(answer, width)) {
      const end = Number(answer[i + 1])
      at.set(end, at.has(end) ? SHARED_END : i)
    }
    placeByEnd.set(answer, at)
  }
  const end = node.getEnd()
  const found = at.get(end)
  if (found !== SHARED_END) return found
  let spans = placeBySpan.get(answer)
  if (spans === undefined) {
    spans = new Map<string, number>()
    for (const i of placesIn(answer, width)) {
      const key = `${String(answer[i])}:${String(answer[i + 1])}`
      if (!spans.has(key)) spans.set(key, i)
    }
    placeBySpan.set(answer, spans)
  }
  return spans.get(`${String(node.getStart())}:${String(end)}`)
}
const placeByEnd = new WeakMap<object, Map<number, number | typeof SHARED_END>>()
const placeBySpan = new WeakMap<object, Map<string, number>>()

/**
 * The entry of `fn`'s answer for the file of `node` ({@link askedOfFile}) whose span is the node's
 * (finding 5630), or `undefined` ({@link entryFor}).
 */
export function answeredFor(
  node: NodeLike,
  fn: string,
  key: string,
  rest: readonly unknown[] = [],
): unknown {
  return entryFor(askedOfFile(node.getSourceFile(), fn, key, rest), node)
}

/**
 * The entry of `answer`, an engine's answer for the file of `node` (a list of entries, each read
 * by `span`), whose span is the node's, or `undefined`: found by the node's end, and by its start
 * too only where two entries of the answer end at one place, so a lookup reads `getStart()`, which
 * scans the trivia before the node, only there (finding 5686).
 */
function entryFor(answer: unknown, node: NodeLike, span: SpanOf = fieldSpan): unknown {
  if (typeof answer !== 'object' || answer === null) return undefined
  let at = byEnd.get(answer)
  if (at === undefined) {
    at = new Map<number, unknown>()
    for (const v of Array.isArray(answer) ? answer : []) {
      const s = span(v)
      if (s === undefined) continue
      const end = Number(s[1])
      at.set(end, at.has(end) ? SHARED_END : v)
    }
    byEnd.set(answer, at)
  }
  const end = node.getEnd()
  const found = at.get(end)
  return found === SHARED_END
    ? answeredBySpan(answer, span).get(`${String(node.getStart())}:${String(end)}`)
    : found
}
const byEnd = new WeakMap<object, Map<number, unknown>>()
/** An end two entries of an answer share: the entry is found by its whole span. */
const SHARED_END = Symbol('shared end')

/**
 * The entries of an engine's answer for a file (a list of entries, each read by `span`), by their
 * span (`start:end`), indexed once per answer: the adapters that wrap one node at a time find each
 * node's entry here (finding 5630).
 */
function answeredBySpan(answer: unknown, span: SpanOf = fieldSpan): ReadonlyMap<string, unknown> {
  if (typeof answer !== 'object' || answer === null) return new Map()
  let at = bySpan.get(answer)
  if (at === undefined) {
    at = new Map<string, unknown>()
    for (const v of Array.isArray(answer) ? answer : []) {
      const s = span(v)
      if (s === undefined) continue
      const key = `${String(s[0])}:${String(s[1])}`
      if (!at.has(key)) at.set(key, v)
    }
    bySpan.set(answer, at)
  }
  return at
}
const bySpan = new WeakMap<object, Map<string, unknown>>()

/** {@link nativeTsCall} of a function whose value is a text or `undefined` (sent as `null`). */
export function nativeTsText(fn: string, args: readonly unknown[]): string | undefined {
  const value = nativeTsCall(fn, args)
  return typeof value === 'string' ? value : undefined
}

/** {@link nativeTsCall} of a function whose value is a number. */
export function nativeTsNumber(fn: string, args: readonly unknown[]): number {
  return Number(nativeTsCall(fn, args))
}

/** {@link nativeTsCall} of a function whose value is a boolean. */
export function nativeTsBoolean(fn: string, args: readonly unknown[]): boolean {
  return nativeTsCall(fn, args) === true
}
