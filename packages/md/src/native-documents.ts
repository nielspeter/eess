/**
 * `corpus()`'s documents, held by eess-md-native (ADR-025 clause 4; finding 4313). The engine reads,
 * parses and holds a corpus's documents (`load`); this process keeps a ticket. A document is a
 * handle too: its file, path and frozen flag, and its text, sections, tables, code blocks and tree
 * read from the engine by ticket and index when code asks (`read`). Nothing read is kept for the
 * corpus: a part read stays while something holds it (a `WeakRef`, so a part asked for twice is the
 * same object while it can be compared), and the texts and trees read most recently are kept by
 * their text's hash, up to the parse memo's cap. The ticket is given back (`release`) once the
 * corpus object and every document of it are gone.
 *
 * The engine's corpora are the process's, not a handle's: a hand-written function the engine calls
 * back runs while the handle that judges is held, and reads its documents through the next handle.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Root } from 'mdast'
import { nativeAskRead, nativeBareAsk, nativeHandle, isRecord } from '@nielspeter/eess/internal'
import { EESS_MD } from './native-asker.js'
import type { MdDocument } from './model/document.js'
import {
  engineDocument,
  engineModel,
  engineTree,
  list,
  member as field,
  num,
  nums,
  strs,
  NativeSeamError,
} from './native-read.js'
import { deepFreeze } from './model/parse-memo.js'

/**
 * A corpus the engine holds for this process, named by its ticket; `key` names its content, and
 * `hashes` each document's text (what is read of a text is kept by its hash, across corpora).
 */
class Ticket {
  constructor(
    readonly ticket: number,
    readonly key: string,
    readonly hashes: readonly string[],
  ) {}
}

const given = new FinalizationRegistry<number>((ticket) => {
  try {
    ask({ op: 'release', ticket })
  } catch (error) {
    void error // deliberate: the library is gone, and with it what it held
  }
})

/**
 * A request that reads no file and writes nothing (a read, a release): no working directory or
 * environment is sent. Its `value`, or a throw when the engine did not answer it.
 */
function ask(body: Record<string, unknown>): unknown {
  const answer = nativeBareAsk(nativeHandle(), EESS_MD, body)
  if (typeof answer['stdout'] !== 'string') {
    throw new NativeSeamError(
      `eess-native: ${String(body['op'])} not answered (${String(answer['declined'] ?? answer['fault'])}): ${String(answer['detail'])}`,
    )
  }
  const said: unknown = JSON.parse(answer['stdout'])
  if (field(said, 'ok') !== true)
    throw new NativeSeamError(
      `eess-md-native ${String(body['op'])}: ${String(field(said, 'reason'))}`,
    )
  return field(said, 'value')
}

/**
 * Texts read (`part: 'text'`): framed, the engine answers each text as it is after a head of their
 * lengths in UTF-16 units, so each is a slice of the answer, nothing escaped or parsed (finding
 * 4710); unframed, the list of texts as JSON.
 */
function readTexts(body: Record<string, unknown>): unknown[] {
  const answer = nativeBareAsk(nativeHandle(), EESS_MD, body)
  const out = answer['stdout']
  if (typeof out !== 'string') {
    throw new NativeSeamError(
      `eess-native: read not answered (${String(answer['declined'] ?? answer['fault'])}): ${String(answer['detail'])}`,
    )
  }
  const line = out.indexOf('\n')
  const head: unknown = JSON.parse(line < 0 ? out : out.slice(0, line))
  if (field(head, 'ok') !== true)
    throw new NativeSeamError(`eess-md-native read: ${String(field(head, 'reason'))}`)
  const lengths = field(head, 'lengths')
  if (lengths === undefined) return list(field(head, 'value'))
  let at = line + 1
  return nums(lengths).map((n) => out.slice(at, (at += n)))
}

/** What a corpus's caller chose, as `corpus()` and `corpusFromText()` take it: the engine decides by it. */
export interface CorpusChoice {
  readonly roots?: readonly string[]
  readonly frozen?: readonly string[]
  readonly ignore?: readonly string[]
  readonly expectEmptyRoots?: readonly string[]
  readonly expectEmptyFrozen?: readonly string[]
}

/** A corpus the engine loaded: its ticket, its root, the documents it chose and its index. */
interface Loaded {
  readonly ticket: Ticket
  readonly root: string
  readonly documents: readonly { readonly rel: string; readonly frozen: boolean }[]
  /** The corpus's index, in the engine's order: a text corpus's keys, or the walk of a corpus on disk. */
  readonly fileIndex: readonly string[]
  /** The documents' length in UTF-16 units (what `reserveParseMemo` is told). */
  readonly chars: number
}

/** eess-md's refusal of a corpus, as the engine words it: the host throws it as an `ArchConfigError`. */
interface Refusal {
  readonly subject: string
  readonly message: string
  /** The length read, when the refusal comes after the documents were read (eess-md reserved it first). */
  readonly chars: number | undefined
}

/**
 * The engine decides what a corpus is and holds it (finding 5302): `corpus()`'s root, which it walks
 * (`walk`: the folders never entered, finding 5956), or `corpusFromText()`'s texts (`root` the
 * caller's or `null`), and the caller's
 * `choice`; it answers the documents it loads, in load order with their frozen flags, a text
 * corpus's root and index, or eess-md's refusal (`Refusal`). A document that cannot be read throws as
 * `readFileSync` throws; an engine that declines throws by its reason (no fallback).
 */
export function loadNatively(
  root: string | null,
  walk: { readonly ignoreDirs: readonly string[] } | null,
  texts: Readonly<Record<string, string>> | null,
  choice: CorpusChoice,
): Loaded | Refusal {
  const options = {
    roots: choice.roots,
    frozen: choice.frozen,
    ignore: choice.ignore,
    expectEmptyRoots: choice.expectEmptyRoots,
    expectEmptyFrozen: choice.expectEmptyFrozen,
  }
  const said = nativeAskRead(EESS_MD, texts === null ? 'corpus()' : 'corpusFromText()', {
    op: 'load',
    root,
    walk,
    options,
    texts,
  })
  const refused = said['refused']
  if (said['ok'] === false && typeof refused === 'string') {
    return { subject: String(said['subject']), message: refused, chars: num(said['chars']) }
  }
  const number = said['ticket']
  const key = said['key']
  const hashes = said['hashes']
  const at = said['root']
  const index = said['fileIndex']
  if (
    said['ok'] !== true ||
    typeof number !== 'number' ||
    typeof key !== 'string' ||
    !Array.isArray(hashes) ||
    typeof at !== 'string' ||
    !Array.isArray(index)
  ) {
    const unreadable = said['unreadable']
    if (typeof unreadable === 'string' && root !== null)
      readFileSync(join(root, unreadable), 'utf8')
    const reason: unknown = said['reason'] ?? unreadable ?? 'no answer'
    throw new NativeSeamError(`eess-md-native load: ${String(reason)}`)
  }
  const ticket = new Ticket(
    number,
    key,
    hashes.filter((h): h is string => typeof h === 'string'),
  )
  given.register(ticket, number)
  const documents = list(said['documents']).map((d) => ({
    rel: String(list(d)[0]),
    frozen: list(d)[1] === true,
  }))
  return { ticket, root: at, documents, fileIndex: strs(index), chars: Number(said['chars']) }
}

const tickets = new WeakMap<object, Ticket>()

/** Each loaded corpus by its ticket's number, while it lives: the corpus a document is of. */
const corpora = new Map<number, WeakRef<object>>()

/** Records that `corpus` is the one the engine holds by `ticket`. */
export function heldBy(corpus: object, ticket: Ticket): void {
  tickets.set(corpus, ticket)
  corpora.set(ticket.ticket, new WeakRef(corpus))
}

/** The corpus a document of a loaded corpus is of, while it lives. */
export function corpusOfDocument(doc: object): object | undefined {
  const place = places.get(doc)
  return place === undefined ? undefined : corpora.get(place.ticket.ticket)?.deref()
}

/** The ticket the engine holds `corpus` by, if it loaded it. */
export function ticketOf(corpus: object): Ticket | undefined {
  return tickets.get(corpus)
}

/** Where a document's parts are: its corpus's ticket and its index; a text corpus's own text. */
interface Place {
  readonly ticket: Ticket
  readonly index: number
  readonly file: string
  readonly relPath: string
  readonly frozen: boolean
  readonly text: string | undefined
}
const places = new WeakMap<object, Place>()

type Part = 'sections' | 'tables' | 'codeBlocks' | 'root'
const PARTS: readonly Exclude<Part, 'root'>[] = ['sections', 'tables', 'codeBlocks']
const seen = new WeakMap<Place, Partial<Record<Exclude<Part, 'root'>, WeakRef<object>>>>()
/** Each document's tree while something holds it, as `seen` holds its other parts. */
const seenRoots = new WeakMap<Place, WeakRef<Root>>()

/**
 * The texts read most recently, by their hash, up to `TEXT_CHARS_AT_MOST` characters: a text read
 * from the engine is a seam request, and a hand-written function, a `select()`'s elements and the
 * next test's corpus read the same texts again, in later tasks (finding 4544). Least recently read
 * go first; shared by every document of one text, as `roots` is.
 */
const texts = new Map<string, string>()
let textChars = 0
// The parse memo's cap (`model/prose.ts`, bug 0666), as `ROOT_CHARS_AT_MOST`.
const TEXT_CHARS_AT_MOST = 2 ** 25

function hashOf(place: Place): string {
  return place.ticket.hashes[place.index] ?? `${place.ticket.key}:${String(place.index)}`
}

function placeOf(doc: object): Place {
  const place = places.get(doc)
  if (place === undefined)
    throw new TypeError('eess-md: a document part read from an object that is not a document')
  return place
}

function textOf(place: Place): string {
  if (place.text !== undefined) return place.text
  const hash = hashOf(place)
  const kept = texts.get(hash)
  if (kept !== undefined) {
    texts.delete(hash)
    texts.set(hash, kept)
    return kept
  }
  // The documents after it whose texts are not kept are read with it, as `rootOf` reads trees: a
  // reader that asks for one document's text asks for the next ones' next (finding 4697).
  const { ticket, index } = place
  const want = [index]
  for (let j = index + 1; j < ticket.hashes.length && want.length < READ_BATCH; j++) {
    const h = ticket.hashes[j]
    if (h !== undefined && h !== hash && !texts.has(h)) want.push(j)
  }
  const read = readTexts({ op: 'read', ticket: ticket.ticket, docs: want, part: 'text' })
  const text = read[0]
  if (typeof text !== 'string')
    throw new NativeSeamError('eess-md-native read: no text for the document asked')
  // The asked text last, so the cap lets the others go before it.
  for (let k = want.length - 1; k >= 1; k--) {
    const j = want[k] ?? index
    const other = read[k]
    if (typeof other === 'string') keepText(ticket.hashes[j] ?? `${ticket.key}:${String(j)}`, other)
  }
  keepText(hash, text)
  return text
}

function keepText(hash: string, text: string): void {
  const had = texts.get(hash)
  if (had !== undefined) {
    texts.delete(hash)
    textChars -= had.length
  }
  if (text.length > TEXT_CHARS_AT_MOST) return
  for (const [key, old] of texts) {
    if (textChars + text.length <= TEXT_CHARS_AT_MOST) break
    texts.delete(key)
    textChars -= old.length
  }
  texts.set(hash, text)
  textChars += text.length
}

/**
 * The trees read most recently, by their text's hash, up to `ROOT_CHARS_AT_MOST` characters of their
 * texts: a tree is read again from the text on each read (`read fm`), which costs the engine a
 * parse, and a rule over a lane reads each document's tree in turn, test after test, over corpora
 * built again from the same files. Least recently read go first. Shared by every document of one
 * text, as the parse memo's trees are.
 */
const roots = new Map<string, { readonly root: Root; readonly chars: number }>()
let rootChars = 0
// The parse memo's cap (`model/prose.ts`, bug 0666): at most what eess-md itself keeps of trees.
const ROOT_CHARS_AT_MOST = 2 ** 25
/** Where a reader of each ticket's trees reads on if it reads in order: after its last batch. */
const readOn = new WeakMap<Ticket, number>()
/** How many trees or texts one read asks for: the asked one and those after it not kept. */
const READ_BATCH = 32

function cachedRoot(place: Place): Root | undefined {
  const key = hashOf(place)
  const kept = roots.get(key)
  if (kept === undefined) return undefined
  roots.delete(key)
  roots.set(key, kept)
  return kept.root
}

function keepRoot(hash: string, root: Root): void {
  const chars = root.position?.end.offset ?? 0
  const had = roots.get(hash)
  if (had !== undefined) {
    roots.delete(hash)
    rootChars -= had.chars
  }
  if (chars > ROOT_CHARS_AT_MOST) return
  for (const [key, old] of roots) {
    if (rootChars + chars <= ROOT_CHARS_AT_MOST) break
    roots.delete(key)
    rootChars -= old.chars
  }
  roots.set(hash, { root, chars })
  rootChars += chars
}

function remembered(place: Place, part: Exclude<Part, 'root'>): object | undefined {
  return seen.get(place)?.[part]?.deref()
}

function remember(place: Place, parts: Partial<Record<Exclude<Part, 'root'>, object>>): void {
  let refs = seen.get(place)
  if (refs === undefined) {
    refs = {}
    seen.set(place, refs)
  }
  for (const k of PARTS) {
    const v = parts[k]
    if (v !== undefined) refs[k] = new WeakRef(v)
  }
}

function rememberRoot(place: Place, root: Root): void {
  seenRoots.set(place, new WeakRef(root))
  treeOf.set(root, { ticket: place.ticket.ticket, index: place.index })
  // Every document a tree was handed out as: documents of one text share it.
  const held = placesOfTree.get(root)
  if (held === undefined) placesOfTree.set(root, [place])
  else if (!held.includes(place)) held.push(place)
}

/** Each tree the engine read of a document, by the document it is the parse of (finding 5209). */
const treeOf = new WeakMap<object, { ticket: number; index: number }>()
/** The places of the documents each tree was handed out as (`copiedFrom`). */
const placesOfTree = new WeakMap<object, Place[]>()
/** Each document by its place, while it lives (`copiedFrom`). */
const documentAt = new WeakMap<Place, WeakRef<object>>()

/**
 * The document a copy the caller made of one is of (`{ ...doc, file }`, finding 5940): a plain
 * object whose tree is one the engine handed out as a document's, every other member of which (its
 * `relPath`, `frozen`, `text`, `sections`, `tables`, `codeBlocks`) it holds as the document's own,
 * the same values, and nothing the document does not have. Its `file` may be its own: eess-md's
 * readers write it where they name the document. `undefined` for anything else.
 */
function copiedFrom(v: object): { doc: object; place: Place; file: string } | undefined {
  if (!isRecord(v) || places.has(v)) return undefined
  const tree = v['root']
  const file = v['file']
  if (typeof tree !== 'object' || tree === null || typeof file !== 'string') return undefined
  for (const place of placesOfTree.get(tree) ?? []) {
    const doc = documentAt.get(place)?.deref()
    if (!isRecord(doc)) continue
    const own = doc
    const keys = Object.keys(own)
    const made = Object.keys(v)
    if (made.length !== keys.length || !made.every((k) => keys.includes(k))) continue
    if (keys.every((k) => k === 'file' || v[k] === own[k])) return { doc, place, file }
  }
  return undefined
}

/** The document `v` is, or a copy the caller made of one is of (`copiedFrom`); `undefined` for anything else. */
export function documentOf(v: unknown): object | undefined {
  if (typeof v !== 'object' || v === null) return undefined
  return places.has(v) ? v : copiedFrom(v)?.doc
}

/**
 * How a call outside a rule names what the engine read (`native-call.ts`): a document of a corpus
 * it loaded, by ticket and index, or a tree it read, by its document, or a copy the
 * caller made of such a document, as the document with the copy's `file` (`copiedFrom`).
 * `undefined` for anything else: a value the caller made is sent as data.
 */
export function engineRef(v: object): Record<string, unknown> | undefined {
  const place = places.get(v)
  if (place !== undefined)
    return { document: { ticket: place.ticket.ticket, index: place.index }, relPath: place.relPath }
  const tree = treeOf.get(v)
  if (tree !== undefined) return { tree }
  // A copy of a document is named as its document, with the copy's own `file` (finding 5940).
  const copy = copiedFrom(v)
  if (copy === undefined) return undefined
  const { ticket, index, relPath } = copy.place
  return { document: { ticket: ticket.ticket, index }, relPath, file: copy.file }
}

/** A tree the engine read, or `null` for none (`null`, or no tree at all). */
function treeOrNull(v: unknown): Root | null {
  return isRecord(v) ? engineTree(v) : null
}

/**
 * The tree `parseMarkdown` gives for the text, from the engine's readings: the front-matter reading,
 * or the whole text as Markdown when eess-md does not read its line-1 block as front matter.
 * Deep-frozen, as the parse memo's trees are.
 */
function rootOf(place: Place): Root {
  const known = seenRoots.get(place)?.deref() ?? cachedRoot(place)
  if (known !== undefined) {
    rememberRoot(place, known)
    return known
  }
  // The documents after it whose trees are not kept are read with it, on the pool's threads: a
  // reader that asks for one document's tree asks for the next ones' next.
  const { ticket, index } = place
  const want = [index]
  let j = index + 1
  for (; j < ticket.hashes.length && want.length < READ_BATCH; j++) {
    if (!roots.has(ticket.hashes[j] ?? '')) want.push(j)
  }
  // A reader that read the batch before this one reads on: the engine makes the next batch's trees
  // while this one is parsed and frozen here, and the next read takes them (finding 4697).
  const ahead: number[] = []
  if (readOn.get(ticket) === index) {
    for (; j < ticket.hashes.length && ahead.length < READ_BATCH; j++) {
      if (!roots.has(ticket.hashes[j] ?? '')) ahead.push(j)
    }
  }
  readOn.set(ticket, (want[want.length - 1] ?? index) + 1)
  const trees = list(
    ask({
      op: 'read',
      ticket: ticket.ticket,
      docs: want,
      part: 'root',
      ...(ahead.length > 0 ? { ahead } : {}),
    }),
  ).map(treeOrNull)
  let mine: Root | undefined
  // Documents of one text share one tree, as the parse memo's master is shared (bug 0657).
  const made = new Map<string, Root>()
  want.forEach((j, k) => {
    const hash = ticket.hashes[j] ?? `${ticket.key}:${String(j)}`
    const twin = made.get(hash)
    if (twin !== undefined) {
      if (j === index) mine = twin
      return
    }
    const root = trees[k] ?? null
    if (root === null) return
    deepFreeze(root)
    keepRoot(hash, root)
    made.set(hash, root)
    if (j === index) mine = root
  })
  if (mine === undefined)
    throw new NativeSeamError('eess-md-native read: no tree for the document asked')
  rememberRoot(place, mine)
  return mine
}

/** The document's model part: the engine's model, or (front matter it cannot pick) built from the tree. */
function partOf(place: Place, part: Exclude<Part, 'root'>): object {
  const known = remembered(place, part)
  if (known !== undefined) return known
  const read = ask({ op: 'read', ticket: place.ticket.ticket, doc: place.index, part: 'model' })
  if (!isRecord(read))
    throw new NativeSeamError('eess-md-native read: no model for the document asked')
  const made = engineModel(read)
  const parts = { sections: made.sections, tables: made.tables, codeBlocks: made.codeBlocks }
  remember(place, parts)
  return parts[part]
}

/** A member read from the engine, as `buildDocument`'s own member: enumerable, and replaced when set. */
function member(key: string, read: (place: Place) => unknown): PropertyDescriptor {
  return {
    enumerable: true,
    configurable: true,
    get(this: object) {
      return read(placeOf(this))
    },
    set(this: object, value: unknown) {
      Object.defineProperty(this, key, {
        value,
        writable: true,
        enumerable: true,
        configurable: true,
      })
    },
  }
}

const MEMBERS: PropertyDescriptorMap = {
  text: member('text', textOf),
  sections: member('sections', (p) => partOf(p, 'sections')),
  tables: member('tables', (p) => partOf(p, 'tables')),
  codeBlocks: member('codeBlocks', (p) => partOf(p, 'codeBlocks')),
  root: member('root', rootOf),
}

/**
 * The documents of the corpus the engine holds by `ticket`, in its order: `buildDocument`'s members
 * in its order, each read when asked. `textOf` is a text corpus's own text for a path (its caller
 * holds it already); a disk corpus's texts are the engine's.
 */
export function nativeDocuments(
  ticket: Ticket,
  root: string,
  documents: readonly { readonly rel: string; readonly frozen: boolean }[],
  textOf: ((rel: string) => string) | undefined,
): MdDocument[] {
  return documents.map(({ rel, frozen }, index) => {
    const file = join(root, rel)
    const doc = { file, relPath: rel, frozen }
    const place = { ticket, index, file, relPath: rel, frozen, text: textOf?.(rel) }
    places.set(doc, place)
    documentAt.set(place, new WeakRef(doc))
    Object.defineProperties(doc, MEMBERS)
    return engineDocument(doc)
  })
}

/** A corpus's documents by their path, made once per corpus (finding 5939; bug 0698: `resolveLink` found its document by a scan). */
const byPathOf = new WeakMap<object, Map<string, MdDocument>>()
export function documentsByPath(corpus: {
  documents(): readonly MdDocument[]
}): Map<string, MdDocument> {
  let map = byPathOf.get(corpus)
  if (map === undefined) {
    map = new Map(corpus.documents().map((d) => [d.relPath, d]))
    byPathOf.set(corpus, map)
  }
  return map
}
