/**
 * eess-md's half of the native seam (ADR-025 clause 4; seam build step 6, native-only prototype).
 * Every rule of an eess-md builder is judged by eess-md-native: its corpus is handed over once (the
 * `corpus` operation, by id), the rule as its recorded chain (`judge`, `unfiltered`: the evidenced
 * receipt before the filters), and the kernel's terminal filters and reports what came back. A rule
 * the engine does not judge fails by the reason (clause 5): nothing else answers it.
 */
import type { CollectResult, ElementInfo, Selection } from '@nielspeter/eess'
import { ArchConfigError } from '@nielspeter/eess'
import {
  nativeAssertsCardinality as assertsCardinality,
  refuseUndecided,
} from '@nielspeter/eess/internal'
import {
  nativePredicateJudged as judged,
  nativeIsAsked as isAsked,
  nativeRaisedOf as raisedOf,
} from '@nielspeter/eess/internal'
import {
  nativeAskRead,
  nativeDataCopy,
  nativeDecline,
  nativeJudged,
  nativeRecipes,
  nativeChainToPlan,
  nativeToPlan,
  nativeFindingsReceipt,
  nativeAskWithHost,
  registerNativeCollector,
  nativeDialectBuilders,
  registerNativePreset,
  nativeAdopterWrote,
  nativeSubjectOf as subjectOf,
  nativeHandle,
  nativeWritten,
  nativeMemberWrites,
  nativeRunState,
} from '@nielspeter/eess/internal'
import type { NativePlanContext, NativeStep } from '@nielspeter/eess/internal'
import { CorpusRuleBuilder } from './builders/corpus-rule-builder.js'
import { DocsRuleBuilder } from './builders/docs.js'
import { LinkRuleBuilder } from './builders/links.js'
import { RowsRuleBuilder } from './builders/rows.js'
import { TaskItemRuleBuilder } from './builders/task-items.js'
import type { Corpus } from './corpus.js'
import type { MdDocument } from './model/document.js'
import {
  corpusOfDocument,
  documentOf,
  documentsByPath,
  engineRef,
  ticketOf,
} from './native-documents.js'
import { registerNativeCall } from './native-call.js'
import { registerRefusedAtCall } from './native-record.js'
import { registerSelectedTest, registerDescriber, registerUndecided } from './recorded.js'
import { CodeBlockRuleBuilder } from './builders/code-blocks.js'
import { MentionRuleBuilder } from './builders/mentions.js'
import { SectionRuleBuilder } from './builders/sections.js'
import { TermRuleBuilder } from './builders/vocabulary.js'
import { PointerRuleBuilder } from './builders/pointers.js'
import type { ParsedCodeBlocks } from './model/code-block-parse.js'
import { PARSED_FROM, isParsedCodeBlocks } from './native-functions.js'
import { UNKNOWN } from './builders/unread.js'
import { callMethod, engineElements, list, member, num, rec, strs } from './native-read.js'

/** What `String` writes of an answer's member, whatever JSON gave (the engine's text, as a rule). */
function answerText(v: unknown): string {
  return String(v)
}

const DIALECT = 'eess-md'

const isCorpus = (v: object): v is Corpus =>
  typeof member(v, 'documents') === 'function' &&
  typeof member(v, 'root') === 'string' &&
  member(v, 'fileIndex') instanceof Set

/** The blocks one `parseCodeBlocks` call parsed: eess-md's own registry of them says so. */
const isParsed = (v: object): v is ParsedCodeBlocks => isParsedCodeBlocks(v)

/**
 * What a handle holds: one held corpus per distinct content (root, globs, documents), however many
 * corpus objects the program built with it, so a corpus built again per test is handed over once
 * (a held corpus copies its documents' parses); dropped when the last corpus object that names it
 * is collected (finding 4164).
 */
interface Holding {
  id: string
  users: number
}
const holdings = new WeakMap<object, Map<string, Holding>>()
/** Per corpus object, per handle: the held id, or why it could not be handed over. */
const sent = new WeakMap<object, WeakMap<object, { id?: string; reason?: string }>>()
let next = 0
const released = new FinalizationRegistry<{ handle: WeakRef<object>; key: string }>(
  ({ handle, key }) => {
    const h = handle.deref()
    const map = h === undefined ? undefined : holdings.get(h)
    const holding = map?.get(key)
    if (h === undefined || map === undefined || holding === undefined) return
    holding.users--
    if (holding.users > 0) return
    map.delete(key)
    try {
      callMethod(
        h,
        'judge',
        JSON.stringify({ version: 'eess-plan/1', dialect: DIALECT, op: 'drop', id: holding.id }),
      )
    } catch (error) {
      void error // deliberate: the handle is gone, and with it what it held
    }
  },
)

/** The id the engine holds `c` by on the current handle, handing it over if need be; or why not. */
function heldId(c: Corpus, subject: string): { id?: string; reason?: string } {
  const handle = nativeHandle()
  let mine = sent.get(c)
  if (mine === undefined) {
    mine = new WeakMap()
    sent.set(c, mine)
  }
  const known = mine.get(handle)
  if (known !== undefined) return known
  const request = corpusRequest(c)
  let answer: { id?: string; reason?: string }
  if (typeof request === 'string') answer = { reason: request }
  else {
    const key = request.key
    let map = holdings.get(handle)
    if (map === undefined) {
      map = new Map()
      holdings.set(handle, map)
    }
    let holding = map.get(key)
    if (holding === undefined) {
      const id = `c${String(next++)}`
      const said = nativeAskRead(DIALECT, subject, { op: 'corpus', id, ...request.body })
      if (said['ok'] === true) {
        holding = { id, users: 0 }
        map.set(key, holding)
      } else answer = { reason: `the engine does not hold this corpus: ${String(said['reason'])}` }
    }
    if (holding !== undefined) {
      holding.users++
      released.register(c, { handle: new WeakRef(handle), key })
      answer = { id: holding.id }
    } else answer ??= { reason: 'the engine does not hold this corpus' }
  }
  mine.set(handle, answer)
  return answer
}

/**
 * The `corpus` request for `c` (`body`: the ticket the engine loaded it by, finding 4313) and the key
 * of its content (the same corpus content is one held corpus on a handle); or why it cannot be
 * handed over.
 */
function corpusRequest(c: Corpus): { body: Record<string, unknown>; key: string } | string {
  const recipe = nativeRecipes.get(c)
  const made = recipe !== undefined && recipe.length === 1 ? recipe[0] : undefined
  if (made === undefined) return 'a corpus built by hand (no corpus()/corpusFromText() call)'
  // Its roots and ignore globs are the ones the engine loaded it with (finding 5302), and a text
  // corpus is told by the texts the engine holds, never by its root (finding 5596).
  const ticket = ticketOf(c)
  if (ticket === undefined) return 'a corpus the engine did not load'
  return { body: { ticket: ticket.ticket }, key: ticket.key }
}

/**
 * A predicate or condition the adopter wrote (the kernel's `nativeAdopterWrote`). One that can also
 * leave a subject undecided (`undecided`, ADR-021) answers with its causes where it cannot judge a
 * subject, as the kernel's membership asks it (`answerHost`).
 */
const handWritten = nativeAdopterWrote

/** Where in the chain the first value that is not data sits: `entry().…step()`. */
function whereOpaque(plan: { chain: unknown[] }): string {
  const steps = plan.chain
  const holds = (v: unknown): boolean =>
    Array.isArray(v)
      ? v.some(holds)
      : v !== null && typeof v === 'object'
        ? 'opaque' in v || Object.values(v).some(holds)
        : false
  const at = steps.findIndex((s) => list(member(s, 'args')).some(holds))
  const name = (s: unknown): string => {
    const n: unknown = member(s, 'name') ?? ''
    return String(n)
  }
  return at < 0 ? '' : ` in ${name(steps[0])}()….${name(steps[at])}()`
}

/** A builder's rule as a plan, its hand-written functions by id, and its one corpus. */
interface Planned {
  plan: { chain: unknown[] }
  hosts: object[]
  /** The `inDocuments(p)` each host function was handed inside, by its id: its memo is that lift's (finding 4695). */
  lifts: (object | undefined)[]
  /** The values a plan names by reference (`{ $host: n }`): a selection's elements, handed back as they are. */
  values: unknown[]
  /** None only for a step checked at the call that names no corpus (`refusedAtCall`). */
  corpus: Corpus | undefined
}

/** A plain object (not a class instance, not an array). */
const isPlain = (v: object): boolean => {
  if (Array.isArray(v) || typeof v === 'function') return false
  const proto: unknown = Object.getPrototypeOf(v)
  return proto === Object.prototype || proto === null
}

/** A selection (`{ elements, label, identify }`, `Selection<R>`): its elements are the caller's, by reference. */
const isSelection = (
  v: object,
): v is { elements: readonly unknown[]; label: unknown; identify: unknown } =>
  isPlain(v) && Array.isArray(member(v, 'elements')) && typeof member(v, 'identify') === 'function'

/** The rule `builder` writes, ready for the engine; a rule that cannot be handed over is declined. */
function planOf(builder: object, subject: string, tally: string): Planned {
  const steps = nativeRecipes.get(builder)
  if (steps === undefined) {
    return nativeDecline(
      tally,
      subject,
      'value-not-data',
      `a ${builder.constructor.name} made outside the recorded entry points`,
    )
  }
  return planOfSteps(steps, subject, tally)
}

/**
 * What eess-md refuses of a step when it is written (finding 5205): the engine checks the step's
 * arguments as eess-md checks them at the call (`judge` kind `validate`), and its refusal is thrown
 * here, at the caller's call. `builder` is the chain the step is written on; none for a function
 * eess-md exports. A chain the recorder did not make is not checked here: it declines when judged.
 */
function refusedAtCall(builder: object | undefined, name: string, args: readonly unknown[]): void {
  const before = builder === undefined ? [] : nativeRecipes.get(builder)
  if (before === undefined) return
  const steps: NativeStep[] = [
    ...before,
    { name, ...(builder === undefined ? { from: '@nielspeter/eess-md' } : {}), args: [...args] },
  ]
  // Planned as the rule is (its corpus held, its functions named), without the declines a judged
  // rule makes: what cannot be planned is not checked here.
  let planned: Planned
  try {
    planned = planOfSteps(steps, `${name}()`, DIALECT, false)
  } catch (error) {
    void error // deliberate: a step that cannot be planned is declined, by its reason, when the rule is judged
    return
  }
  const answer = nativeAskRead(DIALECT, `${name}()`, {
    op: 'judge',
    kind: 'validate',
    plan: planned.plan,
  })
  if (typeof answer['refused'] === 'string') throw new ArchConfigError(name, answer['refused'])
}

function planOfSteps(
  steps: readonly NativeStep[],
  subject: string,
  tally: string,
  needsCorpus = true,
): Planned {
  const corpora: Corpus[] = []
  let unheld: string | undefined
  /** The hand-written functions of this rule, by the id the plan names them with. */
  const hosts: object[] = []
  const lifts: (object | undefined)[] = []
  /** The `inDocuments(p)` being planned: the functions inside it are kept by its memo. */
  let lifting: object | undefined
  const values: unknown[] = []
  const ctx: NativePlanContext = {
    opaque: [],
    unrecorded: [],
    refer: (v) => {
      // A document or a tree the engine read: named, never sent (finding 5209).
      const named = engineRef(v)
      if (named !== undefined) return named
      // `inDocuments(p)` memoizes `p` per document, one memo per call (finding 4695): the functions
      // inside it are named with the lift they belong to.
      const lift = nativeRecipes.get(v)
      if (lift?.length === 1 && lift[0]?.name === 'inDocuments') {
        const outer = lifting
        lifting = v
        try {
          return { chain: nativeChainToPlan(lift, ctx) }
        } finally {
          lifting = outer
        }
      }
      // A function the caller wrote (a key, a `normalize`, a fix's `target`): called back by the engine
      // on what it names (decision 4200 item 3), its text kept, so a text the engine stands in for
      // stays judged without a call.
      if (typeof v === 'function' && !nativeRecipes.has(v)) {
        hosts.push(v)
        lifts.push(lifting)
        let source: string | null
        try {
          source = Function.prototype.toString.call(v)
        } catch (error) {
          void error // deliberate: a function whose text cannot be read is called back without it
          source = null
        }
        return { host: hosts.length - 1, as: 'function', description: '', source }
      }
      if (isSelection(v)) {
        // A selection's elements are the caller's own values: named by reference, never copied.
        const elements = v.elements.map((e) => {
          values.push(e)
          return { $host: values.length - 1 }
        })
        const { elements: _elements, ...rest } = v
        void _elements // named by reference above, not copied
        return { ...rec(nativeToPlan(rest, ctx)), elements }
      }
      if (handWritten(v)) {
        hosts.push(v)
        lifts.push(lifting)
        // `satisfy()` reads an object with `test` as a predicate wherever it is given.
        // What the selector diagnosis reads of any predicate rides along as data: its declared
        // globs and its origin label.
        const globs = member(v, 'globs')
        const originLabel = member(v, 'originLabel')
        return {
          host: hosts.length - 1,
          description: answerText(member(v, 'description') ?? ''),
          as: 'test' in v ? 'predicate' : 'condition',
          // Whether a selection holding it is three-valued: `partition` reads `p.undecided` (ADR-021);
          // `false` where it is present and not truthy, which `inDocuments(p)` reads (finding 5714).
          ...('test' in v && member(v, 'undecided') !== undefined
            ? { undecided: Boolean(member(v, 'undecided')) }
            : {}),
          ...(globs !== undefined && globs !== null && typeof globs === 'object'
            ? { globs: nativeDataCopy(globs) }
            : {}),
          ...(typeof originLabel === 'string' ? { originLabel } : {}),
          // A condition marked as asserting cardinality (`marksAssertsCardinality`), as `notExist()` is.
          ...(!('test' in v) && assertsCardinality(v) ? { cardinality: true } : {}),
        }
      }
      const parsed = isParsed(v) ? v : undefined
      const c = parsed === undefined ? v : PARSED_FROM.get(parsed)
      if (c === undefined || !isCorpus(c)) return undefined
      if (!corpora.includes(c)) corpora.push(c)
      const h = heldId(c, subject)
      if (h.id === undefined) {
        unheld = h.reason ?? 'the engine does not hold this corpus'
        return { corpus: '' }
      }
      // The blocks one `parseCodeBlocks` call parsed (finding 4632): the parse is the host's (the
      // caller's parser), its verdicts handed over as data, block by block, in its order.
      if (parsed !== undefined) return { parsed: parsedData(parsed, h.id) }
      return { corpus: h.id }
    },
  }
  // An options object holding a function (`{ fix }`, `{ normalize }`, `{ anchorRule }`) is read member
  // by member, each function a host function: wrapped here so `refer` sees the object first.
  const refer = ctx.refer
  ctx.refer = (v) => {
    const named = refer?.(v)
    if (named !== undefined) return named
    if (
      isPlain(v) &&
      !nativeRecipes.has(v) &&
      Object.values(v).some((x: unknown) => typeof x === 'function' && !nativeRecipes.has(x))
    ) {
      return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, nativeToPlan(x, ctx)]))
    }
    return undefined
  }
  const plan = { chain: nativeChainToPlan(steps, ctx) }
  if (ctx.unrecorded.length > 0) {
    return nativeDecline(
      tally,
      subject,
      'value-not-data',
      `a rule built where the recorder does not reach (inside a preset, or by a \`new\`): ${ctx.unrecorded[0] ?? ''}`,
    )
  }
  if (ctx.opaque.length > 0) {
    return nativeDecline(
      tally,
      subject,
      'value-not-data',
      `${ctx.opaque[0] ?? 'a value that is not data'}${whereOpaque(plan)}`,
    )
  }
  // The rule's corpus is its entry's (the first the plan names); another (a vocabulary's) is handed
  // over too, and the plan names it by its id.
  const corpus = corpora[0]
  if (corpus === undefined) {
    if (!needsCorpus) return { plan, hosts, lifts, values, corpus: undefined }
    return nativeDecline(tally, subject, 'rule-kind-not-ported', 'a rule over no corpus')
  }
  if (unheld !== undefined) return nativeDecline(tally, subject, 'rule-kind-not-ported', unheld)
  return { plan, hosts, lifts, values, corpus }
}

/**
 * One request with this rule's host: the engine's answer, or, when a hand-written function threw,
 * that function's own error, thrown again (as eess-md's own run lets it pass).
 */
function askWithHost(
  subject: string,
  request: Record<string, unknown>,
  planned: Planned,
): Record<string, unknown> {
  const { hosts, lifts, values, corpus } = planned
  const { answer, thrown } = nativeAskWithHost(
    DIALECT,
    subject,
    request,
    hosts.length === 0
      ? undefined
      : (call) => {
          // What eess-md throws reading a cause that is `null` or `undefined` (finding 5711).
          if (call['call'] === 'raise') throw raisedOf(call['error'])
          return answerHost(call, hosts, lifts, values, corpus)
        },
  )
  if (thrown !== undefined) throw thrown.error
  return answer
}

/** `ParsedCodeBlocks` as the engine reads it: each block by its document's path. */
function parsedData(p: ParsedCodeBlocks, corpus: string): Record<string, unknown> {
  return {
    corpus: { corpus },
    language: p.language,
    parser: { name: p.parser.name, version: p.parser.version },
    failure: p.failure === null ? null : { cause: p.failure.cause, remedy: p.failure.remedy },
    blocks: p.blocks.map((b) => ({
      doc: b.doc.relPath,
      line: b.block.line,
      value: b.block.value,
      verdict: b.verdict,
    })),
  }
}

function collect(builder: object): CollectResult {
  const subject = subjectOf(builder)
  const planned = planOf(builder, subject, DIALECT)
  const outer = heldMembers
  heldMembers = []
  const held = heldMembers
  let answer: Record<string, unknown>
  try {
    answer = askWithHost(
      subject,
      { op: 'judge', kind: 'rule', plan: planned.plan, unfiltered: true },
      planned,
    )
  } finally {
    heldMembers = outer
  }
  if (answer['judged'] !== true) {
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(answer['reason']))
  }
  if (answer['refused'] !== undefined && answer['refused'] !== null) {
    // The rule is misconfigured: the engine's refusal, thrown as eess-md throws it.
    nativeJudged(DIALECT)
    throw new ArchConfigError(subject, answerText(answer['refused']))
  }
  if (answer['threw'] !== undefined && answer['threw'] !== null) {
    return nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `the native run throws findings, which this seam does not yet hand over: ${answerText(answer['threw']).slice(0, 80)}`,
    )
  }
  nativeJudged(DIALECT)
  // An undecided subject's causes are findings of the receipt (each `bypassFilters`), and
  // `undecided` counts them, as eess-md's `collectViolations` hands them to the terminal (ADR-021).
  return withHeldMembers(nativeFindingsReceipt(answer, true), held)
}

/**
 * The engine's call back (decision 4200 item 3): the adopter's own function, run on elements the
 * engine names by their views (`elementOf`). Its answer is data: memberships (`null` where the
 * function read what an unread element cannot say), findings, or the values a function returned.
 */
function answerHost(
  call: Record<string, unknown>,
  hosts: object[],
  lifts: readonly (object | undefined)[],
  values: readonly unknown[],
  corpus: Corpus | undefined,
): Record<string, unknown> {
  // A cause's member the host holds, written where a reader of stock writes it (finding 5758).
  if (call['call'] === 'write') return nativeMemberWrites(heldMembers, call)
  const fn = hosts[Number(call['fn'])]
  if (fn === undefined) return { threw: 'the engine named a function this rule does not hold' }
  // A call outside a rule may name no corpus: its functions are called on plain data (finding 5209).
  const byPath = corpus === undefined ? new Map<string, MdDocument>() : documentsByPath(corpus)
  if (call['call'] === 'apply' && typeof fn === 'function') {
    // A function of its arguments: each call's arguments as the engine names them, plain data as is.
    const calls = list(call['args']).map((args) =>
      list(args).map((a) => valueOf(a, byPath, values)),
    )
    if (calls.some((args) => args.some((a) => a === MISSING)))
      return { threw: 'the engine named an element this corpus does not hold' }
    // A function that reads what an unread element cannot say (`asSeen`) throws `UNKNOWN`: no value.
    // Each value JSON cannot hold is tagged (`returned`), and the answer says so (finding 4992).
    return {
      values: calls.map((args) => {
        try {
          return returned(Reflect.apply(fn, undefined, args))
        } catch (error) {
          if (error === UNKNOWN) return { $unknown: true }
          throw error
        }
      }),
      tagged: true,
    }
  }
  if (typeof fn === 'function')
    return { threw: `the engine asked a ${String(call['call'])} of a plain function` }
  const elements = list(call['elements']).map((v) => elementOf(v, byPath, values))
  if (elements.some((e) => e === undefined))
    return { threw: 'the engine named an element this corpus does not hold' }
  const test = member(fn, 'test')
  const evaluate = member(fn, 'evaluate')
  if (call['call'] === 'test' && typeof test === 'function') {
    // As the context that reads the answer asks the predicate (`read`). An unread element
    // (`asSeen`) throws `UNKNOWN` from a field nobody knows: no answer for it.
    const read = call['read']
    const reader = isAsked(fn) ? judged(fn, read, causeMember) : undefined
    const judge = (element: unknown): unknown => {
      try {
        return reader === undefined ? false : reader(element)
      } catch (error) {
        if (error === UNKNOWN) return null
        throw error
      }
    }
    // A lift's predicate (`inDocuments(p)`) is asked once per document, as that lift's memo asks it.
    const memo = call['memo'] === true ? memoOf(lifts[Number(call['fn'])] ?? fn, fn) : undefined
    const answered = (e: unknown): unknown => {
      if (memo === undefined || e === null || typeof e !== 'object') return judge(e)
      if (memo.has(e)) return memo.get(e)
      const answer = judge(e)
      memo.set(e, answer)
      return answer
    }
    // A lift whose `test()` refuses a cause (`until: 'causes'`): no document after the first that
    // gives one is asked, as stock's refusal ends the rule there (finding 5849).
    if (call['until'] === 'causes') {
      const values: unknown[] = []
      for (const e of elements) {
        const answer = answered(e)
        values.push(answer)
        if (Array.isArray(answer) && answer.length > 0) break
      }
      return { values }
    }
    return { values: elements.map(answered) }
  }
  if (call['call'] === 'evaluate' && typeof evaluate === 'function') {
    const violations: unknown = Reflect.apply(evaluate, fn, [elements, call['context']])
    // Each finding's own keys, in its order: JSON leaves out a key whose value is `undefined`, and
    // the object eess-md keeps has exactly these (finding 4501).
    const keys = Array.isArray(violations)
      ? violations.map((v: unknown) =>
          v !== null && typeof v === 'object' ? Object.keys(v) : null,
        )
      : undefined
    // A member that is not a primitive (or a bigint) is the caller's own value, held here and
    // written where a reader of stock writes it, as a cause's is (finding 5863).
    return {
      violations: Array.isArray(violations) ? violations.map(holdingMembers) : violations,
      ...(keys === undefined ? {} : { keys }),
    }
  }
  return { threw: `the engine asked a ${String(call['call'])} of a function that has none` }
}

/**
 * The members of causes that are not primitives (an object, a function, a symbol) or a bigint,
 * held while the rule is judged: the engine names each by its place (`{ $member: { held } }`), and
 * the finding it makes hands the caller's own value back (finding 5737).
 */
let heldMembers: unknown[] = []

/**
 * A cause's member as the engine reads it: as `returned` tags it, or held, by its place; the
 * engine asks the host to write it where each reader of stock writes it (`write`, finding 5758).
 */
function causeMember(v: unknown): unknown {
  if (
    v === null ||
    (typeof v !== 'object' &&
      typeof v !== 'function' &&
      typeof v !== 'symbol' &&
      typeof v !== 'bigint')
  )
    return returned(v)
  heldMembers.push(v)
  return { $member: { held: heldMembers.length - 1 } }
}

/** A condition's finding with each of its four members that JSON does not hold as it is held (`causeMember`). */
function holdingMembers(v: unknown): unknown {
  if (v === null || typeof v !== 'object') return v
  const odd = MEMBERS.filter((k) => isHeld(Reflect.get(v, k)))
  if (odd.length === 0) return v
  return { ...v, ...Object.fromEntries(odd.map((k) => [k, causeMember(Reflect.get(v, k))])) }
}
const MEMBERS = ['element', 'file', 'line', 'message'] as const
const isHeld = (v: unknown): boolean =>
  v !== null &&
  (typeof v === 'object' ||
    typeof v === 'function' ||
    typeof v === 'symbol' ||
    typeof v === 'bigint')

/**
 * Each member of a finding the engine names as held (`{ $member: { held } }`) as the caller's own
 * value; `named`: what the engine named each finding's members by, where that is not the finding.
 */
function withHeldMembers<R extends readonly object[]>(
  receipt: R,
  held: readonly unknown[],
  named: readonly unknown[] = receipt,
): R {
  receipt.forEach((v, i) => {
    for (const k of ['element', 'file', 'line', 'message']) {
      const tag = member(Reflect.get(Object(named[i]), k), '$member')
      const at = num(member(tag, 'held'))
      if (at !== undefined && at < held.length) Reflect.set(v, k, held[at])
    }
  })
  return receipt
}

/** Each lifted predicate's answers, by its `inDocuments(p)` call and document (that lift's memo). */
const memos = new WeakMap<object, WeakMap<object, WeakMap<object, unknown>>>()
function memoOf(lift: object, fn: object): WeakMap<object, unknown> {
  let byFn = memos.get(lift)
  if (byFn === undefined) {
    byFn = new WeakMap()
    memos.set(lift, byFn)
  }
  let m = byFn.get(fn)
  if (m === undefined) {
    m = new WeakMap()
    byFn.set(fn, m)
  }
  return m
}

/**
 * What a function returned, as the engine reads it: each value JSON cannot hold as its own tag
 * (`JSON.stringify` writes `NaN`, the infinities, a function and a symbol as `null` and throws on a
 * bigint), so a `null` the engine reads is `null` (finding 4992).
 */
function returned(v: unknown): unknown {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'number' && !Number.isFinite(v)) return { $number: String(v) }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'function' || typeof v === 'symbol') return { $opaque: typeof v }
  return v
}

const MISSING = Symbol('an element this corpus does not hold')

/** An argument as the engine names it: a reference or a view made into the element, plain data as is. */
function valueOf(
  v: unknown,
  byPath: ReadonlyMap<string, MdDocument>,
  values: readonly unknown[],
): unknown {
  if (v === null || typeof v !== 'object' || Array.isArray(v)) return v
  const o = rec(v)
  if ('$host' in o || '$document' in o || '$unread' in o || 'doc' in o)
    return elementOf(v, byPath, values) ?? MISSING
  return v
}

/**
 * The element a view names, as eess-md's builder makes it, with this corpus's own document in
 * place: a document by its path (`docs()`); a box as `taskItems()` hands it to a rule (`ReadBox`);
 * a row as `matchTableRows` makes it (`MdRow`, its `get` answering what the engine read for each
 * role, its table and cells the document's own); a link as `links()` makes it (`MdLink`); a
 * mention, a section, a term or a pointer as its builder makes it, each document named in it the
 * corpus's own; an unread mention as `mentions()` shows it to a predicate (`asSeen`: every field
 * nobody knows throws `UNKNOWN`); a value the plan named by reference (`{ $host: n }`), itself. The
 * views are the engine's builder-query answers, which eess's recorded cases prove field for field.
 * `undefined` for a view this corpus does not hold.
 */
function elementOf(
  v: unknown,
  byPath: ReadonlyMap<string, MdDocument>,
  values: readonly unknown[] = [],
): unknown {
  if (typeof v === 'string') return byPath.get(v)
  if (v === null || typeof v !== 'object') return undefined
  const o = rec(v)
  if (typeof o['$host'] === 'number')
    return o['$host'] < values.length ? values[o['$host']] : undefined
  if (typeof o['$document'] === 'string') return byPath.get(o['$document'])
  const named = member(o['doc'], '$document')
  const doc = typeof named === 'string' ? byPath.get(named) : undefined
  if (doc === undefined) return undefined
  if (o['$unread'] === 'link') {
    // An unread link as `links()` shows it to a predicate: where it sits is known; nothing else.
    const unknown = (): never => {
      throw UNKNOWN
    }
    return {
      doc,
      line: o['line'],
      ...('block' in o ? { block: o['block'] } : {}),
      ...('blockPath' in o ? { blockPath: o['blockPath'] } : {}),
      ...('sectionPath' in o ? { sectionPath: o['sectionPath'] } : {}),
      get url(): string {
        return unknown()
      },
      get text(): string {
        return unknown()
      },
      get external(): boolean {
        return unknown()
      },
      get urlStart(): number | undefined {
        return unknown()
      },
      get urlEnd(): number | undefined {
        return unknown()
      },
      get definition(): unknown {
        return unknown()
      },
    }
  }
  if (o['$unread'] === true) {
    const unread = {
      doc,
      line: o['line'],
      text: o['text'],
      groups: o['groups'],
      get inCode(): boolean {
        throw UNKNOWN
      },
      get link(): unknown {
        throw UNKNOWN
      },
      get span(): unknown {
        throw UNKNOWN
      },
    }
    // Under `keepBackticks` a read mention says which groups are code (`codeGroups`); an unread
    // one cannot, so reading it is unknown, as `inCode` is, and the rule reports the mention as
    // unread rather than deciding it on `undefined` (bug 0679). Without the opt-in no mention has
    // `codeGroups`, so it stays absent.
    if (o['keepBackticks'] === true)
      Object.defineProperty(unread, 'codeGroups', {
        enumerable: true,
        get(): never {
          throw UNKNOWN
        },
      })
    return unread
  }
  if ('mark' in o) {
    return {
      mark: o['mark'],
      state: o['state'],
      text: o['text'],
      checked: o['checked'],
      line: o['line'],
      doc,
    }
  }
  if ('cells' in o) {
    const at = member(o['table'], 'line')
    const table = doc.tables.find((t) => t.line === at)
    const rowIndex = num(o['rowIndex'])
    const cells = rowIndex === undefined ? undefined : table?.rows[rowIndex]
    if (table === undefined || cells === undefined) return undefined
    const byRole = new Map(Object.entries(rec(member(o['get'], '$byRole'))))
    const get = (role: string): string => {
      const value = byRole.get(role)
      return typeof value === 'string' ? value : ''
    }
    return { cells, get, rowIndex, line: o['line'], doc, table }
  }
  // Any other view: its own fields in order, each document named in it the corpus's own.
  return documentsIn(o, byPath)
}

/** A view with every `{ $document }` in it (at any depth) made the corpus's own document. */
function documentsIn(v: unknown, byPath: ReadonlyMap<string, MdDocument>): unknown {
  if (Array.isArray(v)) return v.map((x) => documentsIn(x, byPath))
  if (v === null || typeof v !== 'object') return v
  const o = rec(v)
  if (typeof o['$document'] === 'string') return byPath.get(o['$document'])
  return Object.fromEntries(Object.entries(o).map(([k, x]) => [k, documentsIn(x, byPath)]))
}

/** The builders whose `select()` the engine answers: their elements are the views `elementOf` reads. */
const SELECTED_NATIVELY = [
  DocsRuleBuilder,
  TaskItemRuleBuilder,
  RowsRuleBuilder,
  LinkRuleBuilder,
  MentionRuleBuilder,
  SectionRuleBuilder,
  TermRuleBuilder,
  PointerRuleBuilder,
]
/** What the denominator counts a native `select()` under: a selection, not a rule run. */
const SELECT_TALLY = 'eess-md select()'

/**
 * `.select({ label, identify })`, answered by the engine: the elements every predicate admits,
 * each made from the engine's view of it, and `sourceEmpty` as the corpus loaded nothing. A
 * subject a predicate cannot judge refuses as eess's `refuseUndecided` does; a select the engine
 * does not answer fails by the reason (no JavaScript engine answers it).
 */
function selectNatively<T>(
  builder: object,
  opts: { label: string; identify: (element: T) => ElementInfo },
): Selection<T> {
  const subject = 'select()'
  const planned = planOf(builder, subject, SELECT_TALLY)
  const corpus = planned.corpus
  if (corpus === undefined)
    return nativeDecline(SELECT_TALLY, subject, 'rule-kind-not-ported', 'a rule over no corpus')
  if (builder instanceof LinkRuleBuilder) return selectByTables(builder, opts, planned, corpus)
  const answer = askWithHost(subject, { op: 'judge', kind: 'select', plan: planned.plan }, planned)
  if (answer['judged'] !== true) {
    return nativeDecline(SELECT_TALLY, subject, 'rule-kind-not-ported', String(answer['reason']))
  }
  if (answer['refused'] !== undefined && answer['refused'] !== null) {
    nativeJudged(SELECT_TALLY)
    throw new ArchConfigError(subject, answerText(answer['refused']))
  }
  const output = answer['output']
  const byPath = documentsByPath(corpus)
  const views = list(member(output, 'elements'))
  const elements = views.map((v) => elementOf(v, byPath))
  if (elements.some((e) => e === undefined)) {
    return nativeDecline(
      SELECT_TALLY,
      subject,
      'rule-kind-not-ported',
      'the engine selected an element this corpus does not hold',
    )
  }
  // Each element remembers the selection it came from, so a token the caller asks of it is judged
  // by the engine in that selection (finding 5206).
  const steps = nativeRecipes.get(builder)
  if (steps !== undefined) {
    const texts = views.map((v) => JSON.stringify(v))
    const counts = new Map<string, number>()
    for (const t of texts) counts.set(t, (counts.get(t) ?? 0) + 1)
    // One record for the whole selection: a token asked of its elements is asked of it once (finding 5939).
    const selection: Selected = { steps, byToken: new WeakMap(), byPlan: new Map() }
    elements.forEach((e, i) => {
      const view = texts[i] ?? ''
      if (typeof e === 'object' && e !== null)
        selectedFrom.set(e, { selection, view, alike: counts.get(view) ?? 0 })
    })
  }
  nativeJudged(SELECT_TALLY)
  return {
    elements: engineElements<T>(elements),
    label: opts.label,
    identify: opts.identify,
    ...(member(output, 'sourceEmpty') === true ? { sourceEmpty: true as const } : {}),
  }
}

/** The identities (`<document's place in the corpus>:<link's place among its links>`) of a tables answer's rows. */
function tableIdentities(output: unknown): Set<string> {
  const docs = list(member(output, 'docs')).map((d) => String(list(d)[0]))
  const ids = new Set<string>()
  for (const r of list(member(output, 'rows'))) {
    const row = list(r)
    ids.add(`${docs[Number(row[1])] ?? ''}:${String(row[0])}`)
  }
  return ids
}

/** A tables row's link, in eess-md's key order, its block, block path and section path its own copies. */
function linkOfRow(
  row: readonly unknown[],
  doc: MdDocument,
  blocks: readonly (readonly unknown[])[],
  paths: readonly (readonly number[])[],
  sections: readonly (readonly unknown[])[],
): Record<string, unknown> {
  const [, , url, text, line, external, urlStart, urlEnd, definition, bp, sp] = row
  const e: Record<string, unknown> = { url, text, line, external }
  if (urlStart !== null && urlStart !== undefined) {
    e['urlStart'] = urlStart
    e['urlEnd'] = urlEnd
  }
  if (definition !== null && definition !== undefined) {
    const [label, at] = list(definition)
    e['definition'] = { label, line: at }
  }
  if (bp !== null && bp !== undefined) {
    const path = (paths[Number(bp)] ?? []).map((i) => {
      const [bl, bt] = blocks[i] ?? []
      return { line: bl, text: bt }
    })
    const last = path[path.length - 1]
    e['block'] = last === undefined ? undefined : { line: last.line, text: last.text }
    e['blockPath'] = path
  }
  e['sectionPath'] = [...(sections[Number(sp)] ?? [])]
  e['doc'] = doc
  return e
}

/**
 * `links(…).select()` asked as tables (`selectTables`, bug 0709): each document, block and path once,
 * each link a row naming them, rebuilt here in eess-md's key order with copies of its own. Its
 * identity is its document's place in the corpus and its own among that document's links, the same
 * in every answer over the held corpus, and its alike count the engine's, so no view is written back
 * to text (finding 5939's membership reads the identity).
 */
function selectByTables<T>(
  builder: object,
  opts: { label: string; identify: (element: T) => ElementInfo },
  planned: Planned,
  corpus: Corpus,
): Selection<T> {
  const subject = 'select()'
  const answer = askWithHost(
    subject,
    { op: 'judge', kind: 'selectTables', plan: planned.plan },
    planned,
  )
  if (answer['judged'] !== true)
    return nativeDecline(SELECT_TALLY, subject, 'rule-kind-not-ported', String(answer['reason']))
  if (answer['refused'] !== undefined && answer['refused'] !== null) {
    nativeJudged(SELECT_TALLY)
    throw new ArchConfigError(subject, answerText(answer['refused']))
  }
  const output = answer['output']
  const byPath = documentsByPath(corpus)
  const docs = list(member(output, 'docs')).map((d) => {
    const [at, rel] = list(d)
    return { at: String(at), doc: typeof rel === 'string' ? byPath.get(rel) : undefined }
  })
  const blocks = list(member(output, 'blocks')).map((b) => list(b))
  const paths = list(member(output, 'blockPaths')).map((p) => list(p).map(Number))
  const sections = list(member(output, 'sectionPaths')).map((p) => list(p))
  const ids: string[] = []
  const elements: unknown[] = list(member(output, 'rows')).map((r) => {
    const row = list(r)
    const at = docs[Number(row[1])]
    ids.push(`${at?.at ?? ''}:${String(row[0])}`)
    return at?.doc === undefined ? undefined : linkOfRow(row, at.doc, blocks, paths, sections)
  })
  if (elements.some((e) => e === undefined)) {
    return nativeDecline(
      SELECT_TALLY,
      subject,
      'rule-kind-not-ported',
      'the engine selected an element this corpus does not hold',
    )
  }
  const steps = nativeRecipes.get(builder)
  if (steps !== undefined) {
    const alike = new Map<number, number>()
    for (const a of list(member(output, 'alike'))) {
      const [k, n] = list(a)
      alike.set(Number(k), Number(n))
    }
    const selection: Selected = { tables: true, steps, byToken: new WeakMap(), byPlan: new Map() }
    elements.forEach((e, i) => {
      if (typeof e === 'object' && e !== null)
        selectedFrom.set(e, { selection, view: ids[i] ?? '', alike: alike.get(i) ?? 1 })
    })
  }
  nativeJudged(SELECT_TALLY)
  return {
    elements: engineElements<T>(elements),
    label: opts.label,
    identify: opts.identify,
    ...(member(output, 'sourceEmpty') === true ? { sourceEmpty: true as const } : {}),
  }
}

/**
 * One `select()`'s answer, shared by its elements: its builder's steps, and each token asked of its
 * elements, by the token and by its plan, with the views the selection holds with the token as one
 * more predicate (finding 5939).
 */
interface Selected {
  /** Asked as tables (bug 0709): its elements' views are their identities (`doc:ordinal`). */
  readonly tables?: boolean
  readonly steps: readonly NativeStep[]
  readonly byToken: WeakMap<object, ReadonlySet<string>>
  readonly byPlan: Map<string, { readonly planned: Planned; readonly views: ReadonlySet<string> }[]>
}

/** The selection each element `select()` handed out came from, and the element's view. */
const selectedFrom = new WeakMap<object, { selection: Selected; view: string; alike: number }>()

/** Whether two plans of one text name the same functions and values: the same objects, in order. */
const sameReferences = (a: Planned, b: Planned): boolean =>
  a.hosts.length === b.hosts.length &&
  a.hosts.every((h, i) => h === b.hosts[i]) &&
  a.lifts.length === b.lifts.length &&
  a.lifts.every((l, i) => l === b.lifts[i]) &&
  a.values.length === b.values.length &&
  a.values.every((v, i) => v === b.values[i])

/**
 * The views `selection` holds with `token` as one more predicate (`.satisfy(token)`): asked of the
 * engine once per token, or per plan for a token made again, and kept with the selection, so each
 * element after the first is answered from what the engine said (finding 5939, as 5647 did for
 * eess-ts). A selection whose answer was refused or declined keeps nothing, and each ask is refused
 * or declined as before.
 */
function selectedWith(selection: Selected, token: object, subject: string): ReadonlySet<string> {
  const known = selection.byToken.get(token)
  if (known !== undefined) return known
  const planned = planOfSteps(
    [...selection.steps, { name: 'satisfy', args: [token] }],
    subject,
    SELECT_TALLY,
  )
  const text = JSON.stringify(planned.plan)
  const same = selection.byPlan.get(text)?.find((p) => sameReferences(p.planned, planned))
  if (same !== undefined) {
    selection.byToken.set(token, same.views)
    return same.views
  }
  const kind = selection.tables === true ? 'selectTables' : 'select'
  const answer = askWithHost(subject, { op: 'judge', kind, plan: planned.plan }, planned)
  if (answer['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(answer['reason']))
  if (answer['refused'] !== undefined && answer['refused'] !== null)
    throw new ArchConfigError(subject, answerText(answer['refused']))
  const views =
    selection.tables === true
      ? tableIdentities(answer['output'])
      : new Set(list(member(answer['output'], 'elements')).map((v) => JSON.stringify(v)))
  selection.byToken.set(token, views)
  selection.byPlan.set(text, [...(selection.byPlan.get(text) ?? []), { planned, views }])
  return views
}

/**
 * `token.test(element)` the caller asks of an element a `select()` handed it (finding 5206): the
 * selection is asked again with the token as one more predicate (`.satisfy(token)`), once per token
 * (`selectedWith`, finding 5939), and the token holds where the element is still selected. An
 * element no selection handed out, or one whose view another element of its selection shares, is
 * declined by name.
 */
function testOfSelected(name: string, token: object, element: unknown): boolean {
  const subject = `${name}()`
  const judged = documentJudged(name, token, element)
  if (judged !== undefined) {
    const causes = judged.causes
    if (judged.membership === true || judged.membership === false) return judged.membership
    // A token's own refusal of what it cannot judge (`predicateHaveField`'s) is the engine's (finding 5956).
    if (judged.refusal !== undefined)
      throw new ArchConfigError(judged.refusal.subject, judged.refusal.message)
    refuseUndecided(causes, 'test()')
    return false
  }
  const from =
    typeof element === 'object' && element !== null ? selectedFrom.get(element) : undefined
  if (from === undefined)
    return nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `${name}() asked of an element no select() of eess-md handed out: the engine judges it in a rule's plan. Put it in a rule over the elements you mean, on a builder that judges it (\`<builder>(c).that().satisfy(${name}(…))\`, such as \`sections(c)\` for a section), or ask test() of an element that builder's select() returned`,
    )
  if (from.alike > 1)
    return nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `${name}() asked of an element whose selection holds another just like it, so which of them is meant cannot be told: put it in the rule instead (\`.that().satisfy(${name}(…))\` on the builder that selected it)`,
    )
  return selectedWith(from.selection, token, subject).has(from.view)
}
registerSelectedTest(testOfSelected)

/** What a document predicate's `undecided()` reads: a cause as the kernel's `Undecided`. */
interface Cause {
  readonly file: string
  readonly line: number
  readonly element: string
  readonly message: string
}

/**
 * A document predicate eess-md exports, asked of a document `corpus().documents()` handed out
 * (finding 5252): judged by the engine on that document, in its corpus. An element that carries
 * such a document (`{ doc }`) is asked of its document through `inDocuments(p)`'s `p`, and one on a
 * line of it (`{ doc, line }`) of that line through `inSections(p)`'s `p`. `undefined` for any other
 * element.
 */
function documentJudged(name: string, token: object, element: unknown): Judged | undefined {
  if (typeof element !== 'object' || element === null) return undefined
  // Decided once per token and document, as eess-md's predicates memoize their verdicts.
  const known = judgedOf.get(token)?.get(element)
  if (known !== undefined) return known
  const judged = documentJudgedNow(name, token, element)
  if (judged !== undefined) {
    let byElement = judgedOf.get(token)
    if (byElement === undefined) {
      byElement = new WeakMap()
      judgedOf.set(token, byElement)
    }
    byElement.set(element, judged)
  }
  return judged
}
const judgedOf = new WeakMap<object, WeakMap<object, Judged>>()

function documentJudgedNow(name: string, token: object, element: object): Judged | undefined {
  let doc: unknown = element
  let asked: unknown = token
  if (name === 'inDocuments' || name === 'inSections') {
    doc = member(element, 'doc')
    asked = nativeRecipes.get(token)?.[0]?.args[0]
  }
  if (typeof doc !== 'object' || doc === null || typeof asked !== 'object' || asked === null)
    return undefined
  // `inSections(p)` of an element on a line of a document, the caller's own or a copy it made of
  // one (`{ doc, line }`): judged on that line of the document by the engine (finding 5940).
  const own = name === 'inSections' ? documentOf(doc) : doc
  const corpus = own === undefined ? undefined : corpusOfDocument(own)
  if (corpus === undefined) return undefined
  const v = rec(
    name === 'inSections'
      ? (onLine(token, asked, corpus, doc, member(element, 'line')) ??
          callNatively('testInSections', [asked, corpus, doc, member(element, 'line')]))
      : callNatively('testDocument', [asked, corpus, doc, asked === token]),
  )
  const m = v['membership']
  const causes = list(v['causes']).map(
    (c): Cause => ({
      file: String(member(c, 'file')),
      line: num(member(c, 'line')) ?? 0,
      element: String(member(c, 'element')),
      message: String(member(c, 'message')),
    }),
  )
  // A member the host holds, as the caller's own value: `refuseUndecided` writes it (finding 5758).
  const refusal =
    v['refusal'] === undefined || v['refusal'] === null ? undefined : rec(v['refusal'])
  return {
    membership: typeof m === 'boolean' ? m : null,
    causes: withHeldMembers(causes, heldMembers, list(v['causes'])),
    ...(refusal === undefined
      ? {}
      : { refusal: { subject: String(refusal['subject']), message: String(refusal['message']) } }),
  }
}

/** A document's membership as the engine judged it, its causes, and the token's own refusal, if it refuses. */
interface Judged {
  readonly membership: boolean | null
  readonly causes: Cause[]
  readonly refusal?: { readonly subject: string; readonly message: string }
}

/** The engine's answers of an `inSections(p)` token for each line of a document: one line's answer, by index. */
interface LinesTable {
  readonly answers: readonly unknown[]
  readonly lines: readonly unknown[]
}
const linesOf = new WeakMap<object, WeakMap<object, LinesTable | null>>()

/**
 * `inSections(p)`'s answer for `line` of `doc` from the engine's answers for every line of it, asked
 * once per token and document (finding 5940: a caller asks it of each box of a document); `undefined`
 * where the table does not hold the line (a line no section reaches, or one that is no whole number)
 * or the engine gives none (a token with the caller's functions in it), and the line is asked alone.
 */
function onLine(token: object, asked: object, corpus: object, doc: object, line: unknown): unknown {
  let byDoc = linesOf.get(token)
  if (byDoc === undefined) {
    byDoc = new WeakMap()
    linesOf.set(token, byDoc)
  }
  let table = byDoc.get(doc)
  if (table === undefined) {
    const t = member(callNatively('testInSections', [asked, corpus, doc, null]), 'table')
    table =
      t === null || t === undefined
        ? null
        : { answers: list(member(t, 'answers')), lines: list(member(t, 'lines')) }
    byDoc.set(doc, table)
  }
  if (
    table === null ||
    typeof line !== 'number' ||
    !Number.isInteger(line) ||
    line < 0 ||
    line >= table.lines.length
  )
    return undefined
  const at = table.lines[line]
  return typeof at === 'number' ? table.answers[at] : undefined
}

/** `token.undecided(element)` of a document predicate (finding 5252): the causes it cannot judge it by. */
function undecidedOfDocument(name: string, token: object, element: unknown): readonly Cause[] {
  const judged = documentJudged(name, token, element)
  if (judged === undefined)
    return nativeDecline(
      DIALECT,
      `${name}()`,
      'rule-kind-not-ported',
      `${name}().undecided() asked of an element that is no document of a corpus eess-md loaded`,
    )
  return judged.membership === null ? judged.causes : []
}
registerUndecided(undecidedOfDocument)

/** What a token says it is, as the engine reads its recipe in a rule (finding 5206); `undefined` where it reads none. */
function describedByTheEngine(token: object, as: 'predicate' | 'condition'): string | undefined {
  const steps = nativeRecipes.get(token)
  if (steps === undefined) return undefined
  let planned: Planned
  try {
    planned = planOfSteps(steps, 'description', DIALECT, false)
  } catch (error) {
    void error // deliberate: a token that cannot be planned keeps its function's name, a label no rule reads
    return undefined
  }
  const answer = nativeAskRead(DIALECT, 'description', {
    op: 'judge',
    kind: 'describe',
    plan: { ...planned.plan, as },
  })
  const d = member(answer['output'], 'description')
  return typeof d === 'string' ? d : undefined
}
registerDescriber(describedByTheEngine)

/**
 * `describeRule()` of eess-md's builders (finding 5888): the rule's words are the engine's, read off
 * the recorded chain as it reads the rule to judge it, so each eess-md method says what stock's says
 * (`resolve()`: "resolve to an existing file"), where the kernel's own `describeRule()` reads only
 * what a hand-written predicate or condition says; the rest is the kernel's projection of the rule's
 * metadata (`ruleDescriptionFrom`). A builder whose chain was not recorded has no words to read:
 * declined by name.
 */
function routeDescribe(cls: { prototype: object }): void {
  Object.defineProperty(cls.prototype, 'describeRule', {
    configurable: false,
    enumerable: false,
    writable: false,
    value: function describeRule(this: object): Record<string, unknown> {
      const subject = `${this.constructor.name}.describeRule()`
      const steps = nativeRecipes.get(this)
      if (steps === undefined) {
        return nativeDecline(
          DIALECT,
          subject,
          'rule-kind-not-ported',
          `describeRule() of a ${this.constructor.name} made where the recorder does not reach, which has no plan`,
        )
      }
      const planned = planOfSteps(steps, subject, DIALECT, false)
      const answer = nativeAskRead(DIALECT, subject, {
        op: 'judge',
        kind: 'describe',
        plan: { ...planned.plan, as: 'rule' },
      })
      if (answer['judged'] !== true)
        return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(answer['reason']))
      const said = member(answer['output'], 'rule')
      if (typeof said !== 'string')
        return nativeDecline(
          DIALECT,
          subject,
          'rule-kind-not-ported',
          'the engine answered describeRule() with no words',
        )
      const metadata = member(this, '_metadata')
      return {
        rule: said,
        id: member(metadata, 'id'),
        because: member(this, '_reason'),
        suggestion: member(metadata, 'suggestion'),
        docs: member(metadata, 'docs'),
        imperative: member(metadata, 'imperative'),
      }
    },
  })
}
routeDescribe(CorpusRuleBuilder)
routeDescribe(CodeBlockRuleBuilder)

/**
 * Routes `select()` of the builders above to the engine. Defined on the classes themselves and not
 * configurable, so the recorder's wrapper leaves it alone. A builder the engine does not select for,
 * or one made where the recorder does not reach (inside a hand-written function the engine calls
 * back: finding 4325), has no plan to hand over: refused by name (ADR-025 clause 5).
 */
function routeSelect(cls: { prototype: object }): void {
  Object.defineProperty(cls.prototype, 'select', {
    configurable: false,
    enumerable: false,
    writable: false,
    value: function select(
      this: object,
      opts: { label: string; identify: (element: unknown) => ElementInfo },
    ): unknown {
      const subject = `${this.constructor.name}.select()`
      if (!SELECTED_NATIVELY.some((c) => this instanceof c)) {
        return nativeDecline(
          DIALECT,
          subject,
          'rule-kind-not-ported',
          `select() of a ${this.constructor.name}, which the engine does not select for`,
        )
      }
      if (nativeRecipes.get(this) === undefined) {
        return nativeDecline(
          DIALECT,
          subject,
          'rule-kind-not-ported',
          `select() of a ${this.constructor.name} made where the recorder does not reach, which has no plan`,
        )
      }
      return selectNatively(this, opts)
    },
  })
}
routeSelect(CorpusRuleBuilder)
routeSelect(LinkRuleBuilder)
// `mentions()` refuses the unread mentions its predicates reach before it selects: the engine does both.
routeSelect(MentionRuleBuilder)

registerNativeCollector(
  (b) => b instanceof CorpusRuleBuilder || b instanceof CodeBlockRuleBuilder,
  collect,
)
registerRefusedAtCall(refusedAtCall)
nativeDialectBuilders('@nielspeter/eess-md', CorpusRuleBuilder, CodeBlockRuleBuilder) // finding 4633: never judged by the kernel as a stranger

/**
 * `adrEnforcement(corpus, options)` and `honestyAtClose(corpus, options)`, each judged whole by the
 * engine (its `preset` judging): the merged receipt of its rules, before the report. The kernel
 * asks for it the first time the preset's own function asks for a receipt, after the preset's own
 * refusals, so stock's throws stay stock's; the function then reports it on its own `finishPreset`
 * line, so a failing check's stack names eess-md's function where stock eess names it (findings
 * 4502, 4640). The rules import nothing of this module (ADR-022, finding 4512).
 */
registerNativePreset('@nielspeter/eess-md/rules/adr', 'adrEnforcement', (args) =>
  presetJudged('adrEnforcement', '@nielspeter/eess-md/rules/adr', args),
)
registerNativePreset('@nielspeter/eess-md/rules/ledger', 'honestyAtClose', (args) =>
  presetJudged('honestyAtClose', '@nielspeter/eess-md/rules/ledger', args),
)

function presetJudged(subject: string, from: string, args: unknown[]): CollectResult {
  const [c] = args
  if (c === null || typeof c !== 'object' || !isCorpus(c)) {
    return nativeDecline(
      DIALECT,
      subject,
      'value-not-data',
      `${subject}() over something that is not a corpus`,
    )
  }
  const h = heldId(c, subject)
  if (h.id === undefined)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', h.reason ?? '')
  const id = h.id
  const ctx: NativePlanContext = {
    opaque: [],
    unrecorded: [],
    refer: (v) => (v === c ? { corpus: id } : undefined),
  }
  const plan = { chain: nativeChainToPlan([{ name: subject, from, args }], ctx) }
  if (ctx.opaque.length > 0)
    return nativeDecline(DIALECT, subject, 'value-not-data', ctx.opaque[0] ?? '')
  // What the preset writes is coloured as stock's is: the engine is told whether stdout is a
  // terminal, as the kernel's requests tell it (finding 4993).
  const answer = nativeAskRead(DIALECT, subject, {
    op: 'judge',
    kind: 'preset',
    plan,
    unfiltered: true,
    stdoutIsTerminal: process.stdout?.isTTY === true,
  })
  if (answer['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(answer['reason']))
  if (answer['refused'] !== undefined && answer['refused'] !== null) {
    nativeJudged(DIALECT)
    throw new ArchConfigError(subject, answerText(answer['refused']))
  }
  if (answer['threw'] !== undefined && answer['threw'] !== null) {
    return nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `${subject}() threw before its report, which this seam does not hand over`,
    )
  }
  // What its rules' filters wrote and the findings their waivers removed, on this run, as eess-md's
  // own `.violations()` writes and records them (finding 4645).
  if (Array.isArray(answer['stderr']))
    nativeWritten(strs(answer['stderr']).map((line): ['stderr', string] => ['stderr', line]))
  if (Array.isArray(answer['suppressions']) && answer['suppressions'].length > 0) {
    nativeRunState({ record: answer['suppressions'] })
  }
  nativeJudged(DIALECT)
  return nativeFindingsReceipt(answer, true)
}

/**
 * One of eess-md's exported functions, called outside a rule (finding 5209): planned as a rule's one
 * step is (its corpus held, its documents and trees named, the caller's functions called back) and
 * answered by the engine (`judge` kind `call`). Its refusal is thrown as eess-md throws it, at the
 * call; a call the engine does not answer fails by its reason.
 */
function callNatively(name: string, args: readonly unknown[]): unknown {
  const subject = `${name}()`
  const planned = planOfSteps(
    [{ name, from: '@nielspeter/eess-md', args: args.map(numbersAsData) }],
    subject,
    DIALECT,
    false,
  )
  const answer = askWithHost(subject, { op: 'judge', kind: 'call', plan: planned.plan }, planned)
  if (answer['judged'] !== true)
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(answer['reason']))
  if (typeof answer['refused'] === 'string') throw new ArchConfigError(name, answer['refused'])
  return member(answer['output'], 'value')
}
registerNativeCall(callNatively)

/**
 * A call's argument with each number JSON cannot hold (`NaN`, `Infinity`) written as JavaScript
 * writes it (`{ $number }`), so the engine refuses it as eess-md does; plain objects and arrays are
 * copied to do so, every other value (a corpus, a document, a function, a pattern) is the caller's own.
 */
function numbersAsData(v: unknown): unknown {
  if (typeof v === 'number') return Number.isFinite(v) ? v : { $number: String(v) }
  if (Array.isArray(v)) return v.some(needsCopy) ? v.map(numbersAsData) : v
  if (
    v !== null &&
    typeof v === 'object' &&
    isPlain(v) &&
    !nativeRecipes.has(v) &&
    engineRef(v) === undefined
  ) {
    return Object.values(v).some(needsCopy)
      ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, numbersAsData(x)]))
      : v
  }
  return v
}
const needsCopy = (v: unknown): boolean => numbersAsData(v) !== v
