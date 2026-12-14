/**
 * eess-md's exported functions that read a document, a corpus or a text, each answered by
 * eess-md-native (finding 5209; ADR-025 clause 4): what the root, `/internal` and `rules/ledger`
 * export is one call each (`native-call.ts`), its value read back as eess-md's types. The host only
 * makes the caller's own objects from the engine's answer: a document by its path in the corpus, a
 * table by its line, a row's `get`, and the caller's parser run within its budget.
 */
import type { Root } from 'mdast'
import type { Corpus } from './corpus.js'
import type { MdDocument, MdTable } from './model/document.js'
// The field reading's types through the root (`eess/md-one-field-verdict`): a type import, erased at run time.
import type { FieldReading, FieldReadingOptions } from './index.js'
import type { MdTaskItemRef, TaskItemOptions } from './model/task-items.js'
import type { MdMentionMatch, MentionReading, UnreadMentionRef } from './model/mentions.js'
import type { LinkResolveOptions, LinkTarget, LinkToResolve } from './model/resolve-link.js'
import type { AnchorRule } from './model/anchors.js'
import type { MdRow, RowMatchMode, RowMatchOptions } from './model/rows.js'
import type {
  CodeBlockInstrumentFailure,
  CodeBlockParser,
  CodeBlockVerdict,
  ParseCodeBlocksOptions,
  ParsedCodeBlock,
  ParsedCodeBlocks,
} from './model/code-block-parse.js'
import type { SetAside } from './model/prose.js'
import { nativeCall } from './native-call.js'
import { corpusOfDocument, documentsByPath, engineRef, ticketOf } from './native-documents.js'
import { NativeKeptAnswers } from '@nielspeter/eess/internal'
import { list, member, num, rec, strs, NativeSeamError } from './native-read.js'

/** The engine's answer for `name`, which is data of the type eess-md's function returns. */
function answered<T>(name: string, value: unknown, read: (v: unknown) => T | undefined): T {
  const out = read(value)
  if (out === undefined)
    throw new NativeSeamError(`eess-md-native ${name}(): an answer of another shape`)
  return out
}

/** A text the engine answered. */
function text(name: string, args: readonly unknown[]): string {
  return answered(name, nativeCall(name, args), (v) => (typeof v === 'string' ? v : undefined))
}

/** The engine's own data, standing in for one of eess-md's types (proven by eess's recorded cases). */
function data<T>(v: unknown): T
function data(v: unknown): unknown {
  return v
}

/** The document of `corpus` a view names by its path (`{ $document }`), or `relPath`. */
function documentAt(corpus: Corpus, relPath: unknown): MdDocument {
  const doc = typeof relPath === 'string' ? documentsByPath(corpus).get(relPath) : undefined
  if (doc === undefined)
    throw new NativeSeamError('eess-md-native: an answer names a document the corpus does not hold')
  return doc
}

/** `collectTaskItems(root, { marks, source })`: the boxes of the document `root` is the parse of. */
export function collectTaskItems(
  root: Root,
  options: TaskItemOptions & { readonly source: string },
): MdTaskItemRef[] {
  const own = ownMarks(options)
  const key = boxesKey(root, own)
  if (key === undefined) return data(list(nativeCall('collectTaskItems', [root, own])))
  let byOptions = boxesOf.get(root)
  const known = byOptions?.get(key)
  if (known !== undefined) return data(JSON.parse(known))
  const boxes = list(nativeCall('collectTaskItems', [root, own]))
  if (byOptions === undefined) {
    byOptions = new Map()
    boxesOf.set(root, byOptions)
  }
  byOptions.set(key, JSON.stringify(boxes))
  return data(boxes)
}

/**
 * The boxes the engine answered for each tree it read, by the options as data (finding 5949): a
 * caller that asks again of the same tree, source and marks is answered from that answer, each
 * time a copy of its own, where each ask was the engine parsing the text again.
 */
const boxesOf = new WeakMap<object, Map<string, string>>()

/**
 * The key a call's options are kept by: only of a tree the engine read (deep-frozen), and options
 * that are plain data (own values, no getter: a source text, marks each a text); `undefined` for any
 * other call, which is asked as it is.
 */
function boxesKey(root: object, options: object): string | undefined {
  const ref = engineRef(root)
  if (ref === undefined || !('tree' in ref)) return undefined
  const plain = (v: object): boolean =>
    Object.getPrototypeOf(v) === Object.prototype &&
    Object.values(Object.getOwnPropertyDescriptors(v)).every((d) => 'value' in d)
  if (!plain(options)) return undefined
  const { marks, source, ...rest } = rec(options)
  if (Object.keys(rest).length > 0 || typeof source !== 'string') return undefined
  if (marks === undefined) return JSON.stringify([source, null])
  if (typeof marks !== 'object' || marks === null || !plain(marks)) return undefined
  const entries = Object.entries(marks)
  return entries.every(([, v]) => typeof v === 'string')
    ? JSON.stringify([source, entries])
    : undefined
}

/**
 * The options with their marks copied once, own keys only, as eess-md copies them before it checks
 * them: a state on the prototype is never looked up, and a getter is read exactly once.
 */
export function ownMarks<O extends { readonly marks?: object }>(options: O): O {
  const marks: unknown = options.marks
  if (marks === undefined || marks === null || typeof marks !== 'object') return options
  return { ...options, marks: Object.fromEntries(Object.entries(marks)) }
}

/** `collectMentions(root, pattern, reading)`: every mention of `pattern` in one document, read and unread. */
export function collectMentions(
  root: Root,
  pattern: RegExp,
  reading: MentionReading = {},
): { readonly mentions: MdMentionMatch[]; readonly unread: UnreadMentionRef[] } {
  const v = rec(nativeCall('collectMentions', [root, pattern, reading]))
  return { mentions: data(list(v['mentions'])), unread: data(list(v['unread'])) }
}

/** `resolveFieldValue(doc, options)`: one document's field as `haveField` decides it. */
export function resolveFieldValue(doc: MdDocument, options: FieldReadingOptions): FieldReading {
  return data(rec(nativeCall('resolveFieldValue', [doc, options])))
}

/** `cleanValue(raw)`: markdown emphasis stripped, the value trimmed. */
export function cleanValue(raw: string): string {
  return text('cleanValue', [raw])
}

/** A cut `untilDelimiter` or `longestOf` made: the engine cuts each text as a rule's field reads it. */
function cutMade(
  name: 'untilDelimiter' | 'longestOf',
  arg: readonly string[],
): (raw: string) => string {
  // The recipe of the cut, as a plan names it (`{ chain }`): the engine reads it as a rule's `value`.
  const recipe = { chain: [{ name, args: [[...arg]] }] }
  return (raw: string): string => text('cut', [recipe, raw])
}

/** `untilDelimiter(chars)`: the value up to the first delimiter. */
export function untilDelimiter(chars: readonly string[]): (raw: string) => string {
  return cutMade('untilDelimiter', chars)
}

/** `longestOf(allowed)`: the longest allowed value the text starts with. */
export function longestOf(allowed: readonly string[]): (raw: string) => string {
  return cutMade('longestOf', allowed)
}

/** `presentExternalRoots(roots)`: the roots that are a folder on this disk. */
export function presentExternalRoots(roots: readonly string[]): readonly string[] {
  return strs(nativeCall('presentExternalRoots', [roots]))
}

/** `tagIsLanguage(lang, language)`: does a code block's tag name this language (ADR-019)? */
export function tagIsLanguage(lang: string | null, language: string): boolean {
  return nativeCall('tagIsLanguage', [lang, language]) === true
}

/** `proseText(text, setAside, root?)`: the text with the code it sets aside blanked. */
export function proseText(t: string, setAside: SetAside, root?: Root): string {
  return text('proseText', root === undefined ? [t, setAside] : [t, setAside, root])
}

/** `unclosedFences(text, root?)`: the opening line of every fence with no closing line. */
export function unclosedFences(t: string, root?: Root): number[] {
  return list(nativeCall('unclosedFences', root === undefined ? [t] : [t, root])).filter(
    (n): n is number => typeof n === 'number',
  )
}

/** `findState(text, vocabulary, root?, labels?)`: the first state line of the header. */
export function findState(
  t: string,
  vocabulary: readonly string[],
  root?: Root,
  labels?: readonly string[],
): { state: string; raw: string; line: number } | null {
  const v = nativeCall('findState', [t, vocabulary, root ?? null, labels ?? null])
  return v === null || v === undefined ? null : data(rec(v))
}

/** `resolveLink(link, corpus, options)`: where a link points, its fragment judged. */
export function resolveLink(
  link: LinkToResolve,
  corpus: Corpus,
  options: LinkResolveOptions = {},
): LinkTarget {
  const v =
    keptResolution(link, corpus, options) ??
    rec(nativeCall('resolveLink', [link, loadedOrHandBuilt(corpus), options]))
  if (v['kind'] !== 'document') return data(v)
  // In eess-md's key order: the document after its path, before the fragment's verdict.
  const doc = documentAt(corpus, member(v['doc'], '$document') ?? v['path'])
  return data({
    kind: v['kind'],
    path: v['path'],
    doc,
    ...('fragment' in v ? { fragment: v['fragment'] } : {}),
  })
}

/** What `resolveLink` answered with the default options, kept per loaded corpus (bug 0698). */
const RESOLVED = new NativeKeptAnswers()

/** Whether `options` are the default options as the engine reads them: none, or one plain object with no key. */
function defaultOptions(options: unknown): boolean {
  if (options === undefined) return true
  if (typeof options !== 'object' || options === null || Array.isArray(options)) return false
  const proto: unknown = Object.getPrototypeOf(options)
  return (proto === Object.prototype || proto === null) && Reflect.ownKeys(options).length === 0
}

/**
 * `resolveLink(link, corpus)`'s answer from those the engine answered for the link's document and
 * kept: a link of a corpus `corpus()` loaded, with the default options. On a miss the engine is asked
 * for every link of a batch of the corpus's documents, this one first (`resolveLinksOf`), each answer
 * keyed by the question's inputs as the engine reads them (the linking document it is sent, `external`,
 * the URL), only those it vouches it read from the corpus alone. `undefined` where the call itself is
 * asked: other options, a corpus made by hand, a link its document does not hold, an answer read from
 * a file outside the corpus.
 */
function keptResolution(
  link: LinkToResolve,
  corpus: Corpus,
  options: LinkResolveOptions,
): Record<string, unknown> | undefined {
  if (ticketOf(corpus) === undefined || !defaultOptions(options)) return undefined
  const doc = member(link, 'doc')
  const sent = typeof doc === 'object' && doc !== null ? engineRef(doc)?.['relPath'] : undefined
  const from = typeof sent === 'string' ? sent : member(doc, 'relPath')
  const url = member(link, 'url')
  const external = member(link, 'external')
  if (typeof from !== 'string' || typeof url !== 'string' || typeof external !== 'boolean')
    return undefined
  const known = RESOLVED.answer(
    corpus,
    { unit: from, key: [from, external, url] },
    () => [...documentsByPath(corpus).keys()],
    (batch) => {
      const said = rec(nativeCall('resolveLinksOf', [batch, corpus]))
      const targets = list(said['targets']).map((t) => JSON.stringify(t))
      return list(said['rows']).flatMap((row) => {
        const [unit, u, e, at] = list(row)
        if (typeof unit !== 'string' || typeof u !== 'string' || typeof e !== 'boolean') return []
        const text = typeof at === 'number' ? targets[at] : undefined
        return [{ unit, key: [unit, e, u], ...(text === undefined ? {} : { text }) }]
      })
    },
  )
  return known === undefined ? undefined : rec(known)
}

/**
 * A corpus as a call names it: one `corpus()` loaded, itself; one the caller assembled by hand, its
 * root, index and documents beside the loaded corpus its first document is of, for the engine to
 * decide whether it is that corpus (finding 5302; no matchers were registered for it, plan 0404).
 * Any other is sent as it is, and declined by its reason.
 */
function loadedOrHandBuilt(corpus: Corpus): unknown {
  if (ticketOf(corpus) !== undefined) return corpus
  const docs = corpus.documents()
  const first = docs[0]
  const loaded = first === undefined ? undefined : corpusOfDocument(first)
  if (loaded === undefined || !isLoadedCorpus(loaded)) return corpus
  return {
    handBuilt: {
      corpus: loaded,
      root: corpus.root,
      fileIndex: [...corpus.fileIndex],
      documents: docs,
    },
  }
}

const isLoadedCorpus = (v: object): v is Corpus =>
  typeof member(v, 'documents') === 'function' &&
  typeof member(v, 'root') === 'string' &&
  member(v, 'fileIndex') instanceof Set

/** `matchTableRows(doc, opts, mode)`: the rows of the document's tables that carry every column. */
export function matchTableRows(
  doc: MdDocument,
  opts: RowMatchOptions,
  mode: RowMatchMode = 'all',
): MdRow[] {
  return list(nativeCall('matchTableRows', [doc, opts, mode])).map((row) => {
    const r = rec(row)
    const at = num(r['table'])
    const table: MdTable | undefined = at === undefined ? undefined : doc.tables[at]
    const cells =
      num(r['rowIndex']) === undefined ? undefined : table?.rows[num(r['rowIndex']) ?? 0]
    if (table === undefined || cells === undefined)
      throw new NativeSeamError(
        'eess-md-native matchTableRows(): a row of a table the document does not hold',
      )
    const byRole = rec(r['get'])
    const get = (role: string): string => {
      const value = byRole[role]
      return typeof value === 'string' ? value : ''
    }
    return {
      cells,
      get,
      rowIndex: num(r['rowIndex']) ?? 0,
      line: num(r['line']) ?? table.line,
      doc,
      table,
    }
  })
}

/** `githubAnchors`: GitHub's anchor rule, each of its answers the engine's. */
export const githubAnchors: AnchorRule = {
  name: 'GitHub',
  ids: (headings) => strs(nativeCall('githubAnchors', ['ids', headings])),
  aliases: (id) => strs(nativeCall('githubAnchors', ['aliases', id])),
  keepsHtmlAnchor: (element, attribute) =>
    nativeCall('githubAnchors', ['keepsHtmlAnchor', element, attribute]) === true,
  directoryPages: ['README.md'],
}

/** `vocabulary(corpus, options)`'s terms, as the engine reads them. */
export function vocabularyTerms(corpus: Corpus, options: object): ReadonlySet<string> {
  return new Set(strs(nativeCall('vocabulary', [corpus, options])))
}

/** `ledgerStats(corpus, options)`: what a `honestyAtClose` run examined. */
export function ledgerStatsOf(corpus: Corpus, options: object): unknown {
  return nativeCall('ledgerStats', [corpus, options])
}

// ─── parseCodeBlocks: the engine reads, the host runs the caller's parser ───

const REGISTERED = new WeakSet<object>()
/** The corpus each parsed set was read from (finding 4632). */
export const PARSED_FROM = new WeakMap<object, Corpus>()

/** Whether `value` is a set this copy of eess-md's `parseCodeBlocks` returned. */
export function isParsedCodeBlocks(value: object): boolean {
  return REGISTERED.has(value)
}

/** What the caller's parser did: returned (its values, as data), threw, or ran past its budget. */
type RunOutcome =
  | { readonly kind: 'returned'; readonly values: unknown; readonly elapsedMs: number }
  | { readonly kind: 'threw'; readonly error: unknown }
  | { readonly kind: 'timeout'; readonly error: unknown }

/**
 * The caller's parser, run on `texts` within `budgetMs` (the host runtime: a caller's function,
 * awaited with a timer and an abort signal, as eess-md runs it).
 */
async function runParser(
  parser: CodeBlockParser,
  texts: readonly string[],
  budgetMs: number,
): Promise<RunOutcome> {
  const controller = new AbortController()
  const started = performance.now()
  let result: unknown
  try {
    result = parser.parse(texts, { signal: controller.signal, budgetMs })
  } catch (error) {
    return { kind: 'threw', error }
  }
  if (Array.isArray(result))
    return { kind: 'returned', values: result, elapsedMs: performance.now() - started }
  const settled: Promise<RunOutcome> = Promise.resolve(result).then(
    (values: unknown): RunOutcome => ({
      kind: 'returned',
      values,
      elapsedMs: performance.now() - started,
    }),
    (error: unknown): RunOutcome => ({ kind: 'threw', error }),
  )
  let timer: ReturnType<typeof setTimeout> | undefined
  const expired = new Promise<'expired'>((resolve) => {
    timer = setTimeout(() => resolve('expired'), budgetMs)
  })
  try {
    const first = await Promise.race([settled, expired])
    if (first !== 'expired') return first
  } finally {
    clearTimeout(timer)
  }
  controller.abort()
  const graceMs = Math.min(1000, budgetMs)
  let graceTimer: ReturnType<typeof setTimeout> | undefined
  const graceOver = new Promise<'over'>((resolve) => {
    graceTimer = setTimeout(() => resolve('over'), graceMs)
  })
  try {
    const late = await Promise.race([settled, graceOver])
    return {
      kind: 'timeout',
      error: late === 'over' || late.kind !== 'threw' ? undefined : late.error,
    }
  } finally {
    clearTimeout(graceTimer)
  }
}

/** A value the parser handed back or threw, as data the engine reads: what cannot be read, said so. */
function asData(v: unknown, depth = 0): unknown {
  if (v === null || typeof v !== 'object')
    return typeof v === 'function'
      ? { $function: true }
      : v === undefined
        ? { $undefined: true }
        : v
  if (depth > 2) return { $deep: true }
  if (Array.isArray(v)) {
    const out: unknown[] = []
    for (let i = 0; i < v.length; i++) {
      try {
        out.push(asData(v[i], depth + 1))
      } catch (error) {
        out.push({ $unreadable: error instanceof Error ? error.message : String(error) })
      }
    }
    return out
  }
  const out: Record<string, unknown> = {}
  for (const key of ['outcome', 'message', 'line', 'remedy', 'blockIndex']) {
    try {
      if (key in v) out[key] = asData(Reflect.get(v, key), depth + 1)
    } catch (error) {
      return { $unreadable: error instanceof Error ? error.message : String(error) }
    }
  }
  return out
}

/** A number a plan cannot hold as JSON (`NaN`, `Infinity`), written as JavaScript writes it. */
function numberAsData(v: unknown): unknown {
  return typeof v === 'number' && !Number.isFinite(v) ? { $number: String(v) } : v
}

/**
 * The parser's canaries, copied as eess-md copies them (`plainCopy`): its length read once and each
 * index read in turn, whatever the array's class makes of `map` or a spread; a copy that throws is
 * said so, with its message.
 */
function canariesOf(parser: CodeBlockParser): unknown {
  try {
    const declared: unknown = member(parser, 'canaries')
    if (!Array.isArray(declared)) return []
    const source: readonly unknown[] = declared
    const length = source.length
    const copy: unknown[] = []
    for (let i = 0; i < length; i++) copy.push(source[i])
    return copy
  } catch (error) {
    return { $unreadable: error instanceof Error ? error.message : String(error) }
  }
}

/** What a parse threw, as the engine reads it: its message, and its own `remedy` and `blockIndex`. */
function thrown(error: unknown): Record<string, unknown> {
  const message = error instanceof Error ? error.message : String(error)
  const own = error !== null && typeof error === 'object' ? rec(asData(error)) : {}
  return { message, remedy: own['remedy'], blockIndex: own['blockIndex'] }
}

/**
 * `parseCodeBlocks(corpus, { language, parser, budget })`: the engine checks the options, selects
 * the blocks of the language and reads the parser's verdicts; the host runs the parser.
 */
export async function parseCodeBlocks(
  corpus: Corpus,
  options: ParseCodeBlocksOptions,
): Promise<ParsedCodeBlocks> {
  const parser = options.parser
  const budget =
    options.budget === undefined
      ? undefined
      : {
          startUpMs: numberAsData(options.budget.startUpMs),
          perBlockMs: numberAsData(options.budget.perBlockMs),
        }
  const plan = rec(
    nativeCall('parseCodeBlocks', [
      corpus,
      {
        language: options.language,
        budget,
        parser: {
          name: member(parser, 'name'),
          version: member(parser, 'version'),
          canaries: canariesOf(parser),
        },
      },
    ]),
  )
  const texts = strs(plan['texts'])
  const budgetMs = num(plan['budgetMs']) ?? 0
  const located = list(plan['blocks']).map((b) => {
    const doc = documentAt(corpus, member(b, 'doc'))
    const block = doc.codeBlocks[num(member(b, 'index')) ?? -1]
    if (block === undefined)
      throw new NativeSeamError(
        'eess-md-native parseCodeBlocks(): a block the document does not hold',
      )
    return { doc, block }
  })
  let read: Record<string, unknown> = { verdicts: null, failure: null }
  if (located.length > 0) {
    const outcome = await runParser(parser, texts, budgetMs)
    const ran =
      outcome.kind === 'returned'
        ? {
            kind: 'returned',
            values: Array.isArray(outcome.values) ? asData(outcome.values) : { $notArray: true },
            elapsedMs: outcome.elapsedMs,
          }
        : {
            kind: outcome.kind,
            ...(outcome.error === undefined ? {} : { error: thrown(outcome.error) }),
          }
    read = rec(nativeCall('readCodeBlockVerdicts', [plan, ran]))
  }
  const verdicts = Array.isArray(read['verdicts']) ? read['verdicts'] : null
  const blocks: ParsedCodeBlock[] = located.map((l, i) => {
    const v: unknown = verdicts?.[i] ?? null
    const verdict: CodeBlockVerdict | null =
      v === null ? null : Object.freeze(data<CodeBlockVerdict>(v))
    return Object.freeze({ doc: l.doc, block: l.block, verdict })
  })
  const f = read['failure']
  const failure: CodeBlockInstrumentFailure | null =
    f === null || f === undefined ? null : Object.freeze(data<CodeBlockInstrumentFailure>(rec(f)))
  const identity = Object.freeze({ name: String(plan['name']), version: String(plan['version']) })
  const documents = corpus.documents()
  const summary = String(read['summary'] ?? plan['summary'])
  const parsed: ParsedCodeBlocks = Object.freeze({
    language: String(plan['language']),
    parser: identity,
    blocks: Object.freeze(blocks),
    failure,
    documentsLoaded: documents.length,
    documents: Object.freeze([...documents]),
    summary: () => summary,
  })
  REGISTERED.add(parsed)
  PARSED_FROM.set(parsed, corpus)
  return parsed
}

/** `value.trim()`, as the engine trims a term (JavaScript's white space). */
export function nativeTrim(value: string): string {
  return text('trim', [value])
}
