/**
 * eess-ts's half of the native seam (ADR-025 clause 4; seam build step 6, native-only prototype).
 * A rule's recorded chain is its `eess-plan/1` plan; the engine's `rule` operation with
 * `collect: true` answers the receipt before the filters (what `collectWithAssertionGuard()`
 * gave), which this package's own terminals then filter and report as before. A rule the engine
 * does not judge fails, by the reason (clause 5); nothing else answers it.
 */
import type {
  CollectResult,
  CheckOptions,
  ArchViolation,
  ElementInfo,
  Selection,
} from '@nielspeter/eess'
import { collectResult, ArchConfigError } from '@nielspeter/eess'
import {
  nativeRunState,
  nativeWritten,
  nativeOptionsData,
  nativeViolationOf,
  nativeCountReported,
  nativeMemberWritten,
} from '@nielspeter/eess/internal'
import {
  nativePredicateJudged,
  nativeIsAsked as isAsked,
  type NativeAskedPredicate,
} from '@nielspeter/eess/internal'
import { matchedRead, predicateRead } from '@nielspeter/eess/internal'
import {
  nativeCallerAggregates as callerAggregates,
  nativeNoteWritten as noteWritten,
} from './core/native-hooks.js'
import {
  nativeDecline,
  nativeJudged,
  nativeRecipes,
  nativeChainToPlan,
  nativeReceiptOf,
  nativeProbe,
  nativeHandle,
} from '@nielspeter/eess/internal'
import type {
  NativeHostCall,
  NativePlanContext,
  NativeStep,
  NativePresetRules,
  NativeHeadCall,
} from '@nielspeter/eess/internal'
import {
  nativeJavaScript,
  nativeUnrecorded,
  nativeDeferRecipes,
  nativeHeadRecorded,
  nativeRegisterHead,
  ownsEmptyDiscovery as nativeOwnsEmpty,
} from '@nielspeter/eess/internal'
import {
  EessViewError,
  Views,
  matcherNames,
  refusals,
  viewFunction,
  heldProjectOf,
  heldHand,
  heldRef,
  handsOf,
  withHeld,
  holdProject,
  filesOf,
  projectDataOf,
  whileAnswering,
  isNativeView,
  type Listed,
  type NodeView,
} from './native-view.js'
import { ViewWanted } from './native-checker.js'
import { writeStderr, nativeEnvironmentVariable, NativeHostError } from '@nielspeter/eess/internal'
import { heldByCaller, tsMorphProjectOf, tsMorphWorkspaceOf } from './core/project.js'
import { emptyByEngine, broadWarned } from './core/engine-marks.js'
import { basename, dirname, resolve } from 'node:path'
import { existsSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import type { ts } from 'ts-morph'
import { tsMorphKinds } from './native-typescript.js'
import { loadedMayChange, tsMorphAnchorOf } from './native-readers.js'
import { callerKinds } from './native-numberings.js'
import { typeReads } from './native-types.js'
import { thrownOf, wellFormed } from './native-call.js'
import {
  nativeAskRead,
  nativeWithHost,
  nativeDataCopy,
  nativeAdopterWrote,
  isRecord,
  registerCacheReset,
} from '@nielspeter/eess/internal'
import { Baseline } from './helpers/baseline.js'
import { archCallAt, archCallOf, callPlacesOf } from './models/arch-call.js'
import { archJsxElementOf } from './models/arch-jsx-element.js'
import {
  rec,
  list,
  recs,
  nums,
  strs,
  str,
  num,
  member,
  callMethod,
  callFn,
  classNameOf,
  protoOf,
  messageOf,
  standIns,
} from './native-read.js'

/** What `String` writes of a value's `description`, `''` where it has none (`String(d ?? '')`). */
function descriptionOf(v: unknown): string {
  const d: unknown = member(v, 'description') ?? ''
  return String(d)
}

const DIALECT = 'eess-ts'

/**
 * A builder class written outside eess-ts, judged natively (`native-stranger.ts`, which registers
 * its three entries when it loads, so this module imports nothing that imports it).
 */
interface StrangerHooks {
  collected(
    builder: object,
    subject: string,
    why: string,
    terminal: Terminal | undefined,
  ): CollectResult | undefined
  selected(
    builder: object,
    door: 'subjects' | 'select' | 'filterElements',
  ): { elements: unknown[]; sourceEmpty: boolean } | undefined
  side(builder: object, keyFn: (subject: unknown) => unknown): Record<string, unknown> | undefined
  base(
    builder: object,
    method: 'zeroSubjectsAdvice' | 'zeroSubjectsViolation' | 'collectViolations',
    project?: unknown,
  ): unknown
  fact(builder: object, method: string, rule: boolean): unknown
}
let strangerHooks: StrangerHooks | undefined

/** `native-stranger.ts`'s three entries, registered when it loads. */
export function registerNativeStranger(hooks: StrangerHooks): void {
  strangerHooks = hooks
}

/** The entries of `native-stranger.ts`, or `undefined` before it loads. */
function nativeStranger(): StrangerHooks | undefined {
  return strangerHooks
}

/**
 * eess-ts's `Baseline` as the data a terminal's request carries (`check({ baseline })`), or
 * `undefined` for anything else: the data its own calls hand the engine (a text that holds half of a
 * surrogate pair as its code units, finding 5360).
 */
function nativeBaselineData(b: unknown): Record<string, unknown> | undefined {
  return b instanceof Baseline ? b['held']() : undefined
}

export function nativeCollected(builder: object, idOf: () => string | undefined): CollectResult {
  return judgedNatively(builder, idOf)
}

function judgedNatively(builder: object, idOf: () => string | undefined): CollectResult {
  const terminal = takeTerminal(builder) // finding 4285: the terminal that asked, judged whole
  const steps = nativeRecipes.get(builder)
  let id: string | undefined
  try {
    id = idOf()
  } catch (error) {
    void error // deliberate: a rule with no id is named by its subject below, as eess-ts names it
    id = undefined
  }
  const subject = id ?? '(no id)'
  const unplanned = unplannedWhy(builder)
  // A builder class written outside eess-ts on its `RuleBuilder`/`TerminalBuilder`: judged over its
  // own elements, its functions called back (`native-stranger.ts`), or refused by name.
  if (unplanned?.outside === true)
    return (
      nativeStranger()?.collected(builder, subject, unplanned.why, terminal) ??
      nativeDecline(DIALECT, subject, 'rule-kind-not-ported', unplanned.why)
    )
  if (steps === undefined || unplanned !== undefined) {
    return nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      unplanned?.why ??
        `a ${className(builder)} made inside eess's own call, where the recorder does not reach: its plan is not known`,
    )
  }
  /** The hand-written functions of this rule, by the id the plan names them with (decision 4340). */
  const hosts: object[] = []
  const ctx = planContext(steps, hosts)
  const plan = { chain: nativeChainToPlan(steps, ctx), ...dataHooksOf(builder) }
  if (ctx.unrecorded.length > 0) {
    return nativeDecline(
      DIALECT,
      subject,
      'value-not-data',
      `a builder made outside the recorded entry points (${ctx.unrecorded[0] ?? ''})`,
    )
  }
  if (ctx.opaque.length > 0) {
    return nativeDecline(
      DIALECT,
      subject,
      'value-not-data',
      `${ctx.opaque[0] ?? 'a value that is not data'}${whereOpaque(plan)}`,
    )
  }
  // The handle this rule goes to holds the views it sent; a call back runs one depth further in.
  const views = viewsOf(nativeHandle())
  const host = hostFor(plan, hosts, views)
  const line = nativeAskTs(
    subject,
    {
      op: 'rule',
      id: subject,
      plan,
      collect: true,
      ...(terminal === undefined ? {} : terminalFields(subject, terminal)),
    },
    host,
    builder,
  )
  throwRefused(line)
  // What eess-ts's own run throws judging the rule (finding 5513): thrown as eess-ts throws it.
  const thrown = line['thrown']
  if (typeof thrown === 'object' && thrown !== null) throw thrownOf(thrown)
  if (line['judged'] !== true) {
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(line['reason']))
  }
  if (typeof line['stderr'] === 'string' && line['stderr'] !== '')
    writeStderr(onceEach(line['stderr'], steps))
  nativeJudged(DIALECT)
  return terminal === undefined
    ? nativeReceiptOf(rec(line['receipt']))
    : replay(subject, terminal, line, steps)
}

/** The names eess-ts's structural conditions (`conditions/structural.ts`) are recorded by. */
const STRUCTURAL = new Set([
  'notExist',
  'beExported',
  'conditionHaveNameMatching',
  'conditionResideInFile',
  'conditionResideInFolder',
])

/** The builders whose elements are not ts-morph nodes: a function, a call, a JSX element (finding 5605). */
const NOT_NODES = new Set(['functions', 'within', 'calls', 'jsxElements'])

/**
 * How a recorded chain becomes a plan: each function the adopter wrote (a condition, a predicate, a
 * matcher, a crossProject key) numbered as a host the engine calls back, in `hosts`; a project
 * stand-in the adopter wrote read by the call its `_project` makes.
 */
function planContext(steps: readonly NativeStep[], hosts: object[]): NativePlanContext {
  // A key function the adopter wrote stands as the third argument of a crossProject side.
  const keyFns = new Set<unknown>(
    steps.filter((s) => s.name === 'side' && typeof s.args[2] === 'function').map((s) => s.args[2]),
  )
  // A crossLayer mapping the adopter wrote, called back for each pair of files.
  for (const s of steps)
    if (s.name === 'mapping' && typeof s.args[0] === 'function') keyFns.add(s.args[0])
  const strangerSides = new Map<unknown, (subject: unknown) => unknown>(
    steps
      .filter((s) => s.name === 'side' && typeof s.args[2] === 'function')
      .map((s) => [s.args[1], (subject: unknown) => callFn(s.args[2], subject)]),
  ) // a side over a builder class written outside eess-ts
  const host = (v: object, description = ''): Record<string, unknown> => {
    hosts.push(v)
    return { host: hosts.length - 1, description }
  }
  return {
    opaque: [],
    unrecorded: [],
    // A project stand-in the adopter wrote: the plan is the call its `_project` makes.
    refer: (v) => {
      if (keyFns.has(v)) return host(v)
      const outside = strangerSides.get(v)
      if (outside !== undefined && unplannedWhy(v)?.outside === true) {
        const side = nativeStranger()?.side(v, outside)
        if (side !== undefined) return side
      } // a side over a builder class written outside eess-ts (native-stranger.ts)
      // `haveConsistentExports(extractLeft, extractRight)`: each extractor the adopter's, called back.
      const made = nativeRecipes.get(v)
      // A structural condition (`conditions/structural.ts`) handed to a rule whose elements are not
      // ts-morph nodes: said as structural, since stock's recorder names the function's
      // (`functionNotExist`, `functionBeExported`) by the same word, and the engine answers the two
      // apart: eess-ts throws judging the structural one over a function, a call or a JSX element
      // (findings 5513, 5561, 5605).
      if (
        NOT_NODES.has(steps[0]?.name ?? '') &&
        made?.length === 1 &&
        made[0] !== undefined &&
        made[0].from === FROM &&
        STRUCTURAL.has(made[0].name)
      ) {
        const [step] = nativeChainToPlan(made, { opaque: [], unrecorded: [] })
        if (isRecord(step)) return { chain: [{ ...step, structural: true }] }
      }
      if (
        made?.length === 1 &&
        made[0]?.name === 'haveConsistentExports' &&
        made[0].from === FROM &&
        made[0].args.every((a) => typeof a === 'function')
      ) {
        return {
          chain: [
            {
              name: 'haveConsistentExports',
              from: FROM,
              args: made[0].args.flatMap((a) => (typeof a === 'function' ? [host(a)] : [])),
            },
          ],
        }
      }
      if (nativeAdopterWrote(v)) {
        // A pair condition that diagnoses its own empty layers says so (`satisfyPairCondition`); a
        // predicate (`test`) says so too, since `satisfy()` takes it as one wherever it is written,
        // after `.should()` as well (finding 4833).
        // A predicate or condition the adopter wrote declares its globs as data
        // (`definePredicate(description, test, globNode(…))`): the engine reads them as its own
        // functions' declarations, for `globs()` and `diagnose()` (finding 5211).
        // Its `originLabel` (a preset's copy of a token, spread with one) names its globs' sites, as
        // stock's dead-selector gate names them (finding 5615).
        const declared = member(v, 'globs')
        const label = member(v, 'originLabel')
        return {
          ...host(v, descriptionOf(v)),
          ...(nativeOwnsEmpty(v) ? { ownsEmpty: true } : {}),
          ...(emptyByEngine(v) ? { emptyByEngine: true } : {}),
          ...(Reflect.has(v, 'test') ? { predicate: true } : {}),
          ...(Reflect.has(v, 'test') && Boolean(member(v, 'undecided')) ? { undecided: true } : {}),
          ...(isRecord(declared)
            ? {
                globs: nativeDataCopy(declared),
                ...(typeof label === 'string' ? { originLabel: label } : {}),
              }
            : {}),
        }
      }
      // A file a crossLayer condition is handed its layers with (`haveMatchingCounterpart(layers)`),
      // which the engine reads from the rule's own layers: named by its path.
      if (isSourceFile(v)) return { file: v.getFilePath() }
      const kinds = matcherKinds(v, steps)
      if (kinds !== undefined) {
        hosts.push(v)
        return {
          host: hosts.length - 1,
          description: descriptionOf(v),
          kinds,
          ...(typeof member(v, 'matchedTriviaPositions') === 'function' ? { trivia: true } : {}),
        }
      }
      if (typeof member(v, 'getSourceFiles') !== 'function') return undefined
      const call = projectCallOf(v)
      if (call !== undefined)
        return nativeRecipes.get(v) === undefined
          ? { chain: nativeChainToPlan(call, { opaque: [], unrecorded: [] }) }
          : undefined
      // A project the caller built by hand: its files' texts and its options (item 2 of this round).
      return heldPlan(v)
    },
  }
}

/** A ts-morph `SourceFile` (or the engine's view of one). */
function isSourceFile(v: object): v is { getFilePath(): string } {
  return (
    typeof member(v, 'getFilePath') === 'function' && callMethod(v, 'getKindName') === 'SourceFile'
  )
}

/** Whether steps are eess-ts's own `project(…)` or `workspace([…])` call, which the engine reads from the disk. */
function projectCall(steps: readonly NativeStep[]): boolean {
  const first = steps[0]
  return (
    steps.length === 1 &&
    first !== undefined &&
    first.from === FROM &&
    (first.name === 'project' || first.name === 'workspace')
  )
}

/**
 * The `project(…)` or `workspace([…])` call the project `v` stands for: its own, unless the caller
 * took its ts-morph project in hand, or the one a stand-in the adopter wrote makes as its `_project`;
 * `undefined` for a project the caller built by hand.
 */
function projectCallOf(v: object): readonly NativeStep[] | undefined {
  const own = nativeRecipes.get(v)
  if (own !== undefined) return projectCall(own) && !heldByCaller(v) ? own : undefined
  const made = nativeProbe(() => member(v, '_project'))
  const project = made.length === 1 ? made[0] : undefined
  return project === undefined ? undefined : nativeRecipes.get(project)
}

/** The number each project built by hand is named by, in its plan and in the engine's calls back. */
const heldIds = new WeakMap<object, number>()
let heldNext = 0

/**
 * A project the caller built by hand (`{ tsConfigPath, _project: new Project(…), getSourceFiles }`,
 * over the disk or in memory), as a plan names it: `{"held": {"id"}}`, given its version when the
 * request is asked (`nativeAskTs`). Nothing of it is read here: the version names the files and
 * texts eess-ts's caches hold for the rule (finding 4745). Its type checker is its own program's
 * (`holdProject`, `native-view.ts`). The plan holds the stand-in and its ts-morph project in hand
 * (`heldRef`): a request reads them from it while it is asked and answered, and nothing names them
 * by their number once it is done (finding 6028).
 */
function heldPlan(v: object): Record<string, unknown> {
  const made = nativeUnrecorded(() => member(v, '_project'))
  let id = heldIds.get(v)
  if (id === undefined) {
    id = ++heldNext
    heldIds.set(v, id)
  }
  const tsm =
    typeof made === 'object' && made !== null && typeof member(made, 'getProgram') === 'function'
      ? made
      : undefined
  if (tsm !== undefined) holdProject(id, v, tsm)
  return { held: heldRef(id, { stand: v, tsm }) }
}

/** What the engine reads of a project built by hand: its files and their texts, and its options. */
interface HeldSent {
  files: { path: string; text: string }[]
  also: { path: string; text: string }[]
  /** The rest of what is sent (`tsConfigPath`, `options`, `disk`, `roots`), and its text, compared whole. */
  rest: Record<string, unknown>
  restText: string
}

/** Whether `v` is an object with an iterator, as `Array.from` reads one (ADR-005: no cast). */
function isIterable(v: unknown): v is Iterable<unknown> {
  return typeof v === 'object' && v !== null && Symbol.iterator in v
}

/**
 * A project built by hand as the engine reads it: the files its `getSourceFiles()` gives, in that
 * order, each with its text; the other files of its ts-morph project (`also`, which an import
 * resolves to); the order its ts-morph project made them in (`order`); its compiler options; and
 * whether it is over the disk.
 */
function heldRead(v: object, subject: string): HeldSent {
  const listed = list(nativeUnrecorded(() => callMethod(v, 'getSourceFiles')))
  const tsm = nativeUnrecorded(() => member(v, '_project'))
  const pathOf = (f: unknown): string => String(callMethod(f, 'getFilePath'))
  const fileOf = (f: unknown): { path: string; text: string } => ({
    path: pathOf(f),
    text: String(callMethod(f, 'getFullText')),
  })
  const files = listed.map(fileOf)
  const named = new Set(files.map((f) => f.path))
  const all = list(callMethod(tsm, 'getSourceFiles'))
  const also = all.filter((f) => !named.has(pathOf(f))).map(fileOf)
  // The order the caller's ts-morph project made its files, which are its program's roots
  // (`createProgram`'s `rootNames`, `compilerFactory.getSourceFilePaths()`): the module resolution
  // cache answers in that order, not `getSourceFiles()`'s by folder (finding 5794).
  const creation = nativeUnrecorded(() =>
    callMethod(member(member(tsm, '_context'), 'compilerFactory'), 'getSourceFilePaths'),
  )
  // ts-morph's private member: where a ts-morph project does not have it, its order is not guessed
  // (finding 5959).
  if (!isIterable(creation) && typeof member(tsm, 'getProgram') === 'function')
    return nativeDecline(
      DIALECT,
      subject,
      'value-not-data',
      "a project built by hand whose ts-morph project's file creation order cannot be read (`_context.compilerFactory.getSourceFilePaths()`), the order its module resolution answers in (finding 5794)",
    )
  const order = isIterable(creation) ? Array.from(creation, String) : []
  // As eess-ts reads them: the stand-in's own `getCompilerOptions()` first, else its ts-morph project's.
  const options = callMethod(v, 'getCompilerOptions') ?? callMethod(tsm, 'getCompilerOptions') ?? {}
  const memory = classNameOf(callMethod(tsm, 'getFileSystem'), '') === 'InMemoryFileSystemHost'
  // A `project()`/`workspace()` the caller took in hand: each of its tsconfigs' folders is a root.
  const made = nativeRecipes.get(v)
  const configs =
    made !== undefined && projectCall(made)
      ? [made[0]?.args[0]].flat().filter((c): c is string => typeof c === 'string')
      : []
  const rest = {
    ...(configs.length > 0 ? { roots: configs.map((c) => dirname(resolve(c))).sort() } : {}),
    tsConfigPath: str(member(v, 'tsConfigPath')) ?? null,
    options: nativeDataCopy(rec(options)),
    disk: !memory,
    ...(order.length > 0 ? { order } : {}),
  }
  return { files, also, rest, restText: JSON.stringify(rest) }
}

/** Whether two reads of a project built by hand are the same files, texts and options. */
function sameHeld(a: HeldSent, b: HeldSent): boolean {
  const same = (x: HeldSent['files'], y: HeldSent['files']): boolean =>
    x.length === y.length && x.every((f, i) => f.path === y[i]?.path && f.text === y[i]?.text)
  return a.restText === b.restText && same(a.files, b.files) && same(a.also, b.also)
}

/**
 * What the host keeps of a project built by hand (finding 4745), as eess-ts's caches keep it until
 * `resetProjectCache()`: each version it read (a new one whenever its files, texts or options
 * changed), and the version each frozen population was first collected from: per builder kind and
 * collection options for the six builders `element-cache.ts` caches, per builder object for those
 * `selectionMemo` keeps. A request is judged over the version its population names.
 */
interface HeldState {
  current?: { version: number; sent: HeldSent }
  versions: Map<number, HeldSent>
  frozen: Map<string, number>
  /**
   * The caller's own nodes of each frozen population of an element-cached builder, where eess-ts's
   * element cache keeps its wrappers of them: the engine names each element's node when the
   * population is frozen (`"populations"`), and the host asks the caller's ts-morph project
   * for it (`populationNodes`), collecting nothing (finding 4862). Read again when a later request
   * reads that population, so a node the caller's project has forgotten since
   * (`forgetNodesCreatedInBlock`) throws ts-morph's own error, as eess-ts's rule does (finding 4780).
   */
  kept: Map<string, readonly object[]>
}
let heldStates = new WeakMap<object, HeldState>()
/** Versions are numbered across the process, so a number never names two reads. */
let heldVersion = 0
/** The number each builder `selectionMemo` keys on (eess-ts's memo is per builder object). */
let memoIds = new WeakMap<object, number>()
let memoNext = 0
/** The versions each handle's engine was sent (`"id:version"`): named by number after. */
const sentTo = new WeakMap<object, Set<string>>()

/** The builder heads whose population eess-ts's element cache keeps per project (`element-cache.ts`). */
const ELEMENT_CACHED = new Set(['calls', 'classes', 'functions', 'jsxElements', 'modules', 'types'])
/** The builder heads whose selection eess-ts's `selectionMemo` keeps per builder object. */
const SELECTION_MEMO = new Set([
  'duplicateBodies',
  'inconsistentSiblings',
  'crossProject',
  'resolvers',
])

/**
 * `FunctionRuleBuilder`'s `optionsKey`: `default`, or the options' own entries, sorted (by code
 * unit, not `localeCompare`: a key that names a population, the same on every machine).
 */
function optionsKey(options: unknown): string {
  if (options === undefined) return 'default'
  return Object.entries(rec(options))
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, value]) => `${name}=${String(value)}`)
    .join('|')
}

/**
 * A population a request reads, as eess-ts keys it: the project built by hand its builder is over,
 * and the key eess-ts's cache keeps that builder's population under. `head`: where eess-ts's element
 * cache keeps the population's wrappers, the builder head the engine names their nodes by when it is
 * frozen (`"populations"`).
 */
interface Population {
  id: number
  key: string
  head?: Record<string, unknown>
}

/**
 * The population `plan` reads, as eess-ts keys it. `undefined` for a request eess-ts answers from
 * the live project (`slices()`, a preset's call, `diagnose()`).
 */
function populationOf(plan: unknown, builder: object | undefined): Population | undefined {
  const chain = recs(member(plan, 'chain'))
  let head = chain[0]
  // eess-ts keeps the wrappers of an element-cached population collected as the chain's own head,
  // and of the calls `within(calls(p)…)` draws from (finding 6016).
  const own = ELEMENT_CACHED.has(str(head?.['name']) ?? '') || str(head?.['name']) === 'within'
  if (str(head?.['name']) === 'smells') head = chain[1]
  // `within(calls(p)…).functions()` draws from the calls' population.
  if (str(head?.['name']) === 'within') head = recs(member(list(head?.['args'])[0], 'chain'))[0]
  const name = str(head?.['name']) ?? ''
  const args = list(head?.['args'])
  const id = num(member(member(args[0], 'held'), 'id'))
  if (id === undefined) return undefined
  if (ELEMENT_CACHED.has(name))
    return {
      id,
      key: name === 'functions' ? `functions:${optionsKey(args[1])}` : name,
      ...(own && head !== undefined ? { head } : {}),
    }
  if (SELECTION_MEMO.has(name) && builder !== undefined) {
    let memo = memoIds.get(builder)
    if (memo === undefined) {
      memo = ++memoNext
      memoIds.set(builder, memo)
    }
    return { id, key: `builder:${String(memo)}` }
  }
  return undefined
}

/**
 * The populations `plan` reads: its own (`own`, {@link populationOf}), then, for a `crossProject`
 * rule, the element-cached population each of its sides is selected from, which eess-ts collects
 * through that builder's element cache, so it is frozen under its own key (finding 6017).
 */
function populationsOf(plan: unknown, own: Population | undefined): Population[] {
  const all = own === undefined ? [] : [own]
  const chain = recs(member(plan, 'chain'))
  if (str(chain[0]?.['name']) !== 'crossProject') return all
  for (const side of chain) {
    const p =
      str(side['name']) === 'side' ? populationOf(list(side['args'])[1], undefined) : undefined
    if (p !== undefined && !all.some((o) => o.id === p.id && o.key === p.key)) all.push(p)
  }
  return all
}

/** A population a request freezes, whose nodes the host keeps from the engine's answer. */
interface Freezing {
  state: HeldState
  key: string
  /** The builder head the engine names the population's nodes by. */
  head: Record<string, unknown>
  /** The caller's ts-morph project, which the nodes are asked of. */
  tsm: object
}

/**
 * The version of the project built by hand numbered `id` a request reads, from the populations of
 * it the plan reads (`pops`; `own`, the rule's own, where it is of this project), as eess-ts reads
 * them: the rule's own frozen, its version (a `selectionMemo` keeps the sides); else the version the
 * others are frozen at, where only the rule's own is not yet (computed from them); else the project
 * as it is now. Each population not yet frozen is frozen at the version read (its nodes named where
 * eess-ts keeps its wrappers, `freezing`), and each frozen one read has its kept nodes read again.
 * Populations frozen at different versions, which one request cannot read, are declined by name
 * (finding 6017). A request of facts read off the plan alone (`planOnly`) names the version read
 * last, and reads the project only where none was read yet (finding 6065).
 */
function heldVersionOf(
  id: number,
  pops: readonly Population[],
  own: Population | undefined,
  subject: string,
  planOnly = false,
): { version: number; sent: HeldSent; freezing: Freezing[] } | undefined {
  const hand = heldHand(id)
  if (hand === undefined) return undefined
  const v = hand.stand
  let state = heldStates.get(v)
  if (state === undefined) {
    state = { versions: new Map(), frozen: new Map(), kept: new Map() }
    heldStates.set(v, state)
  }
  // A fact the engine reads off the plan (`PLAN_FACTS`, finding 6039) freezes no population and
  // reads no file, so any version of the project answers it alike: reading the project again for
  // each such fact, to see whether it changed, made a copy of its file list each time (finding
  // 6065). A live request that counts the project's files (`zeroSubjectsAdvice()`) still reads it.
  if (planOnly && pops.length === 0 && state.current !== undefined)
    return { ...state.current, freezing: [] }
  const { frozen, versions } = state
  const frozenAt = (p: Population): number | undefined => {
    const at = frozen.get(p.key)
    return at !== undefined && versions.has(at) ? at : undefined
  }
  // The rule's own frozen: eess-ts reads it alone (a `selectionMemo` keeps the sides).
  const ownAt = own === undefined ? undefined : frozenAt(own)
  const ownSent = ownAt === undefined ? undefined : versions.get(ownAt)
  if (own !== undefined && ownAt !== undefined && ownSent !== undefined) {
    readKept(state.kept.get(own.key))
    return { version: ownAt, sent: ownSent, freezing: [] }
  }
  const done = pops.filter((p) => frozenAt(p) !== undefined)
  const open = pops.filter((p) => frozenAt(p) === undefined)
  const at = [...new Set(done.flatMap((p) => frozenAt(p) ?? []))]
  const apart = (): never =>
    nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `populations of one project built by hand frozen at different versions (${done.map((p) => p.key).join(', ')}${at.length > 1 ? '' : ' and the project now'}), which one request cannot read (finding 6017)`,
    )
  if (at.length > 1) return apart()
  for (const p of done) readKept(state.kept.get(p.key))
  const [then] = at
  const kept = then === undefined ? undefined : versions.get(then)
  let chosen =
    then !== undefined && kept !== undefined && open.every((p) => p === own)
      ? { version: then, sent: kept }
      : undefined
  if (chosen === undefined) {
    const now = heldRead(v, subject)
    if (state.current === undefined || !sameHeld(state.current.sent, now)) {
      state.current = { version: ++heldVersion, sent: now }
      versions.set(state.current.version, now)
      // A version no population is frozen at, and not the current one, is never named again.
      const named = new Set([...frozen.values(), state.current.version])
      for (const version of versions.keys()) if (!named.has(version)) versions.delete(version)
    }
    if (then !== undefined && then !== state.current.version) return apart()
    chosen = state.current
  }
  const freezing: Freezing[] = []
  const { tsm } = hand
  for (const p of open) {
    frozen.set(p.key, chosen.version)
    if (p.head !== undefined && tsm !== undefined)
      freezing.push({ state, key: p.key, head: p.head, tsm })
  }
  return { ...chosen, freezing }
}

/** Each kept node read as eess-ts's rule reads its element's: ts-morph's `getKind()`, which throws for a forgotten one. */
function readKept(nodes: readonly object[] | undefined): void {
  for (const node of nodes ?? []) callMethod(node, 'getKind')
}

/**
 * The caller's own nodes of a population the engine named (`[[path, [[kind, pos, end]…]]…]`): its
 * source file for a module, else the first node of that kind with that span (by `getPos()`,
 * {@link compilerNodesOfKind}), the node eess-ts's element is or wraps. One walk per file and kind,
 * of that kind's nodes only: no element is collected and no other node is wrapped. An element named
 * by its span and the kinds its node can be (`[null, start, end, kinds]`, finding 5695; a call's or
 * a JSX element's by file, `[path, {kinds, spans: [start, end, …]}]`, finding 5796) is, for one
 * kind, the first node of that kind with that `getStart()` and `getEnd()`, the kind walked as above;
 * for several, the node {@link ownNodeAt} finds. An element of a file the engine's walk does not
 * rebuild is named by its span alone (`[null, start, end]`): the innermost node with that start and
 * width, found by `getChildAtPos` from the file down (as ts-morph's own
 * `getDescendantAtStartWithWidth`, which would remember the node past the caller's
 * `forgetNodesCreatedInBlock`). A node the caller's project does not hold refuses, by name.
 */
function populationNodes(tsm: object, population: unknown): object[] {
  const out: object[] = []
  for (const entry of list(population)) {
    const [path, named] = list(entry)
    const sf = callMethod(tsm, 'getSourceFile', path)
    if (typeof sf !== 'object' || sf === null)
      throw new NativeHostError(
        `the engine named a population in ${String(path)}, which the caller's project does not hold`,
      )
    // By kind, each node of it by its `getPos()` and `getEnd()`: one walk per file and kind.
    const byKind = new Map<string, KindWalk>()
    // By kind, each node of it by its `getStart()` and `getEnd()`: one walk per file and kind
    // (finding 5695), the one a call back of this request made where it made one (finding 5767).
    const byStart = new Map<string, KindWalk | undefined>()
    const startedOfKind = (name: string): KindWalk | undefined => {
      if (!byStart.has(name)) byStart.set(name, nodesOfKind(sf, name))
      return byStart.get(name)
    }
    // One kind: its walk, as stock's own collection walks the file for it; several (a function's,
    // a JSX element's, a type's): the descent to the span, which walks no kind.
    const startedAt = (
      kinds: readonly string[],
      start: number,
      end: number,
    ): object | undefined => {
      const [only] = kinds
      return kinds.length === 1 && only !== undefined
        ? startedOfKind(only)?.(`${String(start)}:${String(end)}`)
        : ownNodeAt(sf, { start, end, kinds: [...kinds] })
    }
    if (isRecord(named)) {
      // A calls() or a jsxElements() population, the kinds its nodes can be once and each element's
      // span (`{kinds, spans: [start, end, …]}`, finding 5796), found as a span with its kinds is.
      const kinds = strs(list(named['kinds']))
      const [only] = kinds
      const walk = kinds.length === 1 && only !== undefined ? startedOfKind(only) : undefined
      const spans = list(named['spans'])
      for (let i = 0; i + 1 < spans.length; i += 2) {
        const start = num(spans[i]) ?? -1
        const end = num(spans[i + 1]) ?? -1
        const found =
          walk !== undefined
            ? walk(`${String(start)}:${String(end)}`)
            : startedAt(kinds, start, end)
        if (found === undefined)
          throw new NativeHostError(
            `the engine named a node at ${String(start)}-${String(end)} of ${String(path)}, which the caller's project does not hold`,
          )
        out.push(found)
      }
      continue
    }
    for (const node of list(named)) {
      const [kind, pos, end] = list(node)
      if (kind === 'SourceFile') {
        out.push(sf)
        continue
      }
      if (kind === null) {
        const kinds = list(node)[3]
        const found = Array.isArray(kinds)
          ? startedAt(strs(kinds), num(pos) ?? -1, num(end) ?? -1)
          : spannedNode(sf, num(pos) ?? -1, num(end) ?? -1)
        if (found === undefined)
          throw new NativeHostError(
            `the engine named a node at ${String(pos)}-${String(end)} of ${String(path)}, which the caller's project does not hold`,
          )
        out.push(found)
        continue
      }
      const name = str(kind)
      if (name === undefined)
        throw new NativeHostError(`the engine named a node of no kind in ${String(path)}`)
      let spans = byKind.get(name)
      if (spans === undefined) {
        spans = compilerNodesOfKind(sf, name, 'pos')
        if (spans === undefined)
          throw new NativeHostError(
            `the engine named a node of kind ${name}, which ts-morph has no SyntaxKind for`,
          )
        byKind.set(name, spans)
      }
      const found = spans(`${String(pos)}:${String(end)}`)
      if (found === undefined)
        throw new NativeHostError(
          `the engine named a ${name} at ${String(pos)}-${String(end)} of ${String(path)}, which the caller's project does not hold`,
        )
      out.push(found)
    }
  }
  return out
}

/** A source file's nodes of one kind, each found by its `getStart()` and `getEnd()` (`start:end`). */
type KindWalk = (at: string) => object | undefined

/**
 * Each source file's nodes of a kind walked in the request being asked now (finding 5767): a call
 * back that hands the calls of a project the caller holds and the population the request freezes
 * share one walk per file and kind. Kept for the request alone (`askHeld`): a later one walks again.
 */
let kindWalks: WeakMap<object, Map<string, KindWalk>> | undefined

/** `walk`, kept as the walk of `sf`'s nodes of the kind named `name` in this request ({@link kindWalks}). */
function keptWalk(sf: object, name: string, walk: KindWalk): KindWalk {
  if (kindWalks !== undefined) {
    let byKind = kindWalks.get(sf)
    if (byKind === undefined) {
      byKind = new Map()
      kindWalks.set(sf, byKind)
    }
    byKind.set(name, walk)
  }
  return walk
}

/**
 * The nodes of `sf` of the kind named `name` (the first of each span): the walk this request made
 * of them ({@link kindWalks}), else one walk of the file's compiler nodes ({@link compilerNodesOfKind},
 * findings 5767 and 5795), each node of the kind found by its `getStart()` and `getEnd()` and
 * wrapped as the caller's ts-morph wraps it only when asked for; `undefined` for a kind ts-morph
 * has no `SyntaxKind` for.
 */
function nodesOfKind(sf: object, name: string): KindWalk | undefined {
  const walked = kindWalks?.get(sf)?.get(name)
  if (walked !== undefined) return walked
  const walk = compilerNodesOfKind(sf, name, 'start')
  return walk === undefined ? undefined : keptWalk(sf, name, walk)
}

/**
 * The nodes of `sf` of the kind named `name` (the first of each span), each found by its span
 * (`start:end`): its `getStart()` and `getEnd()` (`'start'`), or its `getPos()` and `getEnd()`
 * (`'pos'`). One walk of the file's compiler nodes (`ts.forEachChild`; for a kind a JSDoc comment
 * can hold, each node's JSDoc first, as TypeScript's `getChildren()` lists them), a node wrapped as
 * the caller's ts-morph wraps it only when asked for (finding 5795): ts-morph's
 * `getDescendantsOfKind` reads each node's children with their tokens (TypeScript's
 * `getChildren()`, which scans) and wraps every node of the kind: over eess-ts's 806 files and
 * 51,295 calls, 334 to 369 ms against 153 ms for this walk with every call wrapped. A ts-morph that
 * does not wrap a compiler node so is walked by its `getDescendantsOfKind`; `undefined` for a kind
 * ts-morph has no `SyntaxKind` for.
 */
function compilerNodesOfKind(sf: object, name: string, by: 'start' | 'pos'): KindWalk | undefined {
  const root: unknown = member(sf, 'compilerNode')
  const kinds = callerKinds(sf)
  if (kinds === undefined) return nodesBySpan(descendantsNamedIn(sf, name), by)
  const kind = kinds[name]
  if (typeof kind !== 'number') return undefined
  if (
    !isCompilerSourceFile(root, kinds) ||
    typeof member(sf, '_getNodeFromCompilerNode') !== 'function'
  )
    return nodesBySpan(list(callMethod(sf, 'getDescendantsOfKind', kind)), by)
  const spans = new Map<string, ts.Node>()
  const docs = !IN_NO_JSDOC.has(name)
  const visit = (k: ts.Node): void => {
    if (Number(k.kind) === kind) {
      const at = `${String(by === 'start' ? k.getStart(root) : k.pos)}:${String(k.end)}`
      if (!spans.has(at)) spans.set(at, k)
    }
    if (docs) {
      const held: unknown = Reflect.get(k, 'jsDoc')
      if (Array.isArray(held)) for (const d of held) if (isCompilerNode(d)) visit(d)
    }
    childrenOf(k, visit)
  }
  childrenOf(root, visit)
  return (at) => {
    const k = spans.get(at)
    const node: unknown =
      k === undefined ? undefined : callMethod(sf, '_getNodeFromCompilerNode', k)
    return typeof node === 'object' && node !== null ? node : undefined
  }
}

/**
 * The kinds of the elements eess-ts's builders collect that a JSDoc comment never holds: TypeScript's
 * JSDoc parser makes its tags, type nodes, names, type parameters and the expressions of
 * `@augments` and `@implements`, no call, function, class or declaration. Their walk reads no
 * node's JSDoc, which costs a read of every node (over eess-ts's 806 files, about 40 ms in a walk of
 * 40; finding 5796).
 */
const IN_NO_JSDOC: ReadonlySet<string> = new Set([
  'CallExpression',
  'NewExpression',
  'ClassDeclaration',
  'ClassExpression',
  'FunctionDeclaration',
  'FunctionExpression',
  'ArrowFunction',
  'MethodDeclaration',
  'Constructor',
  'GetAccessor',
  'SetAccessor',
  'PropertyDeclaration',
  'VariableDeclaration',
  'PropertyAssignment',
  'InterfaceDeclaration',
  'TypeAliasDeclaration',
  'EnumDeclaration',
  'JsxElement',
  'JsxSelfClosingElement',
])

/** The nodes of `sf` whose kind is named `name`, in a file a ts-morph eess-ts cannot see numbered (bug 0736). */
function descendantsNamedIn(sf: object, name: string): unknown[] {
  return list(callMethod(sf, 'getDescendants')).filter((n) => callMethod(n, 'getKindName') === name)
}

/** {@link compilerNodesOfKind} of `nodes`, the file's own answer for the kind: each by its span. */
function nodesBySpan(nodes: readonly unknown[], by: 'start' | 'pos'): KindWalk {
  const spans = new Map<string, object>()
  for (const n of nodes) {
    if (typeof n !== 'object' || n === null) continue
    const at = `${String(callMethod(n, by === 'start' ? 'getStart' : 'getPos'))}:${String(callMethod(n, 'getEnd'))}`
    if (!spans.has(at)) spans.set(at, n)
  }
  return (at) => spans.get(at)
}

/** Whether `v` is a compiler node (a JSDoc node a compiler node holds). */
function isCompilerNode(v: unknown): v is ts.Node {
  return (
    typeof member(v, 'kind') === 'number' &&
    typeof member(v, 'pos') === 'number' &&
    typeof member(v, 'end') === 'number'
  )
}

/** The innermost node of `sf` that starts at `start` (`getStart()`) and ends at `end`. */
function spannedNode(sf: object, start: number, end: number): object | undefined {
  let found: object | undefined
  let next: unknown = sf
  for (;;) {
    next = callMethod(next, 'getChildAtPos', start)
    if (typeof next !== 'object' || next === null) return found
    if (callMethod(next, 'getStart') === start && callMethod(next, 'getEnd') === end) found = next
    else if (found !== undefined) return found
  }
}

/** Each `{"held": {"id"}}` a request names, with the plan its rule reads, outside `heldProjects`. */
function heldRefs(v: unknown, out: Record<string, unknown>[] = []): Record<string, unknown>[] {
  if (Array.isArray(v)) for (const x of v) heldRefs(x, out)
  else if (isRecord(v)) {
    for (const [k, x] of Object.entries(v)) {
      if (k === 'held' && isRecord(x) && typeof x['id'] === 'number') out.push(x)
      else if (k !== 'heldProjects') heldRefs(x, out)
    }
  }
  return out
}

/**
 * Ask the engine eess-ts's `request`, each project built by hand it names given the version its
 * population reads (`builder`: the builder a `selectionMemo` keys on; `live`: a request eess-ts
 * answers from the live project), and that version's files and texts sent with it once per handle
 * (finding 4745). A version the handle no longer keeps is sent again. Where a function the caller
 * wrote threw, its own error is thrown again, as eess-ts's own run lets it out of the rule (finding
 * 5511): the engine's answer to the throw (it stops the rule) is not the caller's.
 */
export function nativeAskTs(
  subject: string,
  request: Record<string, unknown>,
  host?: NativeHostCall,
  builder?: object,
  live = false,
): Record<string, unknown> {
  const { answer, thrown } = nativeWithHost(host, (held) =>
    askHeld(subject, request, held, builder, live),
  )
  if (thrown !== undefined) throw thrown.error
  return answer
}

/**
 * The versions of projects built by hand the requests being asked now read, innermost last: a
 * token a function the caller wrote asks in such a request's call back, of the elements it was
 * handed, reads the version that request reads, not the project read again (finding 5616).
 */
const heldAsking: ReadonlyMap<number, { version: number; sent: HeldSent }>[] = []

/** The version of the project numbered `id` a request being asked now reads. */
function askingVersionOf(id: number): { version: number; sent: HeldSent } | undefined {
  for (let i = heldAsking.length - 1; i >= 0; i--) {
    const at = heldAsking[i]?.get(id)
    if (at !== undefined) return { version: at.version, sent: at.sent }
  }
  return undefined
}

/** Whether a request being asked now reads version `version` of the project numbered `id`. */
function readingNow(id: number, version: number): boolean {
  return heldAsking.some((asked) => asked.get(id)?.version === version)
}

/**
 * This module's realm: the projects built by hand it numbers are named with it where the library
 * shares their reads across handles (finding 5692), as Node's workers share the library and each
 * numbers its own from one.
 */
const REALM = randomUUID()

/**
 * Whether a rule request's call back hands the caller its own source file for a module (finding
 * 5690): its plan names one project built by hand, whose ts-morph project the caller holds, as
 * {@link heldNodes} finds the caller's nodes in; the engine then writes no view of the module's
 * file, and the host asks for one only where that project does not hold the file.
 */
function ownsNodes(request: Record<string, unknown>): boolean {
  if (request['op'] !== 'rule') return false
  const ids = new Set(heldRefs(request['plan']).map((r) => num(r['id'])))
  const [id] = ids
  return ids.size === 1 && id !== undefined && heldProjectOf(id) !== undefined
}

/**
 * {@link nativeAskTs}, the caller's own error not yet thrown again; the projects built by hand the
 * request names in hand while it is asked (finding 6028).
 */
function askHeld(
  subject: string,
  request: Record<string, unknown>,
  host: NativeHostCall | undefined,
  builder: object | undefined,
  live: boolean,
): Record<string, unknown> {
  const refs = heldRefs(request)
  if (refs.length === 0) return nativeAskRead(DIALECT, subject, request, host)
  return withHeld(handsOf(refs), () => askHeldIn(subject, request, refs, host, builder, live))
}

/** Whether `request` asks only facts the engine reads off the plan ({@link PLAN_FACTS}). */
function planFactsOnly(request: Record<string, unknown>): boolean {
  const facts = request['facts']
  return (
    Array.isArray(facts) &&
    facts.length > 0 &&
    facts.every((f) => typeof f === 'string' && PLAN_FACTS.has(f))
  )
}

/** {@link askHeld}, its projects built by hand in hand. */
function askHeldIn(
  subject: string,
  request: Record<string, unknown>,
  refs: readonly Record<string, unknown>[],
  host: NativeHostCall | undefined,
  builder: object | undefined,
  live: boolean,
): Record<string, unknown> {
  const own = live ? undefined : populationOf(request['plan'], builder)
  const populations = live ? [] : populationsOf(request['plan'], own)
  const versions = new Map<number, { version: number; sent: HeldSent }>()
  // The versions this request names that a request being asked now reads: the library judges it
  // on that request's read, so their texts are not sent (findings 5692, 5696).
  const reading = new Set<number>()
  const freezing: Freezing[] = []
  for (const ref of refs) {
    const id = num(ref['id'])
    if (id === undefined) continue
    let at = versions.get(id)
    if (at === undefined) {
      const pops = populations.filter((p) => p.id === id)
      const asking = pops.length === 0 ? askingVersionOf(id) : undefined
      const read =
        asking === undefined
          ? heldVersionOf(
              id,
              pops,
              own?.id === id ? own : undefined,
              subject,
              live && planFactsOnly(request),
            )
          : { ...asking, freezing: [] }
      if (read === undefined) continue
      at = { version: read.version, sent: read.sent }
      if (readingNow(id, at.version)) reading.add(id)
      versions.set(id, at)
      freezing.push(...read.freezing)
    }
    ref['version'] = at.version
    // Named with the realm the library shares it by, where a request being asked now reads it.
    if (reading.has(id)) ref['realm'] = REALM
  }
  // An elements request names its project's version with the realm the library shares it by.
  const named =
    request['op'] === 'elements' && isRecord(request['held'])
      ? { ...request, held: { ...request['held'], realm: REALM } }
      : request
  // Populations frozen now: the engine names their elements' nodes with its answer, each by its
  // builder head, in order (findings 4862, 6016, 6017).
  const frozen =
    freezing.length === 0 ? named : { ...named, populations: freezing.map((f) => f.head) }
  const asked = ownsNodes(request) ? { ...frozen, ownNodes: true } : frozen
  const handle = nativeHandle()
  let sent = sentTo.get(handle)
  if (sent === undefined) {
    sent = new Set()
    sentTo.set(handle, sent)
  }
  // Each file's text crosses beside the request, not inside its JSON (findings 5725, 5796); one
  // that holds half of a surrogate pair alone, which a string handed beside it cannot carry, inside
  // it as before.
  const beside = (files: HeldSent['files'], texts: string[]): unknown[] =>
    files.map((f) => {
      if (!wellFormed(f.text)) return f
      texts.push(f.text)
      return { path: f.path, text: { $text: texts.length - 1 } }
    })
  const unsent = (all: boolean, texts: string[]): Record<string, unknown>[] => {
    const out: Record<string, unknown>[] = []
    for (const [id, at] of versions) {
      const name = `${String(id)}:${String(at.version)}`
      if (!all && (sent.has(name) || reading.has(id))) continue
      sent.add(name)
      out.push({
        id,
        version: at.version,
        realm: REALM,
        ...at.sent.rest,
        files: beside(at.sent.files, texts),
        ...(at.sent.also.length > 0 ? { also: beside(at.sent.also, texts) } : {}),
      })
    }
    return out
  }
  const ask = (all: boolean): Record<string, unknown> => {
    const texts: string[] = []
    const heldProjects = unsent(all, texts)
    return nativeAskRead(
      DIALECT,
      subject,
      heldProjects.length === 0 ? asked : { ...asked, heldProjects },
      host,
      texts,
    )
  }
  let line: Record<string, unknown>
  // The kinds walked in this request's call backs and population (finding 5767).
  const outerWalks = kindWalks
  kindWalks = new WeakMap()
  try {
    heldAsking.push(versions)
    try {
      line = ask(false)
      // The handle let a version go (it keeps at most so many): sent again, once.
      if (Array.isArray(line['heldMissing'])) line = ask(true)
    } finally {
      heldAsking.pop()
    }
    if (freezing.length > 0) {
      // A request the engine did not judge names no population: the caller's error is its decline's.
      const nodes = list(line['populations'])
      if (nodes.length === freezing.length)
        freezing.forEach((f, i) => f.state.kept.set(f.key, populationNodes(f.tsm, nodes[i])))
      else if (line['judged'] === true)
        throw new NativeHostError(
          'the engine judged a request that froze a population, and named none of its elements',
        )
    }
  } finally {
    kindWalks = outerWalks
  }
  return line
}

/**
 * Whether the plan holds a condition or a predicate the engine judges from types the host's checker
 * gives (native-types.ts): `functions()`' type reads, and the members, property types, parameters
 * and heritage of a class or a type (finding 4682).
 */
function readsTypes(plan: unknown): boolean {
  return /"name":"((function|class)?[hH]aveReturnTypeMatching|(function|class)?[aA]cceptParameterOfType|(function|class)?[nN]otAcceptParameterOfType|followPattern|haveReturnType|haveParameterOfType|resolveFieldReturning|noAnyProperties|(should|condition)?(Not)?[hH]avePropertyNamed|notHavePropertyNamed|(condition)?(Not)?[hH]avePropertyMatching|notHavePropertyMatching|haveOnlyReadonlyProperties|maxProperties|havePropertyType|haveProperty|havePropertyOfType|extendType)"/.test(
    JSON.stringify(plan),
  )
}

/**
 * The host a request about `plan` is asked with, decided here for every route that sends one (a
 * rule run, `select()`, `subjects()`, `examinedUnits()`, the advice, the facts; finding 5501): the
 * rule's own functions (`hosts`) called back, and TypeScript's checker answering the types the plan
 * reads (decision 4344, findings 4680 and 4682). None where the plan holds neither, so the engine
 * has nothing to call back; `always` for the requests whose selection the engine may read with a
 * stand-in condition of its own (`subjects()` and `select()` of `functions()`, finding 5503), which
 * it runs only with a host.
 */
function hostFor(
  plan: unknown,
  hosts: object[],
  views: Views,
  always = false,
): NativeHostCall | undefined {
  return !always && hosts.length === 0 && !readsTypes(plan)
    ? undefined
    : (call) => answerHost(call, hosts, views)
}

/** Where in the chain the first value that is not data sits: `entry().…step()`. */
function whereOpaque(plan: { chain: unknown[] }): string {
  const steps = recs(plan.chain)
  const holds = (v: unknown): boolean =>
    Array.isArray(v)
      ? v.some(holds)
      : v !== null && typeof v === 'object'
        ? 'opaque' in v || Object.values(v).some(holds)
        : false
  const at = steps.findIndex((s) => list(s['args']).some(holds))
  if (at < 0) return ''
  const step = steps[at]
  // The call inside the argument that holds it (`definePredicate`, `defineCondition`, a matcher).
  const inner = list(step?.['args']).find(holds)
  const made = str(member(list(member(inner, 'chain'))[0], 'name'))
  return ` in ${str(steps[0]?.['name']) ?? ''}()….${str(step?.['name']) ?? ''}(${made !== undefined ? `${made}(…)` : ''})`
}

/**
 * eess-ts warns that an `expression()` matcher is broad the first time that matcher object is
 * asked to match; the engine reads each rule afresh, so it warns per rule. A warning for a matcher
 * that has warned before is left out, as eess-ts leaves it out.
 */
const warned = broadWarned
function onceEach(stderr: string, steps: readonly NativeStep[]): string {
  const matchers = new Map<string, object[]>()
  const seen = new Set<unknown>()
  const visit = (v: unknown): void => {
    if (v === null || typeof v !== 'object' || seen.has(v)) return
    seen.add(v)
    const made = nativeRecipes.get(v)
    if (made?.[0]?.name === 'expression' && made.length === 1) {
      // Named as eess-ts's warning names it: a string in quotes, a pattern as `String()` writes it
      // (`helpers/matchers.ts`; finding 5957).
      const given = made[0].args[0]
      const text =
        typeof given === 'string' ? `expression('${given}')` : `expression(${String(given)})`
      matchers.set(text, [...(matchers.get(text) ?? []), v])
    }
    if (made !== undefined) for (const s of made) s.args.forEach(visit)
    else if (Array.isArray(v)) v.forEach(visit)
    else if (Object.getPrototypeOf(v) === Object.prototype) Object.values(v).forEach(visit)
  }
  for (const s of steps) s.args.forEach(visit)
  return stderr
    .split(/(?<=\n)/)
    .filter((line) => {
      const m = /^\[eess\] (expression\(.*\)) is a broad matcher\./.exec(line)
      const objects = m === null ? undefined : matchers.get(m[1] ?? '')
      if (objects === undefined) return true
      const fresh = objects.filter((o) => !warned.has(o))
      if (fresh.length === 0) return false
      fresh.forEach((o) => warned.add(o))
      return true
    })
    .join('')
}

// ─── A builder's plan's head, read from the builder (ADR-025 clause 2) ─────────

const FROM = '@nielspeter/eess-ts'
type BuilderClass = abstract new (...a: never[]) => object
/** eess-ts's own builder classes, each with the head the recorder reads from its builders. */
const ownClasses = new Set<unknown>()

/**
 * eess-ts's builder class `cls`: the head of a builder's plan (`read`: the entry call that makes
 * it, its arguments read from the builder's own fields) is recorded by the kernel's recorder the
 * first time the caller uses a builder made with `new` (finding 4749), so `new X(…)`, a module
 * imported from `src` and the package's entry points give the same plan (finding 4590) and the
 * class records nothing as it is made. A subclass of eess-ts's is read by its own class; one
 * written outside eess-ts by its eess-ts base's, and is refused where it changes that base
 * (`unplannedWhy`). Nothing is recorded for a builder eess makes inside a recorded call or a
 * terminal, whose later steps the recorder does not see.
 */
export function nativeTsHead<B extends object>(
  cls: abstract new (...a: never[]) => B,
  read: (builder: B, call?: NativeHeadCall) => readonly NativeStep[] | undefined,
): void {
  ownClasses.add(cls)
  nativeRegisterHead(cls, (builder, call) => {
    if (!(builder instanceof cls)) return undefined
    const steps = read(builder, call)
    return steps === undefined ? undefined : [...steps]
  })
}
/** An entry call's step: its arguments as given, a trailing `undefined` left out as the call left it. */
export function nativeTsStep(
  name: string,
  args: readonly unknown[],
  from: string | undefined = FROM,
): NativeStep {
  const given = [...args]
  while (given.length > 0 && given[given.length - 1] === undefined) given.pop()
  return { name, ...(from !== undefined ? { from } : {}), args: given }
}

function className(builder: object): string {
  return classNameOf(builder, 'builder')
}

/** eess-ts's `RuleBuilder` and `TerminalBuilder`: the bases a builder class written outside eess-ts extends. */
export const baseClasses = new Set<unknown>()
export function nativeTsBase(cls: BuilderClass): void {
  baseClasses.add(cls)
}

/**
 * Why `builder` has no plan the engine can judge, read from its class (finding 4633, made
 * structural): a builder class written outside eess-ts on eess-ts's `RuleBuilder` or
 * `TerminalBuilder`, whose elements are its own `getElements()`; or a subclass of one of eess-ts's
 * builders that overrides what that builder does, which its base's plan does not say. `undefined`
 * for eess-ts's own builders (an entry's, or one an entry's recorded steps made) and for a subclass
 * that only adds steps (each a step of its plan, which the engine reads or declines by name).
 */
/** Whether `o` is a builder: an object of eess-ts's builder classes or of their bases. */
function isBuilder(o: object): boolean {
  for (
    let proto = protoOf(o);
    proto !== null && proto !== Object.prototype;
    proto = protoOf(proto)
  ) {
    const ctor = member(proto, 'constructor')
    if (ownClasses.has(ctor) || baseClasses.has(ctor)) return true
  }
  return false
}

function unplannedWhy(builder: object): { outside: boolean; why: string } | undefined {
  const above: object[] = []
  let proto = protoOf(builder)
  const ctorOf = (p: object): unknown => member(p, 'constructor')
  while (
    proto !== null &&
    proto !== Object.prototype &&
    !ownClasses.has(ctorOf(proto)) &&
    !baseClasses.has(ctorOf(proto))
  ) {
    above.push(proto)
    proto = protoOf(proto)
  }
  if (proto === null || proto === Object.prototype) return undefined
  if (baseClasses.has(ctorOf(proto))) {
    // A builder an entry's recorded steps made (`crossLayer(p)….mapping()…`) carries its plan.
    const first = nativeRecipes.get(builder)?.[0]
    if (first !== undefined && first.unrecorded === undefined) return undefined
    return {
      outside: true,
      why: `a ${className(builder)}, a builder class written outside eess-ts: its elements are its own getElements(), which no plan of eess-ts names`,
    }
  }
  if (above.length === 0) return undefined
  const base = proto
  const changed = above.flatMap((p) =>
    Object.getOwnPropertyNames(p).filter(
      (k) => k !== 'constructor' && k in base && !DATA_HOOKS.has(k),
    ),
  )
  if (changed.length === 0) return undefined
  const baseName = str(member(ctorOf(base), 'name')) ?? 'builder'
  return {
    outside: false,
    why: `a ${className(builder)}, a subclass of eess-ts's ${baseName} written outside eess-ts, overrides ${[...new Set(changed)].map((k) => `${k}()`).join(', ')}: what it changes is in no plan`,
  }
}

// ─── The terminal, judged whole (ADR-025 clause 1, finding 4285) ─────────────

export interface Terminal {
  builder: object
  terminal: 'violations' | 'check' | 'warn'
  options?: CheckOptions
}

/**
 * The terminal about to collect (`check()`, `warn()`, `violations()` say so first): its collection
 * asks the engine for the terminal whole, so nothing here filters or formats the receipt.
 */
let next: Terminal | undefined
export function nativeTerminalNext(
  builder: object,
  terminal: Terminal['terminal'],
  options?: CheckOptions,
): void {
  next = { builder, terminal, options }
}
function takeTerminal(builder: object): Terminal | undefined {
  const t = next
  next = undefined
  return t?.builder === builder ? t : undefined
}

/**
 * What the engine's terminal left for eess-ts's own terminal to hold where it throws or returns: by
 * the receipt `collectWithAssertionGuard()` handed on, the list a check or a warn throws (`outcomes`;
 * the receipt handed on is a stand-in that nothing reads before `executeCheck`/`executeWarn` replay
 * it), or the receipt `violations()` returns (`receipts`).
 */
const outcomes = new WeakMap<object, ArchViolation[]>()
const receipts = new WeakMap<object, CollectResult>()

/**
 * The terminal's outcome for eess-ts's `executeCheck`/`executeWarn`/`violations()` to replay: the
 * list a check throws (none for a pass), the configuration findings a warn throws, or the receipt
 * `violations()` returns; `undefined` for a receipt the engine handed over whole, or none of these.
 * Asking forgets a terminal still waiting (the survey answered it in JavaScript).
 */
export function nativeTsReplayed(given: readonly ArchViolation[]): ArchViolation[] | undefined {
  next = undefined
  const held = outcomes.get(given) ?? receipts.get(given)
  if (held === undefined) return undefined
  outcomes.delete(given)
  receipts.delete(given)
  return held
}

/** `violations()`'s receipt, as the engine's terminal answered it; `undefined` where it did not. */
export function nativeTsReceipt(given: readonly ArchViolation[]): CollectResult | undefined {
  next = undefined
  const held = receipts.get(given)
  if (held === undefined) return undefined
  receipts.delete(given)
  return held
}

/** The request's fields for the terminal: its kind, its options, and where the run stands. */
export function terminalFields(subject: string, t: Terminal): Record<string, unknown> {
  const run = nativeRunState({ read: true })
  return {
    terminal: t.terminal,
    aggregating: callerAggregates(),
    stdoutIsTerminal: process.stdout?.isTTY === true,
    run: { suppressions: run.suppressions, diffNoticed: run.diffNoticed },
    ...nativeOptionsData(DIALECT, subject, t.options, nativeBaselineData),
  }
}

/** The engine's terminal, done: its writes made, the run's state taken in, its outcome held. */
export function replay(
  subject: string,
  t: Terminal,
  line: Record<string, unknown>,
  steps: readonly NativeStep[],
): CollectResult {
  if (typeof line['terminal'] !== 'object' || line['terminal'] === null) {
    // A library that does not read `terminal` answers the receipt alone (eess-plan/1).
    return nativeDecline(
      DIALECT,
      subject,
      'operation-not-read',
      'the library answers no terminal for a rule',
    )
  }
  const done = rec(line['terminal'])
  const run = rec(done['run'])
  const suppressions = recs(run['suppressions'])
  if (suppressions.length > 0 || run['diffNoticed'] === true) {
    nativeRunState({ record: suppressions, diffNoticed: run['diffNoticed'] === true })
  }
  // What its dependency conditions tested of their edges, recorded in the run as eess-ts's own
  // conditions record it (`recordEdgeCoverage`).
  const coverage = recs(run['coverage'])
  if (coverage.length > 0) nativeRunState({ coverage })
  nativeWritten(
    list(done['writes']).flatMap((w): ['stderr' | 'stdout', string][] => {
      const [stream, text] = list(w)
      if (typeof text !== 'string' || (stream !== 'stderr' && stream !== 'stdout')) return []
      if (stream !== 'stderr') return [[stream, text]]
      const kept = onceEach(text, steps)
      return kept === '' ? [] : [[stream, kept]]
    }),
  )
  noteWritten(num(done['written']) ?? 0)
  nativeCountReported(`eess-ts ${t.terminal}`)
  const own = (found: unknown): ArchViolation[] => recs(found).map((f) => nativeViolationOf(f))
  const threw = done['threw'] === null ? undefined : rec(done['threw'])
  const result = done['result'] === null ? undefined : rec(done['result'])
  if (t.terminal !== 'violations') {
    // A stand-in for the receipt: `executeCheck`/`executeWarn` replay the outcome it is the key of.
    const token = collectResult([], { examined: 0 })
    outcomes.set(token, threw === undefined ? [] : own(threw['violations']))
    return token
  }
  const held = collectResult(own(threw?.['violations'] ?? result?.['violations']), {
    examined: num(result?.['examined']) ?? 0,
    ...(result?.['sourceEmpty'] === true ? { sourceEmpty: true } : {}),
    ...(result?.['declaredEmpty'] === true ? { declaredEmpty: true } : {}),
  })
  receipts.set(held, held)
  return held
}

// ─── Hand-written conditions, called back (decision record 4340) ─────────────

/**
 * A matcher the adopter wrote (`ExpressionMatcher`: `matches`, not made by eess-ts's recorded
 * factories), by the names of its `syntaxKinds`; `undefined` for anything else. A trivia matcher
 * (`matchedTriviaPositions`) is sent marked `trivia`, and the engine asks it for its positions. Its
 * kinds are read by the numbers the views of the project `rule` is over answer (bug 0736).
 */
function matcherKinds(v: object, rule: readonly NativeStep[]): string[] | undefined {
  if (typeof member(v, 'matches') !== 'function') return undefined
  const steps = nativeRecipes.get(v)
  // eess-ts's own matcher is the engine's to read: its kinds are not asked here (finding 6150: the
  // ask loaded ts-morph for a run that reads nothing of it).
  if (steps !== undefined && !steps.some((s) => s.args.some((a) => typeof a === 'function')))
    return undefined
  member(v, 'matchedTriviaPositions') // read as before, for a matcher the adopter wrote
  const syntaxKinds = member(v, 'syntaxKinds')
  // A matcher without kinds is sent with none, and the engine declines it by that.
  if (!Array.isArray(syntaxKinds)) return []
  loadedMayChange() // a plan is made as its rule is judged, and the caller may have loaded since the last
  const over = rule[0]?.args[0]
  if (typeof over !== 'object' || over === null) return matcherNames(syntaxKinds, undefined)
  const call = projectCallOf(over)
  if (call === undefined) {
    if (typeof member(over, '_project') !== 'object') return matcherNames(syntaxKinds, undefined)
    const { held } = heldPlan(over)
    return withHeld(handsOf([rec(held)]), () =>
      matcherNames(syntaxKinds, { held: num(member(held, 'id')) ?? 0 }),
    )
  }
  const named = call[0]?.args[0]
  const tsconfigs = (Array.isArray(named) ? strs(named) : strs([named])).map((t) => resolve(t))
  return matcherNames(syntaxKinds, { tsconfigs })
}

/** A node the engine names by its span (`getStart()`, `getEnd()`) and the kinds it can be (none: any but a syntax list). */
interface Spanned {
  start: number
  end: number
  kinds: string[]
  /** A matcher's candidate: its `getPos()`, its number in the walk (the file's own 0), and which of those of its kind and span it is, where it is not the first ({@link candidateOf}). */
  pos?: number
  walk?: number
  nth?: number
}
/**
 * An element as the engine hands it: a node, or a function (`fn`, `name`) as eess-ts's `ArchFunction`.
 * In a file whose view the engine does not build, by span (`at`, `null` for the file itself; a
 * function's function-like node by `fnAt`), found in the call's own ts-morph project (finding 4923).
 */
interface Handed {
  file: string
  node: number
  at?: Spanned | null
  fnAt?: { body: Spanned | null; kinds: string[] }
  fn?: number | null
  name?: string | null
  jsx?: boolean
  call?: boolean
  /** What the engine answers of a call or a JSX element (finding 5630), which it is wrapped in. */
  facts?: unknown
  /** What the engine knows of a function: `isExported()`, `isAsync()`, `getScope()`. */
  exported?: boolean
  async?: boolean
  scope?: 'public' | 'protected' | 'private'
  /** A module handed as the caller's own source file of `file` (finding 5690), or another element by its span as the caller's own node (finding 5695), and whether this handle was sent no view of a module's file with its text. */
  own?: true
  viewless?: true
}
/** An element of the engine's answer, read (`eess-plan-1.schema.json`'s handed element). */
function handed(v: unknown): Handed {
  const e = rec(v)
  const fn = e['fn']
  const name = e['name']
  const scope = e['scope']
  const spanned = 'at' in e
  return {
    file: String(e['file']),
    node: num(e['node']) ?? 0,
    ...(spanned ? { at: e['at'] === null ? null : spanOf(e['at']) } : {}),
    ...(spanned && isRecord(fn)
      ? {
          fnAt: { body: fn['body'] === null ? null : spanOf(fn['body']), kinds: strs(fn['kinds']) },
        }
      : {}),
    ...(fn === undefined || spanned ? {} : { fn: typeof fn === 'number' ? fn : null }),
    ...(name === undefined ? {} : { name: typeof name === 'string' ? name : null }),
    ...(typeof e['jsx'] === 'boolean' ? { jsx: e['jsx'] } : {}),
    ...(typeof e['call'] === 'boolean' ? { call: e['call'] } : {}),
    ...('facts' in e ? { facts: e['facts'] } : {}),
    ...(typeof e['exported'] === 'boolean' ? { exported: e['exported'] } : {}),
    ...(typeof e['async'] === 'boolean' ? { async: e['async'] } : {}),
    ...(scope === 'public' || scope === 'protected' || scope === 'private' ? { scope } : {}),
    ...(e['own'] === true ? { own: true as const } : {}),
    ...(e['viewless'] === true ? { viewless: true as const } : {}),
  }
}

/** What the denominator counts a native `subjects()` under: a selection, not a rule run. */
const SUBJECTS_TALLY = 'eess-ts subjects()'

/**
 * `subjects()` of an eess-ts builder, answered by the engine (finding 4378 for `functions()`; every
 * other builder in this round): the elements its selection keeps, each eess-ts's own element over
 * the engine's view (an `ArchFunction`, an `ArchCall`, an `ArchJsxElement`, or the node of a module
 * or a class). No JavaScript engine answers it: a selection the engine does not answer, or a builder
 * with no plan, fails by its reason.
 */
export function nativeSubjects(builder: object): readonly unknown[] {
  nativeHeadRecorded(builder)
  return subjectsNatively(builder)
}

/** The plan of a builder asked for its elements, or a decline by why it has none. */
function selectionPlan(
  builder: object,
  tally: string,
  subject: string,
): { plan: { chain: unknown[] }; hosts: object[] } {
  const steps = nativeRecipes.get(builder)
  const unplanned = unplannedWhy(builder)
  if (steps === undefined || unplanned !== undefined) {
    return nativeDecline(
      tally,
      subject,
      'rule-kind-not-ported',
      unplanned?.why ??
        `a ${className(builder)} made inside eess's own call, where the recorder does not reach: its plan is not known`,
    )
  }
  const hosts: object[] = []
  const ctx = planContext(steps, hosts)
  const plan = { chain: nativeChainToPlan(steps, ctx) }
  if (ctx.unrecorded.length > 0) {
    return nativeDecline(
      tally,
      subject,
      'value-not-data',
      `a builder made outside the recorded entry points (${ctx.unrecorded[0] ?? ''})`,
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
  return { plan, hosts }
}

/** What the denominator counts a native `examinedUnits()` under. */
const EXAMINED_TALLY = 'eess-ts examinedUnits()'

/**
 * `examinedUnits()` of an eess-ts rule whose units the engine finds (a crossLayer rule's pairs,
 * which its `mapping(fn)` decides, called back): what its receipt would count, its conditions not
 * run.
 */
function nativeTsExamined(builder: object): number {
  nativeHeadRecorded(builder)
  const subject = 'examinedUnits()'
  // A builder class written outside eess-ts on `RuleBuilder`: `filterElements().length`, the
  // elements its own `getElements()` gave that every predicate admits (native-stranger.ts).
  const outside =
    unplannedWhy(builder)?.outside === true
      ? nativeStranger()?.selected(builder, 'subjects')
      : undefined
  if (outside !== undefined) return outside.elements.length
  const { plan, hosts } = selectionPlan(builder, EXAMINED_TALLY, subject)
  const host = hostFor(plan, hosts, viewsOf(nativeHandle()), true)
  const line = nativeAskTs(
    subject,
    { op: 'rule', id: subject, plan, examined: true },
    host,
    builder,
  )
  throwRefused(line)
  const examined = line['examined']
  if (line['judged'] !== true || typeof examined !== 'number') {
    return nativeDecline(EXAMINED_TALLY, subject, 'rule-kind-not-ported', String(line['reason']))
  }
  nativeJudged(EXAMINED_TALLY)
  return examined
}

function subjectsNatively(builder: object): unknown[] {
  const subject = 'subjects()'
  const outside =
    unplannedWhy(builder)?.outside === true
      ? nativeStranger()?.selected(builder, 'subjects')
      : undefined
  if (outside !== undefined) return outside.elements // a builder class written outside eess-ts (native-stranger.ts)
  const { plan, hosts } = selectionPlan(builder, SUBJECTS_TALLY, subject)
  const views = viewsOf(nativeHandle())
  const host = hostFor(plan, hosts, views, true)
  const line = nativeAskTs(
    subject,
    { op: 'rule', id: subject, plan, subjects: true },
    host,
    builder,
  )
  throwRefused(line)
  if (line['judged'] !== true || !Array.isArray(line['subjects'])) {
    return nativeDecline(SUBJECTS_TALLY, subject, 'rule-kind-not-ported', String(line['reason']))
  }
  const held = heldIdOf(plan)
  // The plan's project built by hand in hand while its elements are found (finding 6028).
  const elements = withHeld(handsOf(heldRefs(plan)), () => {
    // The project a node's `getProject()` names: the one the engine read the selection from, named
    // before its views are held, so each is shared with that project's checker alone (finding 6022).
    views.project = held === undefined ? projectDataOf(line['project']) : { held }
    heldAsOf(views, line)
    for (const data of filesOf(line['files'])) views.add(data)
    return list(line['subjects']).map((e) => elementOf(views, handed(e)))
  })
  nativeJudged(SUBJECTS_TALLY)
  return elements
}

function elementOf(views: Views, e: Handed): unknown {
  if (e.at !== undefined)
    return e.own === true ? ownSpannedOf(views, e, e.at) : spannedElementOf(views, e, e.at)
  if (e.own === true) return ownFileOf(views, e.file, e.viewless === true)
  const viewed = views.node(e.file, e.node)
  // A project the caller built by hand: the caller's own ts-morph node, which its project holds, as
  // stock hands it; the view where that project holds no such node.
  const real = heldNodes(views)
  const node = real?.(viewed) ?? viewed
  const wrapped = modelOf(node, e)
  if (wrapped !== undefined) return wrapped
  if (e.fn === undefined) return node
  const fn = e.fn === null ? undefined : views.node(e.file, e.fn)
  return functionOver(node, fn === undefined ? undefined : (real?.(fn) ?? fn), e)
}

/**
 * A call or a JSX element the engine handed, as eess-ts's own `ArchCall` or `ArchJsxElement` over
 * the node (a view, or the caller's own), in what the engine answered of it with the element
 * (finding 5630): nothing is read off the node. The node stands in for ts-morph's, which no type
 * can say, so each is made dynamically (`Reflect.apply`) rather than through a cast (ADR-005).
 * `undefined` for any other element.
 */
function modelOf(node: unknown, e: Handed): unknown {
  if (e.call !== true && e.jsx !== true) return undefined
  if (e.facts === undefined)
    throw new NativeHostError(
      `the engine handed a ${e.call === true ? 'call' : 'JSX element'} of ${e.file} without its facts`,
    )
  const facts = e.facts
  return elementOver(node, e.call === true ? 'call' : 'jsx', () =>
    Reflect.apply(e.call === true ? archCallOf : archJsxElementOf, undefined, [node, () => facts]),
  )
}

/** The `ArchFunction`, `ArchCall` or `ArchJsxElement` handed over a node, by the node, then by what it is of. */
const elementsOver = new WeakMap<object, Map<string, { of: readonly unknown[]; made: unknown }>>()

/**
 * The one object `make` makes over `node` as a `kind` (bug 1144): what a rule's functions are handed
 * over a node is the object they were handed before, as eess-ts's collections kept theirs. `of` is
 * what else it is made of; it is made again where that is another, or where the caller edited the
 * node's file (its compiler node is another).
 */
function elementOver(
  node: unknown,
  kind: string,
  make: () => unknown,
  ...of: readonly unknown[]
): unknown {
  if (typeof node !== 'object' || node === null) return make()
  const kinds =
    elementsOver.get(node) ?? new Map<string, { of: readonly unknown[]; made: unknown }>()
  elementsOver.set(node, kinds)
  const from = isNativeView(node) ? of : [member(node, 'compilerNode'), ...of]
  const kept = kinds.get(kind)
  if (kept?.of.length === from.length && kept.of.every((x, i) => x === from[i])) return kept.made
  const made = make()
  kinds.set(kind, { of: from, made })
  return made
}

/** {@link viewFunction}, one object per function-like node and name ({@link elementOver}). */
function functionOver(node: object, fn: object | undefined, e: Handed): unknown {
  const name = e.name ?? undefined
  const make = (): unknown => viewFunction(node, fn, name, e)
  return elementOver(node, `function ${name ?? ''}`, make, fn, e.exported, e.async, e.scope)
}

/** A span the engine names (`eess-plan-1.schema.json`'s `eess-ts-span-kinds`), read. */
function spanOf(v: unknown): Spanned {
  const s = rec(v)
  const pos = num(s['pos'])
  const nth = num(s['nth'])
  const walk = num(s['walk'])
  return {
    start: num(s['start']) ?? -1,
    end: num(s['end']) ?? -1,
    kinds: strs(s['kinds']),
    ...(pos === undefined ? {} : { pos }),
    ...(nth === undefined ? {} : { nth }),
    ...(walk === undefined ? {} : { walk }),
  }
}

/**
 * An element of a file whose view the engine does not build (a form its walk does not rebuild,
 * finding 4923), as eess-ts hands it: the node of the source file the call's own ts-morph project
 * holds (the caller's for a project built by hand; for a `project()` or a `workspace()`, the one
 * eess-ts holds for it, made now if it has not been, as a type read makes it), wrapped as
 * {@link elementOf} wraps a view's.
 */
function spannedElementOf(views: Views, e: Handed, at: Spanned | null): unknown {
  const sf = ownSourceFile(views, e.file)
  if (at === null) return sf
  const node = spannedNodeOf(sf, at, e.file)
  const wrapped = modelOf(node, e)
  if (wrapped !== undefined) return wrapped
  if (e.fnAt === undefined) return node
  const like = e.fnAt.kinds
  let fn: unknown
  if (e.fnAt.body === null)
    fn = like.includes(String(callMethod(node, 'getKindName'))) ? node : undefined
  else {
    fn = callMethod(spannedNodeOf(sf, e.fnAt.body, e.file), 'getParent')
    while (
      typeof fn === 'object' &&
      fn !== null &&
      !like.includes(String(callMethod(fn, 'getKindName')))
    )
      fn = callMethod(fn, 'getParent')
    if (typeof fn !== 'object' || fn === null)
      throw new NativeHostError(
        `the engine named a function's body at ${String(e.fnAt.body.start)}-${String(e.fnAt.body.end)} of ${e.file}, which lies in no function-like node`,
      )
  }
  return functionOver(node, typeof fn === 'object' && fn !== null ? fn : undefined, e)
}

/**
 * An element the engine handed by its span as the caller's own node (finding 5695), as
 * {@link elementOf} hands a view's: the node of the caller's source file of that path with that
 * span and one of its kinds, wrapped as {@link spannedElementOf} wraps one. Where the caller's
 * project holds no such file or node (a population frozen at an older version), the file is asked
 * of the engine (`wants`), which hands its elements again by their nodes in its view.
 */
function ownSpannedOf(views: Views, e: Handed, at: Spanned | null): unknown {
  const sf = ownFileIn(views, e.file)
  const found = sf !== undefined ? ownSpanned(sf, e, at) : undefined
  if (found !== undefined) return found
  return wantedOwn(e.file)
}

/** The caller's source file of `path` in the project the call back names, which the caller built by hand; `undefined` where it holds none. */
function ownFileIn(views: Views, path: string): object | undefined {
  const p = views.project
  const tsm = p !== undefined && p !== null && 'held' in p ? heldProjectOf(p.held) : undefined
  const sf: unknown = tsm === undefined ? undefined : callMethod(tsm, 'getSourceFile', path)
  return typeof sf === 'object' && sf !== null ? sf : undefined
}

/** A file whose element the engine handed as the caller's own node and the caller's project holds no node of: asked of the engine (`wants`). */
function wantedOwn(path: string): never {
  if (owning === undefined)
    throw new NativeHostError(
      `the engine handed an element of ${path} as the caller's own node outside a call back`,
    )
  owning.wanted.add(path)
  throw new ViewWanted(path)
}

/** The kinds `ArchJsxElement.getNode()` can be. */
const JSX_KINDS: readonly string[] = ['JsxElement', 'JsxSelfClosingElement']

/**
 * The elements of a call back that hands the calls or the JSX elements of a project the caller
 * built by hand by file (`{"of": "call" | "jsx", "files": [[path, flat]…]}`, finding 5767): each
 * the caller's own node, wrapped as {@link modelOf} wraps one in the facts the file's list holds. A
 * call's list is laid out as `collectCallsOfFiles` answers (`start, end, object, method, n` and the
 * `n` arguments), its node found among its file's calls ({@link nodesOfKind}: a walk the
 * population frozen in the same request shares); a JSX element's is `start, end, facts`, its node
 * found as {@link ownNodeAt} finds it. Where the caller's project holds no such file or node, the
 * file is asked of the engine (`wants`), which hands the elements again one by one
 * ({@link ownSpannedOf}).
 */
function ownElementsOf(views: Views, own: Record<string, unknown>): unknown[] {
  const jsx = own['of'] === 'jsx'
  const out: unknown[] = []
  for (const entry of list(own['files'])) {
    const [path, listed] = list(entry)
    const file = String(path)
    const flat = list(listed)
    const sf = ownFileIn(views, file) ?? wantedOwn(file)
    if (jsx) {
      for (let at = 0; at + 2 < flat.length; at += 3) {
        const node =
          ownNodeAt(sf, {
            start: num(flat[at]) ?? -1,
            end: num(flat[at + 1]) ?? -1,
            kinds: [...JSX_KINDS],
          }) ?? wantedOwn(file)
        const facts = flat[at + 2]
        const make = (): unknown => Reflect.apply(archJsxElementOf, undefined, [node, () => facts])
        out.push(elementOver(node, 'jsx', make))
      }
      continue
    }
    const calls = nodesOfKind(sf, 'CallExpression')
    for (const at of callPlacesOf(flat)) {
      const node = calls?.(`${String(flat[at])}:${String(flat[at + 1])}`) ?? wantedOwn(file)
      const make = (): unknown => Reflect.apply(archCallAt, undefined, [node, flat, at])
      out.push(elementOver(node, 'call', make))
    }
  }
  return out
}

/** {@link spannedElementOf}'s element of `sf`, the caller's own source file; `undefined` where it holds no node there. */
function ownSpanned(sf: object, e: Handed, at: Spanned | null): unknown {
  if (at === null) return sf
  const node = ownNodeAt(sf, at)
  if (node === undefined) return undefined
  const wrapped = modelOf(node, e)
  if (wrapped !== undefined) return wrapped
  if (e.fnAt === undefined) return node
  const like = e.fnAt.kinds
  let fn: unknown
  if (e.fnAt.body === null)
    fn = like.includes(String(callMethod(node, 'getKindName'))) ? node : undefined
  else {
    const body = ownNodeAt(sf, e.fnAt.body)
    if (body === undefined) return undefined
    fn = callMethod(body, 'getParent')
    while (
      typeof fn === 'object' &&
      fn !== null &&
      !like.includes(String(callMethod(fn, 'getKindName')))
    )
      fn = callMethod(fn, 'getParent')
    if (typeof fn !== 'object' || fn === null) return undefined
  }
  return functionOver(node, typeof fn === 'object' && fn !== null ? fn : undefined, e)
}

/**
 * {@link spannedNodeIn} in the caller's own source file, found by its compiler nodes (finding
 * 5695): from the file down, the child (`ts.forEachChild`) whose span holds `at.start`, and of
 * those whose `getStart()` and `getEnd()` are the span's, the innermost of one of `at.kinds` (any
 * but a syntax list for none), as the caller's ts-morph wraps it (the wrapper its own walk hands).
 * Only the nodes of that span are wrapped, where {@link spannedNodeIn} wraps each node down to
 * it. A ts-morph that does not wrap a compiler node so is walked as {@link spannedNodeIn} walks.
 */
function ownNodeAt(sf: object, at: Spanned): object | undefined {
  const root: unknown = member(sf, 'compilerNode')
  if (
    !isCompilerSourceFile(root, tsMorphKinds(tsMorphAnchorOf(sf))) ||
    typeof member(sf, '_getNodeFromCompilerNode') !== 'function'
  )
    return spannedNodeIn(sf, at)
  let found: object | undefined
  let next: ts.Node = root
  for (;;) {
    const child = childrenOf(next, (k) => (k.pos <= at.start && at.start < k.end ? k : undefined))
    if (child === undefined) break
    next = child
    const start = next.getStart(root)
    if (start > at.start || next.end < at.end) break
    if (start === at.start && next.end === at.end) {
      const node = callMethod(sf, '_getNodeFromCompilerNode', next)
      const kind = String(callMethod(node, 'getKindName'))
      if (
        typeof node === 'object' &&
        node !== null &&
        (at.kinds.length === 0 ? kind !== 'SyntaxList' : at.kinds.includes(kind))
      )
        found = node
    }
  }
  return found
}

/**
 * Whether `v` is a source file's compiler node, its kind numbered as the caller's ts-morph numbers
 * kinds (the TypeScript it carries, which made it): one numbered otherwise is walked by its ts-morph's
 * own methods, which name kinds as it numbers them.
 */
function isCompilerSourceFile(
  v: unknown,
  kinds: Readonly<Record<string, number | string | undefined>>,
): v is ts.SourceFile {
  return (
    member(v, 'kind') === kinds['SourceFile'] &&
    typeof member(v, 'getStart') === 'function' &&
    typeof member(v, 'forEachChild') === 'function' &&
    typeof member(v, 'text') === 'string'
  )
}

/**
 * TypeScript's `forEachChild` of a compiler node, through the node's own method: its children as the
 * TypeScript that made it reads them, whatever TypeScript eess-ts loaded (bug 0725).
 */
function childrenOf<T>(node: ts.Node, visit: (child: ts.Node) => T | undefined): T | undefined {
  // The walk stops at the first child `visit` answers for: what it answered last is that answer.
  let found: T | undefined
  callMethod(node, 'forEachChild', (k: ts.Node) => (found = visit(k)))
  return found
}

/** The source file of `path` in the ts-morph project the call names; refused by name where there is none. */
function ownSourceFile(views: Views, path: string): object {
  const p = views.project
  let tsm: unknown
  if (p !== undefined && p !== null) {
    if ('held' in p) tsm = heldProjectOf(p.held)
    else if ('tsconfig' in p) tsm = tsMorphProjectOf(p.tsconfig)
    else tsm = tsMorphWorkspaceOf(p.tsconfigs)
  }
  if (typeof tsm !== 'object' || tsm === null)
    throw new NativeHostError(
      `the native view of ${path} is not built, and the call names no ts-morph project that holds it`,
    )
  const last = lastOwnFile.get(tsm)
  if (last?.path === path && callMethod(last.file, 'wasForgotten') !== true) return last.file
  const file = callMethod(tsm, 'getSourceFile', path)
  if (typeof file !== 'object' || file === null)
    throw new NativeHostError(
      `the engine handed an element of ${path}, which the call's ts-morph project does not hold`,
    )
  lastOwnFile.set(tsm, { path, file })
  return file
}
/** The file each ts-morph project was last asked for: elements come file by file, and ts-morph looks a path up anew each time. */
const lastOwnFile = new WeakMap<object, { path: string; file: object }>()

/**
 * The innermost node of `sf` with `getStart()` `at.start`, `getEnd()` `at.end` and a kind among
 * `at.kinds` (any but a syntax list for none), found by `getChildAtPos` from the file down, as the
 * engine's walk finds it (`host_view::spanned`). A node the file does not hold refuses, by name.
 */
function spannedNodeOf(sf: object, at: Spanned, path: string): object {
  const found = at.pos === undefined ? spannedNodeIn(sf, at) : candidateOf(sf, at)
  if (found === undefined)
    throw new NativeHostError(
      `the engine named a node at ${String(at.start)}-${String(at.end)} of ${path} (${at.kinds.join(', ') || 'any kind'}), which the call's ts-morph project does not hold`,
    )
  return found
}

/**
 * How the candidates of a file's matchers are found in it, while it is as it was: by the kinds they
 * named, or among all it holds, once they named more kinds than a walk each is worth.
 */
interface Candidates {
  compiler: unknown
  byKind: Map<string, KindWalk | undefined>
  all: unknown[] | undefined
}
const candidatesOf = new WeakMap<object, Candidates>()
/** How many kinds are walked for one by one: a matcher that names its kinds names few, and one that names none is asked of some two hundred. */
const KINDS_WALKED = 6

/**
 * A matcher's candidate in the source file `sf` (bug 1144), which the engine names by its place in
 * the walk: found by its kind and span among the file's compiler nodes, or, where a walk of those
 * does not reach it (a token, a comment, a syntax list) or its matcher names no kind, as the walk's
 * node of that number, since the walk is `getDescendants()`. `undefined` where that is another kind
 * or lies elsewhere: never another node in its place.
 */
function candidateOf(sf: object, at: Spanned): object | undefined {
  const compiler = member(sf, 'compilerNode')
  let kept = candidatesOf.get(sf)
  if (kept?.compiler !== compiler) kept = undefined
  kept ??= { compiler, byKind: new Map(), all: undefined }
  candidatesOf.set(sf, kept)
  const { byKind } = kept
  const kind = at.kinds.join()
  if (kept.all === undefined && at.nth === undefined) {
    if (!byKind.has(kind) && byKind.size < KINDS_WALKED)
      byKind.set(kind, compilerNodesOfKind(sf, kind, 'pos'))
    const found = byKind.get(kind)?.(`${String(at.pos)}:${String(at.end)}`)
    if (found !== undefined) return found
  }
  const nodeAt = (): unknown => kept.all?.[(at.walk ?? 0) - 1]
  kept.all ??= list(callMethod(sf, 'getDescendants'))
  if (callMethod(nodeAt(), 'wasForgotten') === true)
    kept.all = list(callMethod(sf, 'getDescendants'))
  const node = nodeAt()
  if (typeof node !== 'object' || node === null) return undefined
  const its = member(node, 'compilerNode')
  return member(its, 'pos') === at.pos &&
    member(its, 'end') === at.end &&
    String(callMethod(node, 'getKindName')) === kind
    ? node
    : undefined
}

/** {@link spannedNodeOf}'s node; `undefined` where `sf` holds none. */
function spannedNodeIn(sf: object, at: Spanned): object | undefined {
  let found: object | undefined
  let next: unknown = sf
  for (;;) {
    next = callMethod(next, 'getChildAtPos', at.start)
    if (typeof next !== 'object' || next === null) break
    const start = callMethod(next, 'getStart')
    const end = callMethod(next, 'getEnd')
    if (typeof start !== 'number' || typeof end !== 'number' || start > at.start || end < at.end)
      break
    if (start === at.start && end === at.end) {
      const kind = String(callMethod(next, 'getKindName'))
      if (at.kinds.length === 0 ? kind !== 'SyntaxList' : at.kinds.includes(kind)) found = next
    }
  }
  return found
}

/**
 * The caller's own node for a view's, in the project the call names when the caller built it by
 * hand (`heldPlan`): the node of the same kind and span in its source file of that path, the first
 * of `getDescendants()`'s order. `undefined` for a project eess-ts reads itself, whose ts-morph
 * project the engine's views stand in for.
 */
function heldNodes(views: Views): ((view: NodeView) => object | undefined) | undefined {
  const p = views.project
  if (p === undefined || p === null || !('held' in p)) return undefined
  const tsm = heldProjectOf(p.held)
  if (tsm === undefined) return undefined
  return (view) => {
    const sf = callMethod(tsm, 'getSourceFile', view.getSourceFile().getFilePath())
    if (typeof sf !== 'object' || sf === null) return undefined
    const kind = view.getKindName()
    if (kind === 'SourceFile') return sf
    return heldNodeAt(sf, `${kind}:${String(view.getPos())}:${String(view.getEnd())}`)
  }
}

/**
 * What the call back being answered was sent beside modules handed as the caller's own source
 * files (finding 5690): the files whose views it was sent now, those whose views the engine does
 * not build (`unbuilt`), and the files whose views the host asks for (`wanted`).
 */
interface Owning {
  fresh: ReadonlySet<string>
  unbuilt: ReadonlySet<string>
  wanted: Set<string>
}
let owning: Owning | undefined

/**
 * A module the engine handed as the caller's own source file (finding 5690), as {@link elementOf}
 * hands a module's view: the caller's source file of that path, which {@link heldNodes} finds; else
 * the module's view, asked of the engine where this handle was not sent it with its text
 * (`viewless`); else, where the engine builds no view of the file, the source file the call's
 * ts-morph project holds, as an element handed by its span is found ({@link ownSourceFile}).
 */
function ownFileOf(views: Views, path: string, viewless: boolean): unknown {
  const p = views.project
  const tsm = p !== undefined && p !== null && 'held' in p ? heldProjectOf(p.held) : undefined
  const sf: unknown = tsm === undefined ? undefined : callMethod(tsm, 'getSourceFile', path)
  if (typeof sf === 'object' && sf !== null) return sf
  if (owning?.unbuilt.has(path) === true) return ownSourceFile(views, path)
  if (!viewless || owning === undefined || owning.fresh.has(path)) return views.node(path, 0)
  owning.wanted.add(path)
  throw new ViewWanted(path)
}

/** A held source file's nodes by kind and span, made from one walk of it (finding 4748). */
interface HeldNodeIndex {
  /** The compiler node the walk read: an edit to the file makes another. */
  compiler: unknown
  nodes: Map<string, object>
}
let heldNodeIndex = new WeakMap<object, HeldNodeIndex>()
// What eess-ts's caches would hold goes with them (`resetProjectCache()`).
registerCacheReset(() => {
  toldOwnTree.clear()
  heldStates = new WeakMap<object, HeldState>()
  memoIds = new WeakMap<object, number>()
  heldNodeIndex = new WeakMap<object, HeldNodeIndex>()
  outsideViews = new Map<string, OutsideViews>()
})

/**
 * The node of `sf` at `at` (`kind:pos:end`), the first of its `getDescendants()` with that kind and
 * span: looked up in the file's index, made by one walk of it and made again when the file was
 * edited (its compiler node is another) or the node was forgotten (`forget()`,
 * `forgetNodesCreatedInBlock()`), where the walk would hand a new wrapper.
 */
function heldNodeAt(sf: object, at: string): object | undefined {
  const compiler = member(sf, 'compilerNode')
  let index = heldNodeIndex.get(sf)
  if (index === undefined || index.compiler !== compiler) index = heldNodeWalk(sf, compiler)
  let found = index.nodes.get(at)
  if (found !== undefined && callMethod(found, 'wasForgotten') === true)
    found = heldNodeWalk(sf, compiler).nodes.get(at)
  return found
}

function heldNodeWalk(sf: object, compiler: unknown): HeldNodeIndex {
  const nodes = new Map<string, object>()
  for (const n of list(callMethod(sf, 'getDescendants'))) {
    if (typeof n !== 'object' || n === null) continue
    const at = `${String(callMethod(n, 'getKindName'))}:${String(callMethod(n, 'getPos'))}:${String(callMethod(n, 'getEnd'))}`
    if (!nodes.has(at)) nodes.set(at, n)
  }
  const index = { compiler, nodes }
  heldNodeIndex.set(sf, index)
  return index
}

/** The number a plan's project built by hand is named by (`heldPlan`), if it names one. */
function heldIdOf(plan: unknown): number | undefined {
  if (Array.isArray(plan)) {
    for (const v of plan) {
      const id = heldIdOf(v)
      if (id !== undefined) return id
    }
    return undefined
  }
  if (plan === null || typeof plan !== 'object') return undefined
  const id = member(member(plan, 'held'), 'id')
  if (typeof id === 'number') return id
  return heldIdOf(Object.values(plan))
}

/**
 * The views of a call or a selection the engine hands with `said` are of its read (`content`, spike
 * 0726): where it says to forget (`"forget": true`, the project it judges holds another text of a
 * file it sent before), every view held goes first, and the checkers built beside them.
 */
function heldAsOf(views: Views, said: Record<string, unknown>): void {
  if (said['forget'] === true) views.forget()
  views.content = contentOf(said['content'])
}

/** The content of the read an engine's answer names, if it names one. */
function contentOf(v: unknown): string | undefined {
  return typeof v === 'string' ? v : undefined
}

/** The views each handle was sent: dropped with the handle (`clearNative()`), as the engine drops its record of them. */
const viewsByHandle = new WeakMap<object, Views>()
function viewsOf(handle: object): Views {
  let v = viewsByHandle.get(handle)
  if (v === undefined) {
    v = asking(new Views())
    viewsByHandle.set(handle, v)
  }
  return v
}

/**
 * The views of the files a `project()` or `workspace()` holds, asked outside any rule (ADR-025
 * clause 6, finding 4345): an adopter's own test that walks `p.getSourceFiles()` gets
 * each file as a ts-morph-shaped `SourceFile`, as a hand-written function does, from the engine's
 * read of the project; no ts-morph project is made for it. One record of views per project, its
 * project named for good, so a type read is asked of that project's checker. Dropped with eess-ts's
 * caches (`resetProjectCache()`); a handle cleared since keeps them, as the views are the host's.
 */
let outsideViews = new Map<string, OutsideViews>()
/**
 * A project's record of views outside any rule: the views, and the stand-in of each file the engine
 * sends no view of. What `getSourceFiles()` handed for a file before its view was asked is with the
 * project's files (`HandedFiles.listed`).
 */
interface OutsideViews {
  views: Views
  unviewed: Map<string, object>
}

/** A project's new record of views outside any rule, of the read whose content is `content`. */
function outsideRecord(
  project: { tsconfig: string } | { tsconfigs: string[] },
  content: string | undefined,
): OutsideViews {
  const views = asking(new Views())
  views.project = project
  views.outside = true
  views.content = content
  // What an older read's list handed stands for no view of this one.
  views.handed.listed.clear()
  return { views, unviewed: new Map() }
}
/** How many files' views one request outside a rule asks for. */
const OUTSIDE_BATCH = 64
export function nativeProjectFiles(
  project: { tsconfig: string } | { tsconfigs: string[] },
): object[] {
  const key =
    'tsconfig' in project ? project.tsconfig : `(workspace ${project.tsconfigs.join(', ')})`
  const refuse = (why: string): never => {
    throw new EessViewError(
      `getSourceFiles() of ${'tsconfig' in project ? `project(${project.tsconfig})` : `workspace(${project.tsconfigs.join(', ')})`}: ${why}`,
    )
  }
  let held = outsideViews.get(key) ?? outsideRecord(project, undefined)
  const { paths, content, unviewed } =
    held.views.native?.files(project, refuse) ?? refuse('the engine is not asked here')
  // The record of another read is not handed out: the views, and the stand-ins a list handed, are
  // of the read the engine answers now, or made again (bug 0722).
  if (held.views.content !== content) held = outsideRecord(project, content)
  outsideViews.set(key, held)
  const { views, unviewed: apart } = held
  const unviewedOf = (path: string): object => {
    let own = apart.get(path)
    if (own === undefined) {
      own = unviewedFile(path, project)
      apart.set(path, own)
    }
    return own
  }
  if (unviewed !== undefined) return ownTreeFiles(paths, project, unviewed, unviewedOf)
  // A file whose view the project's functions were handed is that view, not asked again; one they
  // were handed of another read has its text asked now, as its nodes may be the caller's already.
  const other = paths.filter((path) => views.takeKnown(path, content))
  if (other.length > 0) views.fetchPaths(other, content, refuse)
  const { listed } = views.handed
  // The views of the files it holds none of are asked when the caller first reads more of one of
  // them than its path (finding 6149): a caller that reads only the files' paths, as a rule file
  // listing its project does, asks for no view.
  let asked = false
  const ask = (): void => {
    if (asked) return
    asked = true
    for (const path of paths) views.takeKnown(path, content)
    // Asked in batches, so a project of thousands of files is never one answer of hundreds of
    // megabytes held as text and as objects at once. Each file of the list is its `SourceFile` from
    // then on, so a node's `getSourceFile()` hands the list's object.
    for (let at = 0; at < paths.length; at += OUTSIDE_BATCH)
      views.fetchPaths(paths.slice(at, at + OUTSIDE_BATCH), content, refuse)
  }
  for (const path of paths)
    if (views.file(path) === undefined && !listed.has(path))
      listed.set(path, listedFile(path, content, ask, unviewedOf))
  return paths.map(
    (path) => views.file(path)?.node(0) ?? listed.get(path)?.standIn ?? unviewedOf(path),
  )
}

/**
 * The files of a project that holds one the engine builds no view of (`unviewed`), as its rules'
 * functions are handed them: every one ts-morph's own, so none is two objects (bug 1144). Where the
 * project resolves no ts-morph, each answers its path and refuses the rest by name, as its rules are.
 */
function ownTreeFiles(
  paths: readonly string[],
  project: { tsconfig: string } | { tsconfigs: string[] },
  unviewed: Unviewed,
  unviewedOf: (path: string) => object,
): object[] {
  let tsm: ReturnType<typeof tsMorphProjectOf>
  try {
    tsm = ownTreeOf(project)
  } catch (error) {
    if (!(error instanceof ArchConfigError)) throw error
    return paths.map(unviewedOf)
  }
  noteOwnTree(project, unviewed)
  return paths.map((path) => tsm?.getSourceFile(path) ?? unviewedOf(path))
}

/** The ts-morph project eess-ts holds for the project a call names, made now if it has not been. */
function ownTreeOf(
  project: { tsconfig: string } | { tsconfigs: string[] },
): ReturnType<typeof tsMorphProjectOf> {
  return 'tsconfig' in project
    ? tsMorphProjectOf(project.tsconfig)
    : tsMorphWorkspaceOf(project.tsconfigs)
}

/** The first file of a project the engine builds no view of, and why. */
interface Unviewed {
  file: string
  reason: string
}
function unviewedOfAnswer(v: unknown): Unviewed | undefined {
  return isRecord(v) ? { file: String(v['file']), reason: String(v['reason']) } : undefined
}

/** The projects whose author was told their functions run on ts-morph's tree. */
const toldOwnTree = new Set<string>()

/**
 * Tell the author, once a project, which file has the functions of its rules handed ts-morph's own
 * nodes: a ts-morph project is read for them, which a run without the file does not spend.
 */
function noteOwnTree(project: Views['project'], unviewed: Unviewed | undefined): void {
  if (unviewed === undefined || project === undefined || project === null || 'held' in project)
    return
  const named = 'tsconfig' in project ? project.tsconfig : project.tsconfigs.join(', ')
  if (toldOwnTree.has(named)) return
  const { file, reason } = unviewed
  toldOwnTree.add(named)
  writeStderr(
    `[eess] eess builds no view of ${file} (${reason}), so the functions you write yourself over ` +
      `${named} are handed ts-morph's own nodes, from a ts-morph project read for them, which can take ` +
      `some seconds. Nothing need be done for it.\n`,
  )
}

/**
 * A file `getSourceFiles()` hands out before its view is asked (finding 6149): its path is answered
 * as the view would answer it; anything else asks the views of the list's files (`ask`) and is the
 * file's own `SourceFile`, its view where the engine sent one, to the list or to a rule of the same
 * read (`content`), which then hands this object for it; or else ts-morph's (`unviewedOf`).
 */
function listedFile(
  path: string,
  content: string | undefined,
  ask: () => void,
  unviewedOf: (path: string) => object,
): Listed {
  let real: object | undefined
  const sf = (): object => {
    if (real === undefined) ask() // which binds every file of the list, this one among them
    real ??= unviewedOf(path)
    return real
  }
  const standIn: object = new Proxy(
    {},
    {
      get(_, k) {
        if (k === 'getFilePath') return () => path
        if (k === 'getBaseName') return () => basename(path)
        const target = sf()
        const v: unknown = Reflect.get(target, k, target)
        // `bind` is typed `any`; what it makes is a function. A bound class is equal to none (bug 0748).
        const bound: unknown = typeof v === 'function' && k !== 'constructor' ? v.bind(target) : v
        return bound
      },
      has: (_, k) => k in sf(),
      getPrototypeOf: () => protoOf(sf()),
    },
  )
  return {
    standIn,
    standsFor: (root, of) => {
      if (real !== undefined || of !== content) return false
      real = root
      return true
    },
  }
}

/**
 * A file of the project the engine sends no view of (a form its walk does not rebuild, finding
 * 4923): ts-morph's own `SourceFile`, which the caller is handed as stock hands it, from the
 * project's ts-morph project, made only when the caller first reads more of the file than its path
 * (the ts-morph project eess-ts holds for it, as an element of such a file is handed).
 */
function unviewedFile(
  path: string,
  project: { tsconfig: string } | { tsconfigs: string[] },
): object {
  let real: object | undefined
  const sf = (): object => {
    if (real === undefined) {
      const got: unknown = ownTreeOf(project)?.getSourceFile(path)
      if (typeof got !== 'object' || got === null)
        throw new NativeHostError(
          `the engine named ${path}, which the project's ts-morph project does not hold`,
        )
      real = got
    }
    return real
  }
  return new Proxy(
    {},
    {
      get(_, k) {
        if (k === 'getFilePath') return () => path
        if (k === 'getBaseName') return () => basename(path)
        const target = sf()
        const v: unknown = Reflect.get(target, k, target)
        // `bind` is typed `any`; what it makes is a function. A bound class is equal to none (bug 0748).
        const bound: unknown = typeof v === 'function' && k !== 'constructor' ? v.bind(target) : v
        return bound
      },
      has: (_, k) => k in sf(),
      getPrototypeOf: () => protoOf(sf()),
    },
  )
}

/**
 * `{ texts }`: the program's text of each of `paths` the disk does not hold (ts-morph's lib files,
 * which its file system serves from memory at `/node_modules/typescript/lib`; finding 5610), for
 * the engine to build their views from; nothing where the disk holds every one.
 */
function offDisk(
  paths: readonly string[],
  texts: ReadonlyMap<string, string> | undefined,
): { texts?: Record<string, string> } {
  if (texts === undefined) return {}
  const held = paths.flatMap((p): [string, string][] => {
    const text = texts.get(p)
    return text === undefined || existsSync(p) ? [] : [[p, text]]
  })
  return held.length === 0 ? {} : { texts: Object.fromEntries(held) }
}

/** `v`, asking the engine for the views a checker names and for a project's exports and files. */
function asking(v: Views): Views {
  // The views a checker names (a node's declaration read after `subjects()`, finding 4674; inside
  // a call back, on a handle of their own, finding 5152): asked of the engine at once.
  // A file the read of the call's project holds is its read's view (spike 0726).
  v.fetch = (paths, texts) => {
    const p = v.project
    const answer = nativeAskRead(DIALECT, "a file's view", {
      op: 'rule',
      id: '(view)',
      plan: {},
      fileViews: paths,
      ...(p === undefined || p === null || 'held' in p ? {} : { project: p }),
      ...offDisk(paths, texts),
    })
    const refused = answer['refused']
    return {
      files: filesOf(answer['files']),
      content: contentOf(answer['content']),
      ...(typeof refused === 'string' ? { refused } : {}),
    }
  }
  // A file's exported declarations and a project's files, as the engine reads them (finding 5160).
  v.native = {
    exports: (path, project, refuse) => {
      const answer = nativeAskRead(DIALECT, "a file's exports", {
        op: 'rule',
        id: '(view)',
        plan: {},
        exportedDeclarations: { file: path, project },
      })
      if (typeof answer['refused'] === 'string') return refuse(answer['refused'])
      const text = (x: unknown): string =>
        typeof x === 'string'
          ? x
          : refuse('the engine answered an export with no name, file or kind')
      const at = (x: unknown): number =>
        typeof x === 'number' ? x : refuse('the engine answered an export with no span')
      const exports = list(answer['exports']).map(
        (e): [string, [string, string, number, number][]] => {
          const [name, ds] = list(e)
          return [
            text(name),
            list(ds).map((d): [string, string, number, number] => {
              const [file, kind, start, end] = list(d)
              return [text(file), text(kind), at(start), at(end)]
            }),
          ]
        },
      )
      return { exports, content: contentOf(answer['content']) }
    },
    files: (project, refuse) => {
      const answer = nativeAskRead(DIALECT, "a project's files", {
        op: 'rule',
        id: '(view)',
        plan: {},
        projectFiles: project,
      })
      if (typeof answer['refused'] === 'string') return refuse(answer['refused'])
      const paths = list(answer['paths']).map((p) =>
        typeof p === 'string' ? p : refuse('the engine answered a file with no path'),
      )
      return {
        paths,
        content: contentOf(answer['content']),
        unviewed: unviewedOfAnswer(answer['unviewed']),
      }
    },
  }
  return v
}

/**
 * The engine's call back: the adopter's own condition, run on views of the elements the engine
 * selected. Its answer is the violations it returns; a refusal of the view (thrown, or thrown and
 * caught) declines the rule by its text; any other throw is the function's.
 */
function answerHost(
  call: Record<string, unknown>,
  hosts: object[],
  views: Views,
): Record<string, unknown> {
  const files = filesOf(call['files'])
  views.project = projectDataOf(call['project'])
  heldAsOf(views, call)
  for (const data of files) views.add(data)
  views.wanted.clear()
  views.calling = true
  const outer = owning
  const own: Owning = {
    fresh: new Set(files.map((f) => f.path)),
    unbuilt: new Set(strs(call['unbuilt'])),
    wanted: new Set(),
  }
  owning = own
  let answered: Record<string, unknown>
  try {
    answered = whileAnswering(views.project, () => answerCall(call, hosts, views), views)
  } finally {
    views.calling = false
    owning = outer
  }
  // A checker named a node in a file this handle holds no view of, or a module handed as the
  // caller's own source file lies in no file its project holds: the engine sends the views and
  // asks again, whatever the function made of the throw.
  if (views.wanted.size > 0 || own.wanted.size > 0) {
    const named = [...views.wanted.keys()]
    const wants = [...new Set([...named, ...own.wanted])]
    const texts = offDisk(named, views.wanted)
    views.wanted.clear()
    if (named.length > 0 && nativeEnvironmentVariable('EESS_VIEW_CHECKER_LOG') !== undefined)
      writeStderr(
        `[eess-view] the checker named ${String(named.length)} file(s) not sent: asked again with ${named.join(', ')}\n`,
      )
    return { wants, ...texts }
  }
  return answered
}

function answerCall(
  call: Record<string, unknown>,
  hosts: object[],
  views: Views,
): Record<string, unknown> {
  if (call['call'] === 'typeReads') return typeReads(call, views) // the type reads the engine judges with (native-types.ts)
  const fn: object | undefined = hosts[Number(call['fn'])]
  const keyFn = typeof fn === 'function' ? fn : undefined
  const asked =
    call['call'] === 'key' || call['call'] === 'pairs'
      ? keyFn
      : call['call'] === 'test'
        ? member(fn, 'test')
        : call['call'] === 'matches'
          ? member(fn, 'matches')
          : call['call'] === 'trivia'
            ? member(fn, 'matchedTriviaPositions')
            : call['call'] === 'evaluate'
              ? member(fn, 'evaluate')
              : undefined
  if (fn === undefined || typeof asked !== 'function') {
    return { threw: 'the engine asked for a function this rule does not hold' }
  }
  const before = refusals
  let handing = false
  try {
    const own = call['own']
    const elements = isRecord(own)
      ? ownElementsOf(views, own)
      : list(call['elements']).map((e) => elementOf(views, handed(e)))
    handedNow.push(elements)
    handing = true
    noteOwnTree(views.project, unviewedOfAnswer(call['unviewed']))
    const answer = calledOn(call, fn, elements)
    // A refusal the function caught: its answer is not taken.
    if (refusals === before || 'threw' in answer) return answer
    return {
      declined:
        'the function caught a refusal of the native view (EessViewError), so its answer is not taken',
    }
  } catch (error) {
    if (error instanceof EessViewError) return { declined: `${error.name}: ${error.message}` }
    // The view of a file the checker named is asked of the engine (`answerHost`).
    if (error instanceof ViewWanted) return {}
    if (refusals !== before)
      return {
        declined: `the function threw after a refusal of the native view (EessViewError): ${messageOf(error)}`,
      }
    throw error
  } finally {
    if (handing) handedNow.pop()
  }
}

/** The caller's function `fn` called on `elements` as the engine's `call` asks: its results or its findings. */
function calledOn(
  call: Record<string, unknown>,
  fn: object,
  elements: unknown[],
): Record<string, unknown> {
  if (call['call'] === 'key') {
    // `toKeyArray(keyFn(subject))`: a key, or a list of keys.
    return { results: elements.map((e) => callFn(fn, e)) }
  }
  if (call['call'] === 'pairs') {
    // A crossLayer `mapping(fn)`: each pair (left, right) as `computePairs` asks it, read by its
    // truthiness in the kernel's text (`matchedRead`, finding 5977).
    if (!isPairFunction(fn))
      return { threw: 'the engine asked for a function this rule does not hold' }
    const mapped = matchedRead(fn)
    return {
      results: Array.from({ length: elements.length / 2 }, (_, k) =>
        mapped(elements[2 * k], elements[2 * k + 1]),
      ),
    }
  }
  if (call['call'] === 'trivia') {
    // A trivia matcher's `matchedTriviaPositions(node)`: the comments it matches, by position.
    return {
      results: elements.map((e) =>
        list(callMethod(fn, 'matchedTriviaPositions', e)).map((p) => Number(p)),
      ),
    }
  }
  if (call['call'] === 'test' || call['call'] === 'matches') {
    // eess-ts keeps a node its matcher's `matches` answers truthy for. A predicate is asked as
    // the context that reads it asks it (`judged`, findings 5712, 5713, 5714).
    // A matcher's `matches` is read by its truthiness in the kernel's text (finding 5977).
    const reader =
      call['call'] !== 'test' || !isAsked(fn) ? matchesRead(fn) : judged(fn, call['read'])
    return { results: elements.map((e) => reader(e)) }
  }
  const c = rec(call['context'])
  const context = {
    rule: c['rule'],
    because: c['because'],
    ruleId: c['ruleId'],
    suggestion: c['suggestion'],
    docs: c['docs'],
  }
  if (Array.isArray(call['pairs'])) {
    // A crossLayer pair condition: its pairs and the rule's layers, as `PairFinalBuilder` hands them.
    const layers = recs(call['layers']).map((l) => ({
      name: l['name'],
      pattern: l['pattern'],
      files: nums(l['files']).map((i) => elements[i]),
    }))
    const pairs = call['pairs'].map((p: unknown) => {
      const [l, r, leftLayer, rightLayer] = list(p)
      return { left: elements[Number(l)], leftLayer, right: elements[Number(r)], rightLayer }
    })
    return { violations: callMethod(fn, 'evaluate', pairs, { ...context, layers }) }
  }
  return { violations: callMethod(fn, 'evaluate', elements, context) }
}

/**
 * A hand-written predicate's answer for each element as the context that reads it asks it (the
 * kernel's `predicateJudged`, findings 5712, 5713, 5714, 5738), each cause's member named by the
 * door (`taggedMember`, finding 5711).
 */
export function judged(
  predicate: NativeAskedPredicate,
  read: unknown,
): (element: unknown) => boolean | unknown[] {
  return nativePredicateJudged(predicate, read, taggedMember)
}

/**
 * A cause's member as the engine reads it: each value JSON cannot hold as its own tag, and one that
 * is not a primitive (an object, a function, a symbol) as stock's readers write it (`{ $member }`:
 * the door names it as its template literal does, finding 5737).
 */
function taggedMember(v: unknown): unknown {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'number' && !Number.isFinite(v)) return { $number: String(v) }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if ((typeof v === 'object' && v !== null) || typeof v === 'function' || typeof v === 'symbol')
    return { $member: nativeMemberWritten(v) }
  return v
}

/**
 * The elements each call back being answered now handed the caller's function, innermost last: a
 * token that function asks of one of them is asked of all of them at once (`core/recorded.ts`'
 * `testedEach`, finding 5647).
 */
const handedNow: (readonly unknown[])[] = []

/** The elements the innermost call back being answered now handed the caller's function. */
export function handedElements(): readonly unknown[] | undefined {
  return handedNow[handedNow.length - 1]
}

// ─── select() of a calls() builder, answered by the engine (finding 4641) ────

/** What the denominator counts a native `select()` under: a selection, not a rule run. */
const SELECT_TALLY = 'eess-ts select()'

/**
 * `.select({ label, identify })` of an eess-ts builder: the elements its selector keeps, each
 * eess-ts's own element over the engine's view of its node (as `subjects()`), and `sourceEmpty` as
 * eess-ts's `loadedNothing`; the `Selection` as `selectMatching` makes it, with the caller's own
 * `label` and `identify` (finding 4641 for `calls()`; `modules()`, `classes()` and `jsxElements()`
 * in this round; `functions()`, finding 5503). No JavaScript engine answers it: a select the engine
 * does not answer, or a builder with no plan, fails by the reason.
 */
export function nativeSelect<T>(
  builder: object,
  opts: { label: string; identify: (element: T) => ElementInfo },
): Selection<T> {
  nativeHeadRecorded(builder)
  return selectedNatively(builder, opts)
}

function selectedNatively<T>(
  builder: object,
  opts: { label: string; identify: (element: T) => ElementInfo },
): Selection<T> {
  const subject = 'select()'
  const outside =
    unplannedWhy(builder)?.outside === true
      ? nativeStranger()?.selected(builder, 'select')
      : undefined
  if (outside !== undefined)
    return {
      elements: standIns<T>(outside.elements),
      label: opts.label,
      identify: opts.identify,
      ...(outside.sourceEmpty ? { sourceEmpty: true as const } : {}),
    } // a builder class written outside eess-ts (native-stranger.ts)
  const { plan, hosts } = selectionPlan(builder, SELECT_TALLY, subject)
  const views = viewsOf(nativeHandle())
  // Always a host, as `subjects()`: a `functions()` selection is read with the engine's stand-in condition (finding 5503).
  const host = hostFor(plan, hosts, views, true)
  const line = nativeAskTs(subject, { op: 'rule', id: subject, plan, select: true }, host, builder)
  throwRefused(line)
  const selected = line['select']
  if (line['judged'] !== true || !isRecord(selected)) {
    return nativeDecline(SELECT_TALLY, subject, 'rule-kind-not-ported', String(line['reason']))
  }
  const held = heldIdOf(plan)
  // The plan's project built by hand in hand while its elements are found (finding 6028).
  const elements = withHeld(handsOf(heldRefs(plan)), () => {
    // The project a node's `getProject()` names: the one the engine read the selection from, named
    // before its views are held, so each is shared with that project's checker alone (finding 6022).
    views.project = held === undefined ? projectDataOf(line['project']) : { held }
    heldAsOf(views, line)
    for (const data of filesOf(line['files'])) views.add(data)
    return standIns<T>(list(selected['elements']).map((e) => elementOf(views, handed(e))))
  })
  nativeJudged(SELECT_TALLY)
  return {
    elements,
    label: opts.label,
    identify: opts.identify,
    ...(selected['sourceEmpty'] === true ? { sourceEmpty: true as const } : {}),
  }
}

// ─── A preset's rules, each with its chain from the engine's expansion (finding 4642) ───

/** One element of a preset's expansion: a rule as its plan, or a configuration finding it made. */
interface Expanded {
  chain?: { name: string; from?: string; args?: unknown[] }[]
  configuration?: { violations: Record<string, unknown>[]; examined: number | null }
}
/** A step of an expansion's chain, read. */
function chainOf(v: unknown): NonNullable<Expanded['chain']> {
  return recs(v).map((s) => ({
    name: String(s['name']),
    ...(typeof s['from'] === 'string' ? { from: s['from'] } : {}),
    ...(Array.isArray(s['args']) ? { args: list(s['args']) } : {}),
  }))
}

/** One element of an expansion, read: a rule's chain, or a configuration finding's violations. */
function expandedOf(e: Record<string, unknown>): Expanded {
  const configuration = isRecord(e['configuration']) ? e['configuration'] : undefined
  return {
    ...(Array.isArray(e['chain']) ? { chain: chainOf(e['chain']) } : {}),
    ...(configuration === undefined
      ? {}
      : {
          configuration: {
            violations: recs(configuration['violations']),
            examined: num(configuration['examined']) ?? null,
          },
        }),
  }
}

/** What the engine built from a preset's call, in the order eess-ts hands its builders to `deliver`. */
interface NativeExpansion {
  preset: string
  built: Expanded[]
}

/**
 * `recommended(p, options)` or `agentGuardrails(p, options)` as called (`args`): what the engine's
 * expansion builds from it (`presets.rs`, finding 3700), each rule as its plan. Asked after the
 * preset's own first refusals, so stock's throws stay stock's; `nativePresetHanded` then gives each
 * builder eess-ts's own preset made its chain. `undefined` for a call that is not data (its rules
 * are then declined where they are judged), and in the survey when the engine declined.
 */
function nativePresetExpanded(preset: string, args: unknown[]): NativeExpansion | undefined {
  return expanded(preset, args)
}

function expanded(preset: string, args: unknown[]): NativeExpansion | undefined {
  const subject = `${preset}()`
  const plan = plans.get(args) ?? expansionPlan(preset, args)
  if (plan === undefined) return undefined
  const line = nativeAskTs(subject, { op: 'expand', expand: plan })
  if (line['expanded'] !== true || !Array.isArray(line['built'])) {
    return nativeDecline(DIALECT, subject, 'rule-kind-not-ported', String(line['reason']))
  }
  return { preset, built: recs(line['built']).map(expandedOf) }
}

/**
 * The plan of each preset call that handed its builders back unrun (`report: 'builders'`), made
 * when it returned: its expansion, asked later, is of the call as it was made, not of the options
 * as the caller may have changed them since (finding 6019).
 */
const plans = new WeakMap<unknown[], { chain: unknown[] }>()

/**
 * The plan of a preset's call (`args`), asking nothing. A call that is not data (a project built by
 * hand, an option holding a function) has none: its rules keep none either, and each is declined
 * where it is judged, by that; the preset's other answers (its builders' ids, its configuration
 * findings) are not rules, and stand.
 */
function expansionPlan(preset: string, args: unknown[]): { chain: unknown[] } | undefined {
  const hosts: object[] = []
  const steps: NativeStep[] = [{ name: preset, from: '@nielspeter/eess-ts/presets', args }]
  const ctx = planContext(steps, hosts)
  const plan = { chain: nativeChainToPlan(steps, ctx) }
  if (ctx.unrecorded.length > 0 || ctx.opaque.length > 0 || hosts.length > 0) return undefined
  return plan
}

/**
 * A plan's value as the recorder holds a value it recorded: a chain an object made by the steps,
 * each nested chain one level deeper (`toPlan` reads it back as the same plan).
 */
function recipeOf(v: unknown): unknown {
  if (Array.isArray(v)) return v.map(recipeOf)
  if (v === null || typeof v !== 'object') return v
  const o = rec(v)
  if (Array.isArray(o['chain']) && Object.keys(o).length === 1) {
    const made = {}
    nativeRecipes.set(made, stepsOf(chainOf(o['chain'])))
    return made
  }
  return Object.fromEntries(Object.entries(o).map(([k, x]) => [k, recipeOf(x)]))
}
function stepsOf(chain: NonNullable<Expanded['chain']>): NativeStep[] {
  return chain.map((s) => ({
    name: s.name,
    ...(s.from !== undefined ? { from: s.from } : {}),
    args: (s.args ?? []).map(recipeOf),
  }))
}

/** The id a rule's plan gives it (its `.rule({ id })` step). */
function planId(chain: NonNullable<Expanded['chain']>): unknown {
  const rule = [...chain].reverse().find((s) => s.name === 'rule')
  return member(rule?.args?.[0], 'id')
}

/**
 * The builders eess-ts's own preset handed its caller unrun (`report: 'builders'`), each rule given
 * the chain the engine's expansion built for it, so whoever runs one has it judged natively; a
 * configuration finding the preset made reads its text from the same expansion (finding 6013). The
 * expansion is of the call as it was made (its plan, made now: finding 6019) and is asked the first time
 * one of their plans is read, not now (finding 4930): a run that only describes them (`eess-ts
 * explain`) asks the engine nothing. Each rule's id is read now, as it was handed, and an expansion
 * that does not build the same list, rule for rule and id for id, declines the call by that, at that
 * first read. A call that is not data keeps its rules as eess-ts's own calls made them.
 */
function nativePresetHanded(preset: string, args: unknown[], builders: readonly unknown[]): void {
  const plan = expansionPlan(preset, args)
  if (plan === undefined) return
  plans.set(args, plan)
  const subject = `${preset}()`
  const differs = (why: string): never =>
    nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `the engine's expansion of ${subject} is not what eess-ts built: ${why}`,
    )
  const rules: { builder: object; at: number; id: unknown }[] = []
  builders.forEach((b, at) => {
    if (b !== null && typeof b === 'object' && Object.getPrototypeOf(b) !== Object.prototype) {
      rules.push({ builder: b, at, id: member(callMethod(b, 'describeRule'), 'id') })
      // its methods record their steps where they are defined (finding 4281)
    }
  })
  nativeDeferRecipes(
    rules.map((r) => r.builder),
    () => {
      const x = expansionOf(preset, args).x
      if (x === undefined) return []
      if (x.built.length !== builders.length)
        differs(`${String(x.built.length)} rules and findings against ${String(builders.length)}`)
      const ids = new Map(rules.map((r) => [r.at, r.id]))
      const steps: NativeStep[][] = []
      builders.forEach((_, i) => {
        const made = x.built[i]
        const rule = ids.has(i)
        if (made?.chain !== undefined && rule) {
          const id = ids.get(i)
          if (id !== planId(made.chain))
            differs(
              `rule ${String(i)} is ${String(id)} here and ${String(planId(made.chain))} in the engine's`,
            )
          steps.push(stepsOf(made.chain))
        } else if (made?.configuration === undefined || rule)
          differs(
            `element ${String(i)} is ${rule ? 'a rule' : 'a configuration finding'} here and not in the engine's`,
          )
      })
      return steps
    },
  )
}

/** Each preset call's expansion, by the arguments it was called with (one array per call), and its next rule. */
const expansions = new WeakMap<unknown[], { x: NativeExpansion | undefined; next: number }>()
function expansionOf(
  preset: string,
  args: unknown[],
): { x: NativeExpansion | undefined; next: number } {
  let e = expansions.get(args)
  if (e === undefined) {
    e = { x: nativePresetExpanded(preset, args), next: 0 }
    expansions.set(args, e)
  }
  return e
}

/**
 * eess-ts's preset `preset`, its rules expanded by the engine (the kernel's preset hook, finding
 * 4749): the preset's own function runs as eess-ts wrote it, so its refusals come first, as stock's;
 * the expansion is asked when the preset first hands a builder a receipt (`deliver` running its
 * rules) or returns. Each builder it runs is given the chain of the expansion's next rule (its id
 * checked), and the builders it returns (`report: 'builders'`) theirs (`nativePresetHanded`), asked
 * when one of their plans is first read (finding 4930).
 */
export function nativePresetRules(preset: string): NativePresetRules {
  const subject = `${preset}()`
  const differs = (why: string): never =>
    nativeDecline(
      DIALECT,
      subject,
      'rule-kind-not-ported',
      `the engine's expansion of ${subject} is not what eess-ts built: ${why}`,
    )
  const rulesOf = (x: NativeExpansion): NonNullable<Expanded['chain']>[] =>
    x.built.flatMap((m) => (m.chain === undefined ? [] : [m.chain]))
  return {
    built(args, builder) {
      const e = expansionOf(preset, args)
      if (e.x === undefined) return
      const chain = rulesOf(e.x)[e.next]
      const id = member(callMethod(builder, 'describeRule'), 'id')
      if (chain === undefined)
        return differs(`rule ${String(e.next)} (${String(id)}) is not in the engine's`)
      if (id !== planId(chain))
        differs(
          `rule ${String(e.next)} is ${String(id)} here and ${String(planId(chain))} in the engine's`,
        )
      e.next++
      nativeRecipes.set(builder, stepsOf(chain))
      // its methods record their steps where they are defined (finding 4281)
    },
    returned(args, result) {
      // `report: 'builders'`: the list it hands its caller, each element a rule or a configuration
      // finding (`violations()`), none run yet; otherwise its receipt, after it ran every rule.
      const handed =
        (expansions.get(args)?.next ?? 0) === 0 &&
        Array.isArray(result) &&
        result.length > 0 &&
        result.every((b) => typeof member(b, 'violations') === 'function')
      if (handed) {
        nativePresetHanded(preset, args, result)
        return
      }
      const e = expansionOf(preset, args)
      if (e.x !== undefined && e.next !== rulesOf(e.x).length)
        differs(`${String(rulesOf(e.x).length)} rules against ${String(e.next)} run`)
    },
    configurations(args) {
      const x = expansionOf(preset, args).x
      if (x === undefined) return undefined
      return x.built.flatMap((m) => {
        const c = m.configuration
        if (c === undefined) return []
        const kind = c.violations.map((v) => String(v['ruleId'] ?? v['rule'])).join('\n')
        return [{ kind, violations: c.violations, examined: c.examined ?? 0 }]
      })
    },
    declined(_args, reason, why) {
      return reason === 'rule-kind-not-ported'
        ? differs(why)
        : nativeDecline(DIALECT, subject, reason, why)
    },
  }
}

/**
 * ADR-021: the engine refused a subject a predicate written by hand could not judge, through
 * eess-ts's door (`undecided-door.ts`): the `ArchConfigError` eess-ts's `matchingElements` throws.
 */
function throwRefused(line: unknown): void {
  if (line === null || typeof line !== 'object') return
  // What the door throws writing its first cause (`${first.element}`, finding 5737; reading a cause
  // that is `null`, finding 5711): thrown as JavaScript throws it there.
  const thrown: unknown = Reflect.get(line, 'thrown')
  if (typeof thrown === 'object' && thrown !== null) throw thrownOf(thrown)
  if (!('configError' in line)) return
  const refused: unknown = line.configError
  if (
    refused === null ||
    typeof refused !== 'object' ||
    !('subject' in refused) ||
    !('message' in refused)
  )
    return
  const { subject, message } = refused
  if (typeof subject === 'string' && typeof message === 'string')
    throw new ArchConfigError(subject, message)
}

/**
 * A method of eess-ts's builders whose answer is data, which a subclass written outside eess-ts may
 * override (`InconsistentSiblingsBuilder.inertEmitEnabled()`, protected for such a subclass): the
 * builder keeps its base's plan, and the plan carries the answer (`inertEmit`), asked of the
 * builder as eess-ts asks it (finding 4674).
 */
const DATA_HOOKS = new Set(['inertEmitEnabled'])

/** The answers of the data hooks a subclass of an eess-ts builder overrides, as plan fields. */
function dataHooksOf(builder: object): { inertEmit?: boolean } {
  let proto: unknown = Object.getPrototypeOf(builder)
  while (
    proto !== null &&
    typeof proto === 'object' &&
    !ownClasses.has(Reflect.get(proto, 'constructor'))
  ) {
    if (Object.getOwnPropertyNames(proto).includes('inertEmitEnabled')) {
      const hook: unknown = Reflect.get(builder, 'inertEmitEnabled')
      return typeof hook === 'function'
        ? { inertEmit: Reflect.apply(hook, builder, []) === true }
        : {}
    }
    proto = Object.getPrototypeOf(proto)
  }
  return {}
}

/**
 * `examinedUnits()` of an eess-ts builder class, answered by the engine (finding 4675): its own
 * class's own method is never called. Not configurable, so the seam neither wraps nor counts it.
 */
export function nativeTsExaminedRoute(cls: { prototype: object }): void {
  const own: unknown = Reflect.get(cls.prototype, 'examinedUnits')
  if (typeof own !== 'function') return
  Object.defineProperty(cls.prototype, 'examinedUnits', {
    value: function examinedUnits(this: object): number {
      return nativeTsExamined(this)
    },
    configurable: false,
    writable: false,
    enumerable: false,
  })
}

/** What the denominator counts a native `inertAdvice()` under. */
const INERT_ADVICE_TALLY = 'eess-ts inertAdvice()'

/**
 * `inertAdvice()` of an inconsistent-siblings detector, answered by the engine (finding 4675):
 * the same derivation its inert finding is made from (`smells.rs`' `inert_advice`).
 */
export function nativeTsInertAdviceRoute(cls: { prototype: object }): void {
  const own: unknown = Reflect.get(cls.prototype, 'inertAdvice')
  if (typeof own !== 'function') return
  Object.defineProperty(cls.prototype, 'inertAdvice', {
    value: function inertAdvice(this: object): string {
      nativeHeadRecorded(this)
      const subject = 'inertAdvice()'
      const { plan: selection, hosts } = selectionPlan(this, INERT_ADVICE_TALLY, subject)
      const plan = { ...selection, ...dataHooksOf(this) }
      const line = nativeAskTs(
        subject,
        { op: 'rule', id: subject, plan, inertAdvice: true },
        hostFor(plan, hosts, viewsOf(nativeHandle())),
        this,
      )
      const advice = line['inertAdvice']
      if (line['judged'] !== true || typeof advice !== 'string') {
        return nativeDecline(
          INERT_ADVICE_TALLY,
          subject,
          'rule-kind-not-ported',
          String(line['reason']),
        )
      }
      nativeJudged(INERT_ADVICE_TALLY)
      return advice
    },
    configurable: false,
    writable: false,
    enumerable: false,
  })
}

/**
 * `resolvers(p, glob)`'s files, which eess-ts filters from `p.getSourceFiles()` as it is called:
 * the engine selects a resolver rule's files itself, so the filter runs only where eess-ts's own
 * JavaScript reads them, counted as JavaScript work (finding 4675).
 */
export function nativeResolverFiles<T>(filter: () => T[]): T[] {
  let files: T[] | undefined
  const read = (): T[] => {
    if (files === undefined) {
      nativeJavaScript('resolvers() file filter')
      files = filter()
    }
    return files
  }
  return new Proxy<T[]>([], {
    get: (_, key): unknown => Reflect.get(read(), key),
    has: (_, key) => Reflect.has(read(), key),
    ownKeys: () => Reflect.ownKeys(read()),
    getOwnPropertyDescriptor: (_, key) => Reflect.getOwnPropertyDescriptor(read(), key),
  })
}

/** What the denominator counts a native `zeroSubjectsAdvice()` under. */
const ZERO_SUBJECTS_TALLY = 'eess-ts zeroSubjectsAdvice()'

/**
 * `zeroSubjectsAdvice()` of an eess-ts builder class, answered by the engine (finding 4675): the
 * check gate's own words for a rule that examined nothing, the count of loaded files the engine's,
 * where eess-ts's `zeroSubjectsAdviceOf` counts `project.getSourceFiles()`. Its own method answers
 * only in the survey. Of a builder class written outside eess-ts, both base methods (`super.…` of
 * its override, or the method it does not override) are the engine's over its own methods, called
 * back (`native-stranger.ts`, finding 5324).
 */
export function nativeTsZeroSubjectsRoute(cls: { prototype: object }): void {
  const own: unknown = Reflect.get(cls.prototype, 'zeroSubjectsAdvice')
  if (typeof own !== 'function') return
  const ownViolation: unknown = Reflect.get(cls.prototype, 'zeroSubjectsViolation')
  if (typeof ownViolation === 'function') {
    Object.defineProperty(cls.prototype, 'zeroSubjectsViolation', {
      value: function zeroSubjectsViolation(this: object, project: unknown): unknown {
        if (unplannedWhy(this)?.outside === true) {
          const base = nativeStranger()?.base(this, 'zeroSubjectsViolation', project)
          if (base !== undefined) return base
        }
        return Reflect.apply(ownViolation, this, [project])
      },
      configurable: false,
      writable: false,
      enumerable: false,
    })
  }
  Object.defineProperty(cls.prototype, 'zeroSubjectsAdvice', {
    value: function zeroSubjectsAdvice(this: object): string {
      if (unplannedWhy(this)?.outside === true) {
        const base = nativeStranger()?.base(this, 'zeroSubjectsAdvice')
        if (typeof base === 'string') return base
      }
      nativeHeadRecorded(this)
      const subject = 'zeroSubjectsAdvice()'
      const { plan, hosts } = selectionPlan(this, ZERO_SUBJECTS_TALLY, subject)
      const host = hostFor(plan, hosts, viewsOf(nativeHandle()), true)
      const line = nativeAskTs(
        subject,
        { op: 'rule', id: subject, plan, zeroSubjectsAdvice: true },
        host,
        this,
        true,
      ) // eess-ts's `zeroSubjectsAdviceOf` counts the live project's files
      throwRefused(line)
      const advice = line['zeroSubjectsAdvice']
      if (line['judged'] !== true || typeof advice !== 'string') {
        return nativeDecline(
          ZERO_SUBJECTS_TALLY,
          subject,
          'rule-kind-not-ported',
          String(line['reason']),
        )
      }
      nativeJudged(ZERO_SUBJECTS_TALLY)
      return advice
    },
    configurable: false,
    writable: false,
    enumerable: false,
  })
}

/**
 * The plan of a project a rule is read against (`diagnose()`'s `rule.getProject?.() ?? project`),
 * as a rule's project argument is planned: a recorded `project()` or `workspace()` call, a
 * stand-in's, or a project built by hand as its texts; `undefined` for one with no plan.
 */
export function nativeProjectPlan(project: object): unknown {
  const ctx = planContext([], [])
  const chain = nativeChainToPlan([nativeTsStep('diagnose', [project])], ctx)
  if (ctx.opaque.length > 0 || ctx.unrecorded.length > 0) return undefined
  const first: unknown = list(chain)[0]
  return list(rec(first)['args'])[0]
}

/** What the denominator counts a native fact of a builder (`describeRule()`, `globs()`, …) under. */
const FACTS_TALLY = 'eess-ts facts'

/** What a builder says of itself that the engine reads off its plan (finding 5203). */
const NATIVE_FACTS = [
  'describeRule',
  'globs',
  'assertsSomething',
  'assertionAdvice',
  'assertsCardinality',
  'declaresEmpty',
] as const

/**
 * The facts eess-ts reads off the builder alone, never collecting its elements (the engine answers
 * them off the plan, finding 6021): asked of the project as it is now, so no population of a
 * project built by hand is frozen by them, and a later rule collects it as eess-ts's element cache
 * does, at its first collection (finding 6039).
 */
const PLAN_FACTS: ReadonlySet<string> = new Set([
  'describeRule',
  'globs',
  'assertsCardinality',
  'declaresEmpty',
])

/** A `describeRule()` the engine answers, its absent fields left out as eess-ts leaves them. */
function described(v: unknown): unknown {
  const r = rec(v)
  if (r === undefined) return v
  return Object.fromEntries(Object.entries(r).filter(([, x]) => x !== null && x !== undefined))
}

/** What eess-ts's own `RuleBuilder` or `TerminalBuilder` says of a rule as declared: the engine's (`native-stranger.ts`). */
function outsideFact(
  builder: object,
  name: string,
  base: 'RuleBuilder' | 'TerminalBuilder',
): unknown {
  const stranger = nativeStranger()
  if (stranger === undefined)
    return nativeDecline(
      FACTS_TALLY,
      `${name}()`,
      'rule-kind-not-ported',
      'native-stranger.ts, which answers it, is not loaded',
    )
  return stranger.fact(builder, name, base === 'RuleBuilder')
}

/**
 * Each of {@link NATIVE_FACTS} that `cls` declares itself, answered by the engine from the builder's
 * plan: refused by name where the engine reads no answer. Of a builder with no plan (a class written
 * outside eess-ts, finding 4633, or one that changes an eess-ts builder), `base` (`RuleBuilder`'s and
 * `TerminalBuilder`'s own declarations, which such a class extends) answers what the rule as declared
 * says of itself, the engine's over its declaration (`outside.rs`, finding 5956's step 8), as it
 * answers an object that is no builder (a `DiagnosableRule` the caller wrote, handed to
 * `TerminalBuilder.prototype.assertionAdvice.call(rule)` by `diagnose()`, finding 5252); each other
 * class's own declines by name (`notPlanned`, finding 5956).
 */
export function nativeTsFactsRoute(
  cls: { prototype: object },
  base?: 'RuleBuilder' | 'TerminalBuilder',
): void {
  for (const name of NATIVE_FACTS) {
    if (!Object.prototype.hasOwnProperty.call(cls.prototype, name)) continue
    const own: unknown = Reflect.get(cls.prototype, name)
    Object.defineProperty(cls.prototype, name, {
      value: function fact(this: object, ...args: unknown[]): unknown {
        if (base !== undefined && (unplannedWhy(this) !== undefined || !isBuilder(this)))
          return outsideFact(this, name, base)
        if (unplannedWhy(this) !== undefined && typeof own === 'function')
          return Reflect.apply(own, this, args)
        if (!isBuilder(this) && typeof own === 'function') return Reflect.apply(own, this, args)
        nativeHeadRecorded(this)
        const subject = `${name}()`
        const { plan, hosts } = selectionPlan(this, FACTS_TALLY, subject)
        // A selection that reads a type has its type reads answered by the host's checker first
        // (finding 5252), as in a run.
        const host = hostFor(plan, hosts, viewsOf(nativeHandle()))
        const line = nativeAskTs(
          subject,
          { op: 'rule', id: subject, plan, facts: [name] },
          host,
          this,
          PLAN_FACTS.has(name),
        )
        const answer = rec(rec(line['facts'])?.[name])
        if (line['judged'] !== true || answer === undefined) {
          return nativeDecline(FACTS_TALLY, subject, 'rule-kind-not-ported', String(line['reason']))
        }
        if (typeof answer['refused'] === 'string')
          return nativeDecline(FACTS_TALLY, subject, 'rule-kind-not-ported', answer['refused'])
        nativeJudged(FACTS_TALLY)
        return name === 'describeRule' ? described(answer['value']) : answer['value']
      },
      configurable: false,
      writable: false,
      enumerable: false,
    })
  }
}

/**
 * `RuleBuilder`'s own `collectViolations()`, `buildConditionContext()` and `filterElements()`, which
 * a builder class written outside eess-ts calls through `super` or as its own (finding 5956's step
 * 8): its pipeline and its sentence are the engine's (`outside.rs`), every other method the class's
 * own, called back; its elements are `subjects()`'. Of a builder the engine has a plan of, the first
 * two decline by name: the engine judges its terminal whole, and eess-ts answers them nowhere else.
 */
export function nativeTsOutsideRoute(cls: { prototype: object }): void {
  const route = (name: string, value: (this: object) => unknown): void => {
    Object.defineProperty(cls.prototype, name, {
      value,
      configurable: false,
      writable: false,
      enumerable: false,
    })
  }
  const unplanned = (builder: object, method: string): void => {
    if (unplannedWhy(builder) === undefined && isBuilder(builder))
      nativeDecline(
        DIALECT,
        `${method}()`,
        'rule-kind-not-ported',
        `${method}() of an eess-ts builder the engine has a plan of: the engine judges its terminal whole, and eess-ts answers it nowhere else (ADR-025 clause 5)`,
      )
  }
  route('collectViolations', function collectViolations(this: object): unknown {
    unplanned(this, 'collectViolations')
    return (
      nativeStranger()?.base(this, 'collectViolations') ??
      nativeDecline(
        DIALECT,
        'collectViolations()',
        'rule-kind-not-ported',
        "a collectViolations() of a builder that does not extend eess-ts's RuleBuilder",
      )
    )
  })
  route('buildConditionContext', function buildConditionContext(this: object): unknown {
    unplanned(this, 'buildConditionContext')
    return outsideFact(this, 'buildConditionContext', 'RuleBuilder')
  })
  route('filterElements', function filterElements(this: object): unknown {
    nativeHeadRecorded(this)
    // Of a class written outside eess-ts, eess-ts's own partition: never the class's override,
    // which reaches this through `super` (finding 6001).
    const outside =
      unplannedWhy(this)?.outside === true
        ? nativeStranger()?.selected(this, 'filterElements')
        : undefined
    return [...(outside?.elements ?? nativeSubjects(this))]
  })
}

/** Whether `v` is a function, as a crossLayer `mapping(fn)` is called with a pair. */
function isPairFunction(v: unknown): v is (left: never, right: never) => unknown {
  return typeof v === 'function'
}

/**
 * A matcher's `matches(node)` read by its truthiness in the kernel's text (`predicateRead`'s `two`
 * door, finding 5977), as eess-ts keeps a node its matcher answers truthy for: the door calls the
 * `test` of a stand-in held for the matcher, which calls the matcher's own `matches` as its method.
 */
function matchesRead(matcher: object): (node: unknown) => unknown {
  let held = matchesTests.get(matcher)
  if (held === undefined) {
    held = { test: (node: unknown): unknown => callMethod(matcher, 'matches', node) }
    matchesTests.set(matcher, held)
  }
  const run = predicateRead(held, 'two')
  if (run === undefined)
    throw new NativeHostError("the kernel's text has no door that reads a test")
  return run
}
const matchesTests = new WeakMap<object, { test: (node: unknown) => unknown }>()
