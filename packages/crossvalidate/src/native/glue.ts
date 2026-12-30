/**
 * eess-crossvalidate's half of the native seam (ADR-025 clause 4; the native-only prototype). Every
 * binding is judged by eess-crossvalidate-native (`call`): the function's name and its arguments
 * as the recorder writes them (an input eess made is the chain that made it). A preset's answer is
 * its receipt before `finishPreset`, made a receipt only through the kernel's one constructor; the
 * binding then hands it to the kernel's `finishPreset` on its own line, which reports and throws
 * natively (finding 4285). A stats function's answer is its value. A function the caller wrote
 * (`extract`, `include`, `isExempt`, `entity`) is named in the plan by id and called back across
 * the seam on the element the engine names (clause 6). A call the engine does not judge is refused
 * by its reason (clause 5): no JavaScript engine answers in its place.
 */
import {
  NativeArchConfigError as ArchConfigError,
  type NativeCollectResult as CollectResult,
} from '@nielspeter/eess/internal'
import {
  nativeAskWithHost,
  nativeDecline,
  nativeJudged,
  nativeRecipes,
  nativeToPlan,
  nativeReceiptOf,
  isRecord,
  nativeMember as member,
  nativeList as list,
  nativeLacking,
} from '@nielspeter/eess/internal'
import type { NativeAsker, NativePlanContext } from '@nielspeter/eess/internal'
import type { FileEntry } from '../files.js'
import type { ExtractedTestCitation, TestCitationSite } from '../gherkin-ts.js'
import type { ExtractedCitation } from '../md-gherkin.js'

const DIALECT = 'eess-crossvalidate'
/** eess-crossvalidate's engine, and the form of its answers that is read here (ADR-025 clause 3). */
const ASKER: NativeAsker = { dialect: DIALECT, answers: 1 }

/** What the host throws where the engine says the binding threw, its message kept. */
class NativeBindingError extends Error {}

/** What the host throws where the engine names an element the arguments do not hold: a fault of the seam. */
class NativeSeamError extends Error {}

/** What the engine's answer must hold, or a refusal that names what it lacked (clause 5). */
function lacking(fn: string, what: string): never {
  return nativeLacking(DIALECT, `${fn}()`, what)
}

/**
 * Arguments as data. An option the package's own default stands for (`extract: defaultExtract`)
 * is the default: left out, as the binding reads it.
 */
function argsOf(
  fn: string,
  args: readonly unknown[],
  defaults: readonly unknown[],
  hosts: unknown[],
): unknown[] {
  const ctx: NativePlanContext = {
    opaque: [],
    unrecorded: [],
    // A function the caller wrote: named by its id, called back.
    refer: (v) => {
      if (typeof v !== 'function' || nativeRecipes.has(v)) return undefined
      hosts.push(v)
      return { host: hosts.length - 1 }
    },
  }
  const plan = args.map((a) => {
    // An input eess made (a corpus, a project, a feature set, a diagram) is the call that made it.
    if (
      a !== null &&
      typeof a === 'object' &&
      !nativeRecipes.has(a) &&
      !Array.isArray(a) &&
      Object.getPrototypeOf(a) === Object.prototype
    ) {
      // An option that is a function the caller wrote: named by its id (`toPlan` reads a whole
      // object holding one as not data).
      const kept = Object.fromEntries(
        Object.entries(a)
          .filter(([, v]) => !defaults.includes(v))
          .map(([k, v]: [string, unknown]) => [
            k,
            typeof v === 'function' && !nativeRecipes.has(v)
              ? (hosts.push(v), { host: hosts.length - 1 })
              : v,
          ]),
      )
      return nativeToPlan(kept, ctx)
    }
    return defaults.includes(a) ? null : nativeToPlan(a, ctx)
  })
  if (ctx.unrecorded.length > 0) {
    return nativeDecline(
      DIALECT,
      `${fn}()`,
      'value-not-data',
      `an input made where the recorder does not reach: ${ctx.unrecorded[0] ?? ''}`,
    )
  }
  if (ctx.opaque.length > 0) {
    return nativeDecline(
      DIALECT,
      `${fn}()`,
      'value-not-data',
      `${fn}() was given ${ctx.opaque[0] ?? 'a value that is not data'}`,
    )
  }
  return plan
}

/** One `call`: the engine's answer, a decline by its reason, or the error the binding throws. */
function called(
  fn: string,
  args: readonly unknown[],
  defaults: readonly unknown[],
): Record<string, unknown> {
  const hosts: unknown[] = []
  const plan = argsOf(fn, args, defaults, hosts)
  // What the caller's function threw: thrown again, the same object (its class, message, fields).
  const { answer, thrown } = nativeAskWithHost(
    ASKER,
    `${fn}()`,
    { op: 'call', function: fn, args: plan },
    hosts.length === 0 ? undefined : (call) => answerHost(call, hosts, args, NAMED.has(fn)),
  )
  if (typeof answer['refused'] === 'string') {
    return nativeDecline(DIALECT, `${fn}()`, answer['refused'], String(answer['detail']))
  }
  nativeJudged(DIALECT)
  if (typeof answer['threw'] === 'string') {
    if (answer['by'] === 'host' && thrown !== undefined) throw thrown.error
    // The binding's own error, its class kept (finding 4590).
    if (answer['class'] === 'ArchConfigError')
      throw new ArchConfigError(String(answer['subject']), answer['threw'])
    throw new NativeBindingError(answer['threw'])
  }
  return answer
}

/** A preset's receipt before `finishPreset`, through the kernel's one constructor (clause 4). */
export function nativeReceipt(
  fn: string,
  args: readonly unknown[],
  defaults: readonly unknown[] = [],
): CollectResult {
  const r = called(fn, args, defaults)['receipt']
  return nativeReceiptOf(isRecord(r) ? r : lacking(fn, 'receipt'), true)
}

/** A function's value, as the engine answers it. */
function nativeValue(
  fn: string,
  args: readonly unknown[],
  defaults: readonly unknown[] = [],
): unknown {
  return called(fn, args, defaults)['returned']
}

/**
 * A stats function's counts (`scenarioTestStats`, `tableErStats`, …): each count the caller reads,
 * by name and in eess's order, checked to be a number.
 */
export function nativeCounts(
  fn: string,
  args: readonly unknown[],
  defaults: readonly unknown[],
  keys: readonly string[],
): (key: string) => number {
  const value = nativeValue(fn, args, defaults)
  const counts = new Map(keys.map((k) => [k, member(value, k)]))
  return (key) => {
    const n = counts.get(key)
    return typeof n === 'number' ? n : lacking(fn, `count "${key}"`)
  }
}

/** `files(opts)`'s selection: each file's paths, and whether the walk found none. */
export function nativeFiles(args: readonly unknown[]): {
  elements: FileEntry[]
  sourceEmpty: boolean
} {
  const value = nativeValue('files', args)
  const elements = list(member(value, 'elements'))
  const files = elements.filter(
    (e): e is FileEntry =>
      isRecord(e) && typeof e['path'] === 'string' && typeof e['absPath'] === 'string',
  )
  if (files.length !== elements.length) return lacking('files', 'file entry')
  return { elements: files, sourceEmpty: member(value, 'sourceEmpty') === true }
}

/** gherkin-ts's default `extract`: the feature path and scenario title an `it()` title cites, or none. */
export function nativeTestCitation(itTitle: string): ExtractedTestCitation | undefined {
  const value = nativeValue('gherkinTsDefaultExtract', [itTitle])
  if (value === null) return undefined
  return isRecord(value) && typeof value['path'] === 'string' && typeof value['title'] === 'string'
    ? { path: value['path'], title: value['title'] }
    : lacking('gherkinTsDefaultExtract', 'citation')
}

/** md-gherkin's default `extract`: each citation on a line, its path and the title it names, if any. */
export function nativeCitations(line: string): ExtractedCitation[] {
  return list(nativeValue('mdGherkinDefaultExtract', [line])).map((c) => {
    const path = member(c, 'path')
    const title = member(c, 'title')
    if (typeof path !== 'string' || !(title === undefined || typeof title === 'string'))
      return lacking('mdGherkinDefaultExtract', 'citation')
    return title === undefined ? { path } : { path, title }
  })
}

/** `citedScenarioSites(…)`: each cited scenario's key and the test that cites it. */
export function nativeSites(
  args: readonly unknown[],
  defaults: readonly unknown[],
): [string, TestCitationSite][] {
  return list(nativeValue('citedScenarioSites', args, defaults)).map((pair) => {
    const [key, site] = list(pair)
    const title = member(site, 'title')
    const file = member(site, 'file')
    const line = member(site, 'line')
    if (
      typeof key !== 'string' ||
      typeof title !== 'string' ||
      typeof file !== 'string' ||
      typeof line !== 'number'
    ) {
      return lacking('citedScenarioSites', 'citation site')
    }
    return [key, { title, file, line }]
  })
}

/**
 * The engine's call back (clause 6): the caller's function `fn`, run on the elements the engine
 * names, each the caller's own object: a scenario of the feature set among the arguments (by path
 * and line), a document of the corpus among them (by path), or a text as it is.
 */
function answerHost(
  call: Record<string, unknown>,
  hosts: readonly unknown[],
  args: readonly unknown[],
  names: boolean,
): Record<string, unknown> {
  const fn = hosts[Number(call['fn'])]
  if (typeof fn !== 'function')
    return { threw: 'the engine named a function this call does not hold' }
  // Every call the engine asks for, in one crossing of the seam.
  const values = list(call['each']).map((one) => {
    const elements = list(one).map((a) => elementOf(a, args))
    if (elements.some((e) => e === undefined))
      throw new NativeSeamError('the engine named an element the arguments do not hold')
    const value: unknown = Reflect.apply(fn, undefined, elements)
    if (names) return written(value)
    // As 1.0 wrote it: the rest is `JSON.stringify`'s, which throws where it threw.
    return value === undefined ? null : value
  })
  return { values }
}

/**
 * The functions whose engine side reads what {@link written} names: md↔mermaid-er's, whose one
 * function of the caller's is `entity`, and md↔gherkin's, whose one is `extract` (bug 1040). Every
 * other function's answer is written as 1.0 wrote it, so nothing it is handed has changed; gherkin↔ts's
 * three come here when their readers decide the kind too (bug 1041).
 */
const NAMED: ReadonlySet<string> = new Set([
  'tableErAgree',
  'tableErStats',
  'scenarioCitationsResolve',
  'scenarioCitationStats',
])

/** How deep an answer is written: a list of records and their members (`extract`'s citations). */
const WRITTEN_DEEP = 3

/** The members this wire names a value by. A caller's record of one such member is marked its own. */
const NAMES: ReadonlySet<string> = new Set(['$null', '$number', '$bigint', '$opaque', '$deep'])

/**
 * What the caller's function answered, for an engine that decides what kind its place takes
 * ({@link NAMED}): nothing may reach it as another value than it was (bug 1040).
 *
 * Each value is first what `JSON.stringify` writes in its place ({@link asJson}), as 1.0 read it.
 * Then: `undefined` is `null`, as it always was on this wire, and a value JSON would write as
 * `null`, drop or refuse is named. `null` is `{ $null: true }`: eess-md's host sends the other pair
 * (`undefined` tagged, `null` bare), and this wire keeps `undefined` bare, as 1.0 sent it and as a
 * host whose "none" is `null` sends it. A number that is not finite is `{ $number }`, a bigint
 * `{ $bigint }`, a function or a symbol `{ $opaque }`, as eess-md's host names them; a promise is
 * `{ $opaque: 'promise' }`, since no function here is awaited. A record's member that is
 * `undefined` is left out, as a spread of the record reads it. Deeper than {@link WRITTEN_DEEP}
 * nothing is read: `{ $deep: true }`, which also ends a value that holds itself. A caller's own
 * record of one member with one of these names is sent with `$own` beside it, so the engine reads
 * a record and never a name.
 */
function written(value: unknown): unknown {
  return named(asJson(value), 0)
}

/** {@link written} of a value {@link asJson} has read, `level` deep. */
function named(read: unknown, level: number): unknown {
  if (read === undefined) return null
  if (typeof read === 'string' || typeof read === 'boolean') return read
  if (typeof read === 'number') return Number.isFinite(read) ? read : { $number: String(read) }
  if (typeof read === 'bigint') return { $bigint: String(read) }
  if (typeof read !== 'object') return { $opaque: typeof read }
  if (read === null) return { $null: true }
  if (classOf(read) === 'Promise') return { $opaque: 'promise' }
  if (level >= WRITTEN_DEEP) return { $deep: true }
  if (Array.isArray(read)) return Array.from(read, (v: unknown) => named(asJson(v), level + 1))
  const members = Object.entries(read)
    .map(([k, v]: [string, unknown]): [string, unknown] => [k, asJson(v)])
    .filter(([, v]) => v !== undefined)
    .map(([k, v]): [string, unknown] => [k, named(v, level + 1)])
  const [only] = members
  if (members.length === 1 && only !== undefined && NAMES.has(only[0])) members.push(['$own', true])
  return Object.fromEntries(members)
}

/** The class a value says it is of (`Object.prototype.toString`), in whatever realm it was made. */
const classOf = (value: object): string => Object.prototype.toString.call(value).slice(8, -1)

/**
 * The value `JSON.stringify` writes in place of `value`: what its `toJSON` answers, asked once, of
 * an object or a function, and the primitive a `String`, `Number` or `Boolean` object holds, of
 * any realm. Any other value is itself.
 */
function asJson(value: unknown): unknown {
  if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return value
  const toJSON: unknown = Reflect.get(value, 'toJSON')
  const read: unknown = typeof toJSON === 'function' ? Reflect.apply(toJSON, value, ['']) : value
  if (read === null || typeof read !== 'object') return read
  switch (classOf(read)) {
    case 'String':
      return String.prototype.toString.call(read)
    case 'Number':
      return Number.prototype.valueOf.call(read)
    case 'Boolean':
      return Boolean.prototype.valueOf.call(read)
    default:
      return read
  }
}

/** What the argument holding a method `name` answers of it (`scenarios()`, `documents()`), or `[]`. */
function listed(args: readonly unknown[], name: string): unknown[] {
  for (const x of args) {
    const f = member(x, name)
    if (typeof f === 'function') return list(Reflect.apply(f, x, []))
  }
  return []
}

function elementOf(a: unknown, args: readonly unknown[]): unknown {
  if (typeof a === 'string') return a
  if (a === null || typeof a !== 'object') return undefined
  const scenario = member(a, 'scenario')
  if (scenario !== undefined) {
    return listed(args, 'scenarios').find(
      (s) =>
        member(s, 'relPath') === member(scenario, 'relPath') &&
        member(s, 'line') === member(scenario, 'line'),
    )
  }
  const document = member(a, 'document')
  if (document !== undefined) {
    return listed(args, 'documents').find((d) => member(d, 'relPath') === document)
  }
  return undefined
}
