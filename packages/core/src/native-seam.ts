/**
 * The seam (ADR-025 clause 4; seam build step 6, a prototype): every rule a dialect runs is
 * judged by the native engine, through `@nielspeter/eess-binding`, and by nothing else.
 *
 * - **The plan.** Each builder class records its methods' steps where it is defined
 *   (`nativeSteps(Class)`), and each exported function its call (`nativeCalled(…)` in its body;
 *   finding 4281), so every builder knows how it was made: `eess-plan/1`'s chain.
 * - **The answer.** A judged answer is turned into a receipt only through `collectResult`, the
 *   kernel's one constructor, from the evidence the engine counted (`examined`, never minted).
 * - **A decline is a failure.** No JavaScript engine answers in its place: the rule throws an
 *   `ArchConfigError` naming the reason, and the run's summary line counts it.
 * - **The denominator.** How many rules the native engine judged, and how many it declined, by
 *   reason (clause 5), counted by the binding only when asked for (`EESS_NATIVE_COUNTS=1`).
 *
 * No environment variable, hook or facade is read: the package is the seam.
 */
import { createRequire } from 'node:module'
import { readFileSync } from 'node:fs'
import { isAbsolute, posix, relative, resolve } from 'node:path'
import { availableParallelism } from 'node:os'
import { types } from 'node:util'
import { collectResult, hasEvidence } from './collect-result.js'
import type { CollectResult, DeclaredMissing, Evidence, LookedAt } from './collect-result.js'
import { ArchConfigError, isArchConfigError, isArchRuleError } from './errors.js'
import type { ArchViolation } from './violation.js'
import type { CheckOptions } from './check-options.js'
import { writeStderr } from './stderr.js'
import { sourceRegistry, sourceTexts } from './source-roots.js'
import { Baseline, baselineHeld } from './baseline.js'
import { DiffFilter, diffHeld } from './diff-aware.js'
import { assertsCardinality } from './cardinality.js'
import { isRecord } from './type-guards.js'
import { environmentVariable, environmentVariables } from './environment.js'
import type { ElementInfo, Selection } from './correspondence.js'
import type { RuleDescription } from './rule-description.js'
import { matchedRead, partitionPlaces, predicateRead } from './undecided.js'

/** One step of a chain: a call, as written. */
export interface Step {
  name: string
  from?: string
  args: unknown[]
  unrecorded?: string
  /** Where a call that reads a path was made, which its plan is written from ({@link madeHere}). */
  made?: MadeIn
}

/**
 * Where a recorded call that reads a relative path was made (bug 0971). What the call made keeps
 * that folder: the engine makes it again from the call at each request, in the folder the process
 * stands in by then, so a plan written from another folder gives each path the call reads from
 * there ({@link chainToPlan}).
 */
export interface MadeIn {
  /** The folder the process stood in when the call was made. */
  readonly cwd: string
  /**
   * The call's arguments as another folder reads them: each path it reads from `cwd` given through
   * `shown`, which writes it from where the process stands now (an absolute one stays as written).
   */
  readonly elsewhere: (shown: (path: string) => string, cwd: string) => unknown[]
}

/** {@link MadeIn} of a call being made now: the folder the process stands in, and `elsewhere`. */
export function madeHere(elsewhere: MadeIn['elsewhere']): MadeIn {
  return { cwd: process.cwd(), elsewhere }
}

/**
 * A step's arguments as its plan has them: as written while the process stands in the folder the
 * call was made in, so a plan is what it was before bug 0971; from another folder, each path the
 * call reads written from there (`../a/d.mmd`), so the engine reads the files the value was made
 * from, and a finding's path leads to its file from where the process stands.
 */
function argsFromHere(step: Step): unknown[] {
  const made = step.made
  if (made === undefined) return step.args
  const here = process.cwd()
  if (here === made.cwd) return step.args
  return made.elsewhere(
    (path) => (isAbsolute(path) ? path : relative(here, resolve(made.cwd, path)) || '.'),
    made.cwd,
  )
}

interface Handle {
  judge(request: string): string
  judgeWith?(request: string, host: (call: string) => string): string
  /** `judge`, the texts the request names (`{"$text": i}`) handed beside it (finding 5725). */
  judgeTexts?(request: string, texts: string[]): string
  /** `judgeWith`, the texts the request names handed beside it (finding 5796). */
  judgeTextsWith?(request: string, texts: string[], host: (call: string) => string): string
  clear?(): void
}
interface Binding {
  available: boolean
  why?: string
  Engine: new (options?: { threads?: number }) => Handle
  answered(text: string): Record<string, unknown>
  /** An answer read without writing its stderr; framed or not (finding 4546). */
  parse?(text: string): Record<string, unknown>
  /**
   * What of the environment a request carries: what the library's engines read (finding 4545), but
   * the variables `known` names, whose values the caller gives itself (finding 5991).
   */
  environment?(env?: undefined, known?: ReadonlyMap<string, unknown>): Record<string, string>
  /** The denominator: one more of `what`, of `kind`, in the count file (finding 5956 step 14). */
  count?(kind: 'judged' | 'javascript' | 'host' | 'reported', what: string): void
  /** The denominator: a rule `dialect`'s tally declined, by `reason` and `detail`'s first line. */
  countDeclined?(dialect: string, reason: string, detail: string): void
  /** A caller's combination compiled by the kernel for a door, as JavaScript (ADR-025 clause 17). */
  predicatesSource?: (program: Int32Array, door: number, matcher: boolean) => string
}

const NO_BINARY = (why: string): Binding => ({
  available: false,
  why,
  Engine: class {
    judge(): string {
      return JSON.stringify({ declined: 'no-binary-for-this-platform', detail: why })
    }
  },
  answered: (text: string) => recordOf(JSON.parse(text)),
})

/**
 * The binding, loaded on the first request, never when eess is imported (finding 4930): a run that
 * asks the engine nothing maps none of the library's pages. A missing or wrong library is answered
 * as before, at that first request: every request is declined `no-binary-for-this-platform`, why.
 */
let loadedBinding: Binding | undefined
function binding(): Binding {
  loadedBinding ??= loadBinding()
  return loadedBinding
}
function loadBinding(): Binding {
  try {
    const loaded: unknown = createRequire(import.meta.url)('@nielspeter/eess-binding')
    return isBinding(loaded)
      ? loaded
      : NO_BINARY('@nielspeter/eess-binding is not a binding of this seam (no Engine, no answered)')
  } catch (error) {
    return NO_BINARY(String(error instanceof Error ? error.message : error).split('\n')[0] ?? '')
  }
}

/** Whether the module `@nielspeter/eess-binding` loaded is a binding of this seam. */
function isBinding(v: unknown): v is Binding {
  return (
    typeof member(v, 'Engine') === 'function' &&
    typeof member(v, 'answered') === 'function' &&
    typeof member(v, 'available') === 'boolean'
  )
}

// Reading the engine's answers without a cast (ADR-005): each reader checks what it is given. The
// dialects read their answers with these (finding 5956 step 11).

/**
 * What a request is about, as a decline or a fault names it: its text, or a function that makes it,
 * called only where one is named (finding 6202: a rule's subject is its `describeRule()`, which
 * stock calls once a terminal, where it reads it).
 */
type Subject = string | (() => string)
/** A {@link Subject}'s text. */
function subjectText(subject: Subject): string {
  return typeof subject === 'string' ? subject : subject()
}

/** `v` as an object of named values, or `{}`: how an answer that is not an object is read. */
export function recordOf(v: unknown): Record<string, unknown> {
  return isRecord(v) ? v : {}
}

/** A member of `o` by name, for an object of any class (what a property access reads), else `undefined`. */
export function member(o: unknown, name: string): unknown {
  if ((typeof o !== 'object' && typeof o !== 'function') || o === null) return undefined
  const v: unknown = Reflect.get(o, name)
  return v
}

/** The name of `o`'s class (`o.constructor.name`), if it has one. */
function classNameOf(o: unknown): string | undefined {
  const name = member(member(o, 'constructor'), 'name')
  return typeof name === 'string' ? name : undefined
}

/** `o`'s prototype, if it is an object. */
function protoOf(o: object): object | null {
  const p: unknown = Object.getPrototypeOf(o)
  return typeof p === 'object' ? p : null
}

/** `v` as a list, or `[]`. */
export function arrayOf(v: unknown): unknown[] {
  return Array.isArray(v) ? v : []
}

/** The numbers of the list `v`. */
export function numbersOf(v: unknown): number[] {
  return arrayOf(v).filter((x): x is number => typeof x === 'number')
}

/** The strings of the list `v`. */
export function stringsOf(v: unknown): string[] {
  return arrayOf(v).filter((x): x is string => typeof x === 'string')
}

/**
 * A finding as the `ArchViolation` it is by its producer's contract: the engine's (the plan schema's
 * violation) or a hand-written condition's own object, which its author typed `ArchViolation`. Its
 * keys and their order are the producer's and are kept as they are (findings 4496 and 4501), so it
 * is not checked or rebuilt here: written as an overload rather than an `as` (ADR-005).
 */
function asViolation(v: object): ArchViolation
function asViolation(v: object): unknown {
  return v
}

/**
 * The host's own elements, by the index the kernel names them with, as the element type `T` of the
 * builder they came from (its `getElements()`): the same objects, handed back, written as an
 * overload rather than an `as` (ADR-005).
 */
function asElements<T>(elements: readonly unknown[]): T[]
function asElements(elements: readonly unknown[]): unknown[] {
  return [...elements]
}

/** The message of a thrown value: its `message`, else the value itself. */
export function messageOf(error: unknown): string {
  return String(error instanceof Error ? error.message : (member(error, 'message') ?? error))
}

/**
 * Whose engine a request asks, and the form of that dialect's answers its asker reads: `answers` of
 * `eess-plan/1` (`native/conformance/SCHEMA.md`, "The form a host reads"; ADR-025 clause 3). Each
 * package says it once, beside the code that reads the answers, and raises the number when it reads
 * what an engine began to send and an older host would misread.
 */
export interface Asker {
  readonly dialect: string
  readonly answers: number
}

/** The kernel's engine, as this package reads its answers. */
export const KERNEL: Asker = { dialect: 'eess', answers: 1 }

/** The dialect and the form `asker` names: of a dialect's package released before `answers`, which names its dialect alone, no form. */
function askedOf(asker: Asker | string): { dialect: string; answers?: number } {
  return typeof asker === 'string'
    ? { dialect: asker }
    : { dialect: asker.dialect, answers: asker.answers }
}

/** The one writer of a request: its envelope, the form its asker reads always in it, then its members. */
function requestOf(asker: Asker, members: Record<string, unknown>): string {
  return JSON.stringify({
    version: 'eess-plan/1',
    ...askedOf(asker),
    ...(framed() ? { framed: true } : {}),
    ...members,
  })
}

/**
 * A loader that reads framed answers is asked for them (finding 4546): a judged answer's stdout,
 * the dialect's JSON line, comes unescaped after the answer's head, so it is parsed once here.
 */
function framed(): boolean {
  return typeof binding().parse === 'function'
}

/**
 * The process's handles, one per depth of host calls: projects and corpora stay loaded between
 * rules. A hand-written function the engine calls back may itself run a rule; the handle that called
 * it is held meanwhile, so that rule is judged on the next handle. A handle that faulted is dropped
 * ({@link dropFaulted}), and the next request on its depth makes a new one.
 */
const handles: (Handle | undefined)[] = []
let hostDepth = 0
function engine(): Handle {
  let h = handles[hostDepth]
  if (h === undefined) {
    h = newHandle()
    handles[hostDepth] = h
  }
  return h
}

/**
 * How many threads each handle this process makes judges on (finding 4300): unset, the library's
 * own pool of at most two, shared by every handle, which is right inside a test runner whose worker
 * processes already call eess side by side (finding 4286); a command line, a run alone over a whole
 * project, asks for the machine's cores ({@link judgeOnCores}). The host says which case it is in;
 * the library reads no environment (ADR-025 clause 15).
 */
let threadsAsked: number | undefined

/**
 * Every handle made from now on judges on the machine's cores, in a pool of its own: what eess's
 * command lines call before they run a command (finding 4300). The library takes 1 to the cores it
 * counts; where it counts fewer than Node does (a container's CPU quota, which the two round
 * differently), it refuses the number and the handle judges in its own pool: the threads change
 * how soon an answer comes, never the answer.
 */
export function judgeOnCores(): void {
  threadsAsked = availableParallelism()
}

/** A handle, on the threads asked for, if any (finding 4300). */
function newHandle(): Handle {
  const { Engine } = binding()
  if (threadsAsked === undefined) return new Engine()
  try {
    return new Engine({ threads: threadsAsked })
  } catch (error) {
    void error // deliberate: the library counts fewer cores than Node does; its own pool judges the same
    return new Engine()
  }
}

/**
 * Forget what the handles keep (ADR-025 clause 12). Each is cleared before it is dropped: a dropped
 * handle's projects stay until the collector finalizes it, which it has no reason to do soon, since
 * the native memory it holds is not on the JavaScript heap (finding 4376).
 */
export function clearNative(): void {
  for (const h of handles) h?.clear?.()
  handles.length = 0
}

/**
 * A handle that answered a fault refuses every later request (ADR-025 clause 15): it is cleared
 * and dropped, wherever this module keeps it, so the next request makes a new one and one panic
 * does not fail every later rule of the process (finding 6085). The fault itself is still thrown
 * by the caller, a finding against the engine. What the dropped handle held (a project, a corpus)
 * is keyed by its handle, so the new one is sent it again; the run's reporting state, if the
 * reporting handle faulted, starts again empty.
 */
function dropFaulted(h: object): void {
  try {
    const clear = member(h, 'clear')
    if (typeof clear === 'function') Reflect.apply(clear, h, [])
  } catch (error) {
    void error // deliberate: a faulted handle may refuse to clear; it is dropped either way
  }
  handles.forEach((kept, at) => {
    if (kept === h) handles[at] = undefined
  })
  if (reporter === h) reporter = undefined
  nestedReporters.forEach((kept, at) => {
    if (kept === h) nestedReporters[at] = undefined
  })
}

/** A host function the engine calls back (decision 4200 item 3): one JSON text in, one out. */
export type HostCall = (call: Record<string, unknown>) => Record<string, unknown>

// ─── The denominator ─────────────────────────────────────────────

/**
 * The denominator (rules judged and declined, per dialect; the work the JavaScript engine and the
 * host still do; the terminals the kernel answered) is counted by the binding, which writes it to
 * `node_modules/.eess-native/<pid>-<thread>.json` under the working directory (finding 5956 step 14).
 * Counted only when asked for, with `EESS_NATIVE_COUNTS=1` (a proof's measurement, never eess's
 * output): a released eess counts nothing, writes nothing of it and prints nothing of the kind, as
 * stock (finding 4814).
 */
const COUNTS = environmentVariable('EESS_NATIVE_COUNTS') === '1'

/**
 * The native seam's errors (finding 4795), drawn on the kernel's diagram beside its other error
 * classes. Each `extends Error` and keeps `Error`'s name, so what it prints is what a plain `Error`
 * printed.
 *
 * `NativeSignalError`: the probe's signal, an error eess throws to itself and catches, known by
 * identity (finding 4595).
 */
class NativeSignalError extends Error {}
/** The engine faulted: a finding against the engine, never a decline (clause 15). */
class NativeFaultError extends Error {}
/** Node's own error, as `readFileSync`/`writeFileSync` throw it, made from what the engine read. */
class NativeNodeError extends Error {}
/**
 * What the host throws where the engine says JavaScript threw an `Error` (the caller's code, or eess's
 * own run) and the host holds no error of its own to throw again: named `Error`, as that one and
 * ts-morph's are, so what it prints is what a plain `Error` printed. One class for every dialect
 * (finding 6040).
 */
export class NativeHostError extends Error {}

/** A judged rule, counted. */
export function judged(dialect: string): void {
  if (COUNTS) binding().count?.('judged', dialect)
}

/**
 * The platforms `@nielspeter/eess-binding` ships its library for, as its `optionalDependencies`
 * name their packages (`@nielspeter/eess-binding-<platform>`), each with the operating system, the
 * processor and the C library the refusal names it by. The package is the one source: this copy is
 * for the refusal, which is written where the package did not load, so it cannot read it, and
 * `tests/native-seam-platforms.test.ts` fails when the two differ (finding 6111).
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite that holds it equal to the binding package's list; the build tsconfig this gate reads excludes tests
export const BINDING_PLATFORMS: readonly (readonly [
  platform: string,
  os: string,
  cpu: string,
  libc: string,
])[] = [
  ['linux-x64-gnu', 'Linux', 'x64', 'glibc'],
  ['linux-arm64-gnu', 'Linux', 'arm64', 'glibc'],
  ['darwin-arm64', 'macOS', 'arm64', ''],
]

/**
 * {@link BINDING_PLATFORMS} in words, one group per operating system in their order: "Linux on x64
 * and arm64 (glibc) and macOS on arm64".
 */
function platformsInWords(): string {
  const groups: { os: string; cpus: string[]; libc: string }[] = []
  for (const [, os, cpu, libc] of BINDING_PLATFORMS) {
    const group = groups.find((g) => g.os === os && g.libc === libc)
    if (group === undefined) groups.push({ os, cpus: [cpu], libc })
    else group.cpus.push(cpu)
  }
  return groups
    .map((g) => `${g.os} on ${g.cpus.join(' and ')}${g.libc === '' ? '' : ` (${g.libc})`}`)
    .join(' and ')
}

/**
 * What a user reads where no library this eess can use loaded (findings 6109 and 6111): what
 * happened, the platforms the release ships, and what to do. It names no record the user cannot
 * read, and no rule: no rule was judged, so the first line names the library, not the request that
 * happened to be first.
 */
const NO_LIBRARY = [
  'eess judges rules only with its native library, and no library it can use loaded here.',
  `@nielspeter/eess-binding installs it, as an optional dependency, for ${platformsInWords()}.`,
  'Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).',
  'See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library',
].join('\n')

/**
 * A refusal of the native engine: an `ArchConfigError` as every refusal was, of a class of its own so
 * a command line tells a refusal from a defect (finding 6111). It adds no member, and keeps the name
 * `ArchConfigError`, so what a test runner prints of it is unchanged. Made at the first refusal, not
 * when this module is evaluated: `errors.ts` may not be evaluated yet then (an import cycle).
 */
let NativeRefusal: typeof ArchConfigError | undefined

/**
 * The refusal where no library eess can use loaded, a {@link NativeRefusal} of its own (finding
 * 6112): no edit to a rule file or a source cures it in this process, so a watch ends on it.
 */
let LibraryRefusal: typeof ArchConfigError | undefined

/** A refusal of `subject`, saying `message`; `library`: no library eess can use loaded. */
function refusal(subject: string, message: string, library = false): ArchConfigError {
  const Refusal = (NativeRefusal ??= class extends ArchConfigError {})
  if (!library) return new Refusal(subject, message)
  LibraryRefusal ??= class extends Refusal {}
  return new LibraryRefusal(subject, message)
}

/** Whether `error` is a refusal of the native engine: a rule it does not judge, or no library. */
export function isRefusal(error: unknown): error is ArchConfigError {
  return NativeRefusal !== undefined && error instanceof NativeRefusal
}

/** Whether `error` is the refusal where no library eess can use loaded (finding 6112). */
export function isLibraryRefusal(error: unknown): boolean {
  return LibraryRefusal !== undefined && error instanceof LibraryRefusal
}

/**
 * The reason a project is refused by for a source file it holds that cannot be read (bug 0910). An
 * engine's answer that says why in one text opens with it: `source-file-not-read: …`.
 */
const SOURCE_FILE_NOT_READ = 'source-file-not-read'

/**
 * The reason a rule is refused by for what a function of the caller's answered, where its place takes
 * another kind (bugs 1040, 1076 and 1077): the kernel's answer opens with it, `value-not-data: …`.
 */
const VALUE_NOT_DATA = 'value-not-data'

/**
 * A rule the native engine does not judge: counted by its reason, and a failure. `reason` is one
 * of clause 5's closed list, or the one `detail` opens with ({@link SOURCE_FILE_NOT_READ},
 * {@link VALUE_NOT_DATA}); `detail`
 * says what, for the reader. Where no library eess can use loaded, the refusal is the library's, not
 * `subject`'s. Where a source file cannot be read, no engine is at fault, and the refusal speaks
 * of no other.
 */
export function decline(dialect: string, subject: string, reason: string, detail: string): never {
  for (const named of [SOURCE_FILE_NOT_READ, VALUE_NOT_DATA]) {
    const opening = `${named}: `
    if (reason !== named && detail.startsWith(opening))
      return decline(dialect, subject, named, detail.slice(opening.length))
  }
  if (COUNTS) binding().countDeclined?.(dialect, reason, detail)
  if (reason === 'no-binary-for-this-platform')
    throw refusal(
      'the native library',
      `eess-native found no native library it can use (${reason}): ${detail}\n${NO_LIBRARY}`,
      true,
    )
  const said = `eess-native declined rule "${subject}" (${reason}): ${detail}`
  throw refusal(
    subject,
    reason === SOURCE_FILE_NOT_READ ? said : `${said}\nNo JavaScript engine answers in its place.`,
  )
}

/** What the engine's answer must hold, or a refusal that names what it lacked (clause 5). */
export function lacking(dialect: string, subject: string, what: string): never {
  return decline(dialect, subject, 'rule-kind-not-ported', `the engine answered no ${what}`)
}

/** How many calls back the engine has made: one more each time the caller's code may have run. */
let calledBack = 0

/**
 * The function a request's host calls are answered by: `host`, each call's text read and its answer
 * written, what it throws answered `{ threw }`. `nested`: a rule the caller's function builds and runs
 * is recorded and judged on the next handle, as at the top level (the kernel's run state does not
 * nest them).
 */
function hostAnswering(host: HostCall, nested = true): (call: string) => string {
  return (call: string) => {
    // A call back may run the caller's code: what was read before it may have changed since.
    calledBack++
    // The host's function is the adopter's own code, called from inside a terminal: what it builds
    // is recorded, as at the top level (finding 4325).
    const outer = depth
    if (nested) {
      hostDepth++
      depth = 0
    }
    try {
      return JSON.stringify(host(recordOf(JSON.parse(call))))
    } catch (error) {
      return JSON.stringify({ threw: messageOf(error) })
    } finally {
      if (nested) {
        hostDepth--
        depth = outer
      }
    }
  }
}

/** `body` judged on `h`, each call back answered by `host` (none: no host); a library that takes no host says so. */
function judgedOn(h: Handle, body: string, host: HostCall | undefined, nested = true): string {
  // Where no library loaded, the loader's own answer says why, not that a library lacks a host.
  if (host === undefined || !binding().available) return h.judge(body)
  if (typeof h.judgeWith !== 'function') {
    return JSON.stringify({
      declined: 'no-binary-for-this-platform',
      detail: 'the library that loaded takes no host (judgeWith)',
    })
  }
  return h.judgeWith(body, hostAnswering(host, nested))
}

/**
 * An engine's answer text from the handle `h`, read: its stdout, with what it wrote on stderr
 * written; a decline or a fault throws, and a fault drops `h` first ({@link dropFaulted}).
 */
function stdoutOf(
  h: Handle,
  text: string,
  dialect: string,
  subject: Subject,
  faulted: string,
): string {
  const answer = binding().answered(text)
  if (typeof answer['declined'] === 'string') {
    decline(dialect, subjectText(subject), answer['declined'], String(answer['detail']))
  }
  if (typeof answer['fault'] === 'string') {
    // A fault is a finding against the engine, never a decline (clause 15).
    dropFaulted(h)
    throw new NativeFaultError(
      `eess-native faulted ${faulted} "${subjectText(subject)}" (${answer['fault']}): ${String(answer['detail'])}${typeof answer['at'] === 'string' ? ` at ${answer['at']}` : ''}`,
    )
  }
  return String(answer['stdout'])
}

/**
 * One request to the engine. A judged answer is the dialect's own answer text (`stdout`), with
 * what it wrote on stderr already written; a decline or a fault throws. `texts`: the texts the
 * request names by their places (`{"$text": i}`), handed beside its JSON (finding 5725).
 */
function ask(
  asker: Asker,
  subject: Subject,
  request: Record<string, unknown>,
  host?: HostCall,
  texts?: string[],
): string {
  const h = engine()
  const body = requestOf(asker, { cwd: process.cwd(), env: envOf(), ...request })
  let text: string
  if (texts !== undefined && texts.length > 0) {
    // The texts the request names, handed beside it rather than written into it (finding 5725);
    // where no library loaded, the loader's own answer says why.
    if (host === undefined && typeof h.judgeTexts === 'function') text = h.judgeTexts(body, texts)
    else if (host !== undefined && typeof h.judgeTextsWith === 'function')
      text = h.judgeTextsWith(body, texts, hostAnswering(host))
    else if (!binding().available) text = h.judge(body)
    else
      text = JSON.stringify({
        declined: 'no-binary-for-this-platform',
        detail: `the library that loaded takes no texts beside a request (${host === undefined ? 'judgeTexts' : 'judgeTextsWith'})`,
      })
  } else text = judgedOn(h, body, host)
  return stdoutOf(h, text, askedOf(asker).dialect, subject, 'on rule')
}

/**
 * A caller's combination compiled by the kernel for a door (ADR-025 clause 17): the body of
 * `function (L, S, refuse)` returning the door's run, the kernel's instruction list as JavaScript.
 * No request, no handle, no text of the caller's: it reads no file and no environment. A library
 * without it compiles none: declined, never answered here.
 */
export function predicatesSource(program: Int32Array, door: number, matcher: boolean): string {
  const b = binding()
  const source = b.predicatesSource
  if (typeof source !== 'function') {
    return decline(
      'eess',
      'predicates',
      'no-binary-for-this-platform',
      b.why ?? 'the library that loaded has no predicatesSource',
    )
  }
  return source.call(b, program, door, matcher)
}

/**
 * {@link ask}, its answer read: the dialect's answer object (an answer that is not one reads as
 * `{}`, which every dialect's host reads as not judged). A dialect's host reads the engine's
 * answer through this, so the one parse of an engine's answer is the kernel's.
 */
export function askRead(
  asker: Asker,
  subject: Subject,
  request: Record<string, unknown>,
  host?: HostCall,
  texts?: string[],
): Record<string, unknown> {
  const answer: unknown = JSON.parse(ask(asker, subject, request, host, texts))
  return isRecord(answer) ? answer : {}
}

/**
 * `asking` with the caller's own functions as its host (finding 5956 step 11): `answer` answers each
 * call the engine makes back (none: the request has no host), and what it throws is kept, the
 * caller's own object, and answered `{ threw }`, its message. Every engine stops the request at that
 * answer (finding 6040), so one error is kept, as stock's run stops at the caller's first throw;
 * where the ask itself throws after it (a decline, a fault), the caller's error is thrown in its
 * place. The caller says where the kept error is thrown again: where the engine's answer says the
 * code threw.
 */
export function withHost<T>(
  answer: HostCall | undefined,
  asking: (host: HostCall | undefined) => T,
): { answer: T; thrown: { error: unknown } | undefined } {
  let thrown: { error: unknown } | undefined
  const host: HostCall | undefined =
    answer === undefined
      ? undefined
      : (call) => {
          try {
            return answer(call)
          } catch (error) {
            thrown ??= { error }
            return { threw: messageOf(error) }
          }
        }
  try {
    return { answer: asking(host), thrown }
  } catch (error) {
    if (thrown !== undefined) throw thrown.error
    throw error
  }
}

/** {@link askRead} with the caller's own functions ({@link withHost}). */
export function askWithHost(
  asker: Asker,
  subject: Subject,
  request: Record<string, unknown>,
  answer: HostCall | undefined,
): { answer: Record<string, unknown>; thrown: { error: unknown } | undefined } {
  return withHost(answer, (host) => askRead(asker, subject, request, host))
}

/** `value` as the data a request carries (`JSON.stringify` then read back): what a plan can hold of it. */
export function dataCopy(value: object): unknown {
  const copy: unknown = JSON.parse(JSON.stringify(value))
  return copy
}

/**
 * The variables stock reads once, as of this module's load (core's): the colour its `ansi.ts`
 * decides when it loads (`FORCE_COLOR`, `NO_COLOR`), and the locale Node takes when the process
 * starts (`LC_ALL`, `LC_MESSAGES`, `LANG`), so a change after changes neither (finding 5958).
 */
const READ_ONCE = new Map(
  ['FORCE_COLOR', 'NO_COLOR', 'LC_ALL', 'LC_MESSAGES', 'LANG'].map((name) => [
    name,
    environmentVariable(name),
  ]),
)

/**
 * What of this process's environment the library's engines read (finding 4545), read now: what a
 * kernel function of the environment is handed (`isCI`, `detectFormat`), as each request's own
 * envelope carries it. The whole environment, of a library that names none (bug 0704: handed
 * whole, a call cost about 70 µs).
 */
export function engineEnvironment(): Record<string, string> {
  return binding().environment?.() ?? environmentVariables()
}

/**
 * The environment a request carries, read as it is made (finding 5958): the variables the library's
 * engines read (finding 4545), or all of it from a loader that does not say which those are; those
 * stock reads once, as of this module's load, not read again (finding 5991: five of the twelve
 * reads each request made, and their values set over them).
 */
function envOf(): Record<string, string> {
  const env = binding().environment?.(undefined, READ_ONCE) ?? environmentVariables()
  for (const [name, value] of READ_ONCE) {
    if (value === undefined) delete env[name]
    else env[name] = value
  }
  return env
}

/**
 * One request that reads no file and writes nothing (an eess-md `read` or `release`) on `h`: no
 * working directory or environment is sent. Its answer, read, with nothing written on stderr.
 */
export function bareAsk(
  h: object,
  asker: Asker,
  request: Record<string, unknown>,
): Record<string, unknown> {
  const body = requestOf(asker, request)
  const judge = member(h, 'judge')
  if (typeof judge !== 'function')
    throw new ArchConfigError(
      askedOf(asker).dialect,
      'eess-native: a handle the seam did not make was asked to judge',
    )
  const text = String(Reflect.apply(judge, h, [body]))
  const b = binding()
  const answer = b.parse === undefined ? recordOf(JSON.parse(text)) : b.parse(text)
  if (typeof answer['fault'] === 'string') dropFaulted(h)
  return answer
}

// ─── The recipe ──────────────────────────────────────────────────

/**
 * A preset's expansion whose asking waits (finding 4930): the steps of each rule a preset handed its
 * caller unrun, which the engine gives, asked the first time one of their recipes is read.
 */
interface Waiting {
  readonly expand: () => readonly (Step[] | undefined)[]
  /** Each recipe that waits: the rule it is of (`at`), and how many of its first steps the expansion's replace. */
  readonly recipes: { steps: Step[]; at: number; cut: number }[]
  /** What the expansion threw: thrown again at each read of its recipes, as no plan of them is known. */
  failed?: { error: unknown }
}
const waiting = new WeakMap<Step[], Waiting>()

/**
 * The steps of a recipe that waits on an expansion, the expansion asked first (once for all its
 * recipes): each recipe's first steps, those eess's own calls recorded, are replaced by the rule's.
 */
function settle(steps: Step[]): void {
  const w = waiting.get(steps)
  if (w === undefined) return
  if (w.failed !== undefined) throw w.failed.error
  let expanded: readonly (Step[] | undefined)[]
  try {
    expanded = w.expand()
  } catch (error) {
    w.failed = { error }
    throw error
  }
  for (const r of w.recipes) {
    waiting.delete(r.steps)
    const own = expanded[r.at]
    if (own !== undefined) r.steps.splice(0, r.cut, ...own)
  }
}

/** An object a recorded call made → the steps that made it, as they are now. */
const recipeOf = new WeakMap<object, Step[]>()

/**
 * An object a recorded call made → the steps that made it: a record, not a class of the kernel's
 * (the kernel diagram holds its classes, finding 5153). `get` asks any expansion the steps wait on
 * first; `held` reads them as they are now.
 */
export const recipes = {
  /** The steps that made `key`, any expansion they wait on asked first. */
  get(key: object): Step[] | undefined {
    const steps = recipeOf.get(key)
    if (steps !== undefined) settle(steps)
    return recipeOf.get(key)
  },
  /** The steps as they are now, nothing asked: what a method's step is recorded onto. */
  held(key: object): Step[] | undefined {
    return recipeOf.get(key)
  },
  /** Whether a recorded call made `key`. */
  has(key: object): boolean {
    return recipeOf.has(key)
  },
  /** Record the steps that made `key`. */
  set(key: object, steps: Step[]): void {
    recipeOf.set(key, steps)
  },
}

/**
 * The rules a preset handed its caller unrun (`report: 'builders'`), their recipes given by
 * `expand` (one per rule, in this order; the engine's expansion) when one of them is first read,
 * not now (finding 4930): a run that judges none of them, such as one that only describes them,
 * asks the engine nothing. What `expand` throws is thrown at that read, and at each read after.
 */
export function deferRecipes(
  rules: readonly object[],
  expand: () => readonly (Step[] | undefined)[],
): void {
  const w: Waiting = { expand, recipes: [] }
  rules.forEach((rule, at) => {
    const own = recipes.held(rule) ?? []
    const steps = [...own]
    recipes.set(rule, steps)
    w.recipes.push({ steps, at, cut: own.length })
    waiting.set(steps, w)
  })
}

/** A recipe made from `base` by a method: it waits on `base`'s expansion, if `base` does. */
function waitsAs(base: Step[], steps: Step[]): void {
  const w = waiting.get(base)
  const of = w?.recipes.find((r) => r.steps === base)
  if (w === undefined || of === undefined) return
  w.recipes.push({ steps, at: of.at, cut: of.cut })
  waiting.set(steps, w)
}
// A marker, not a suppression registry (ADR-010 §2's `eess/no-new-kernel-registry`): what the
// recorder has wrapped, by identity.
const wrapped = new WeakMap<object, true>()
/** > 0 inside a recorded method or a terminal: what eess calls itself is not a step. */
let depth = 0
/** > 0 inside a recorded entry function: what it makes is recorded as its call, by its wrapper. */
let entered = 0

const TERMINALS = new Set(['check', 'warn', 'violations', 'severity'])
/** Builder methods that hand back the elements the JavaScript engine selected: not routed yet. */
const ELEMENT_CALLS = new Set(['select', 'getElements', 'subjects'])
/**
 * Work the host does that is no engine of eess's: a third-party package a dialect asks, as
 * TypeScript's checker answers eess-ts's type reads (eess-mermaid's `mermaidParser()`, which asks
 * the `mermaid` package, finding 4592). Counted by what, in the count file only: it is not eess's
 * JavaScript engine, so it writes no summary line.
 */
export function countHost(what: string): void {
  if (COUNTS) binding().count?.('host', what)
}
/** The terminals and reports the native kernel answered, by what (finding 4285): the proof that it did. */
export function countReported(what: string): void {
  if (COUNTS) binding().count?.('reported', what)
}
/** Work the JavaScript engine still does, outside the terminals: counted, by what. */
export function countJavaScript(what: string): void {
  jsAnswered(what, null)
}

function jsAnswered(what: string, self: unknown): void {
  if (!COUNTS) return
  const cls = self === null ? undefined : classNameOf(self)
  binding().count?.('javascript', cls === undefined ? what : `${cls}.${what}`)
}
const isObj = (v: unknown): v is object =>
  v !== null && (typeof v === 'object' || typeof v === 'function')
const isClass = (v: unknown): boolean =>
  typeof v === 'function' && /^class[\s{]/.test(Function.prototype.toString.call(v))

/**
 * A project the adopter wrote as a stand-in (an object implementing `ArchProject` whose members call
 * `project()` or `workspace()` when first used) is read by asking it: its `_project` is read while
 * probing, the call it makes is recorded, and the dialect's loader stops before loading anything.
 * The plan is then that call, as the stand-in itself makes it: nothing is guessed.
 */
let probing: object[] | undefined
const probeSignals = new WeakMap<object, true>()
/** The signal a loader throws to stop a probe before it loads anything. */
export function probeStop(message: string): Error {
  const signal = new NativeSignalError(message)
  probeSignals.set(signal, true)
  return signal
}
export function isProbing(): boolean {
  return probing !== undefined
}
export function probe(read: () => unknown): object[] {
  const before = probing
  probing = []
  try {
    read()
  } catch (error) {
    if (!(typeof error === 'object' && error !== null && probeSignals.has(error))) {
      probing = before
      return []
    }
  }
  const made = probing
  probing = before
  return made
}

const presets = new Map<string, (args: unknown[]) => unknown>()
/**
 * A preset judged whole by the engine (findings 4502, 4512): `handler` answers the receipt of a call
 * of `from`'s `name` with these arguments, before its report. The preset's own function still runs,
 * as eess wrote it: what it refuses it refuses, and it reports on its own lines (its stack names
 * its own `finishPreset` line), but every receipt it asks for while it runs (`dispatchRule`,
 * `mergeCollectResults`, a builder's `violations()`) is the engine's for the whole preset, asked of
 * the handler the first time. So the preset imports nothing but the blocks it is built from
 * (ADR-022's `md/rules-import-only-the-root`).
 */
export function registerNativePreset(
  from: string,
  name: string,
  handler: (args: unknown[]) => unknown,
): void {
  presets.set(`${from}#${name}`, handler)
}

/**
 * A preset whose rules the engine expands one by one (eess-ts's, finding 4749): its own function
 * runs as eess wrote it, and the dialect's glue is told of each builder the preset hands a receipt
 * for (`built`, before its `violations()` runs inside the preset) and of what the preset returned
 * (`returned`: the builders it hands its caller, or its receipt). So the preset imports nothing of
 * the glue, and its own refusals come first, as stock's.
 */
export interface PresetRules {
  built(args: unknown[], builder: object): void
  returned(args: unknown[], result: unknown): void
  /**
   * The configuration findings of the engine's expansion of the call, in its order, each with its
   * kind (its violations' `ruleId`s, one per line); `undefined` for a call that is not data, which
   * has no expansion (finding 6013).
   */
  configurations(args: unknown[]): readonly PresetReceipt[] | undefined
  /** Declines the call by name, `reason` one of clause 5's list. */
  declined(args: unknown[], reason: string, why: string): never
}
/** A configuration finding of a preset's expansion: its kind, and its receipt's violations as written. */
interface PresetReceipt {
  readonly kind: string
  readonly violations: readonly Record<string, unknown>[]
  readonly examined: number
}
const presetRules = new Map<string, PresetRules>()
/** `from`'s preset `name`, its rules expanded by the engine (`rules`, the dialect's glue). */
export function registerPresetRules(from: string, name: string, rules: PresetRules): void {
  presetRules.set(`${from}#${name}`, rules)
}
/**
 * A call of a preset of `registerPresetRules`: the arguments it was called with, and the kinds of
 * the configuration findings it made (`presetFinding`), in the order it made them; `receipts`, the
 * expansion's of each kind, once the first of its rules or findings is read.
 */
interface PresetCall {
  readonly args: unknown[]
  readonly rules: PresetRules
  readonly made: string[]
  receipts?: Map<string, PresetReceipt[]>
}
/** The preset of `registerPresetRules` running now. */
let expanding: PresetCall | undefined

/**
 * The expansion's configuration findings of `call`, by kind, asked at the first read of one of its
 * rules (`finding` false) or findings (true): the kinds the preset made and the expansion's must be
 * the same, as many of each, or the call is declined by that before anything is emitted. A call
 * that is not data has none, and a finding of it is declined by that; its rules are judged as
 * before (finding 6013).
 */
function presetReceipts(call: PresetCall, finding: boolean): Map<string, PresetReceipt[]> {
  if (call.receipts !== undefined) return call.receipts
  const theirs = call.rules.configurations(call.args)
  if (theirs === undefined) {
    if (finding)
      call.rules.declined(
        call.args,
        'value-not-data',
        `its configuration finding ${call.made.join(', ')} takes its text from the engine's ` +
          'expansion, and a call that is not data has none',
      )
    return new Map()
  }
  const sorted = (kinds: readonly string[]): string =>
    [...kinds]
      .sort(byCodeUnit)
      .map((k) => `[${k.replaceAll('\n', ', ')}]`)
      .join(' ')
  const ours = sorted(call.made)
  const engine = sorted(theirs.map((r) => r.kind))
  if (ours !== engine)
    call.rules.declined(
      call.args,
      'rule-kind-not-ported',
      `its configuration findings are ${ours || 'none'} here and ${engine || 'none'} in the engine's expansion`,
    )
  const receipts = new Map<string, PresetReceipt[]>()
  for (const r of theirs) receipts.set(r.kind, [...(receipts.get(r.kind) ?? []), r])
  call.receipts = receipts
  return receipts
}

/** `a` before `b` by UTF-16 code unit, as `Array.prototype.sort` with no comparator. */
function byCodeUnit(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/**
 * A configuration finding the running preset made (finding 6013): of `kind` (its violations'
 * `ruleId`s, one per line), the preset having decided that it exists; its receipt is the one of the
 * same kind in the engine's expansion of the call (the n-th of its kind for the n-th made), read
 * when it is first read. `undefined` outside a call of a preset of `registerPresetRules`.
 */
export function presetFinding(kind: string): { violations: () => CollectResult } | undefined {
  const call = expanding
  if (call === undefined) return undefined
  const nth = call.made.filter((k) => k === kind).length
  call.made.push(kind)
  return {
    violations: () => {
      const r = presetReceipts(call, true).get(kind)?.[nth]
      if (r === undefined)
        return call.rules.declined(
          call.args,
          'rule-kind-not-ported',
          `no ${kind} in the engine's expansion`,
        )
      // The engine's violations as it wrote them, their keys in stock's order; a receipt per read.
      return collectResult(r.violations.map(asViolation), { examined: r.examined })
    },
  }
}

/**
 * An entry function whose builder the dialect's glue makes (`make`: from the call's arguments,
 * with the function as eess wrote it to call, for what it reads only where eess's JavaScript reads
 * it): `resolvers(p, glob)` reads its files lazily (finding 4749, as finding 4675 had it).
 */
const made = new Map<string, (args: unknown[], own: () => unknown) => unknown>()
/** `from`'s entry function `name`, its result made by `make` instead. */
export function registerEntryMade(
  from: string,
  name: string,
  make: (args: unknown[], own: () => unknown) => unknown,
): void {
  made.set(`${from}#${name}`, make)
}

/** The preset the engine judges whole, while its own function runs. */
interface Replay {
  readonly args: unknown[]
  readonly handler: (args: unknown[]) => unknown
  /** The engine's receipt, once asked. */
  answer?: { receipt: unknown }
}
let replaying: Replay | undefined
/** The receipts a preset asks for: answered by the engine's while it replays. */
const RECEIPT_CALLS = new Set(['dispatchRule', 'mergeCollectResults'])
const NOT_REPLAYED = Symbol('not replayed')

/** The engine's receipt for the preset being replayed; `NOT_REPLAYED` where no preset is. */
function replayed(): unknown {
  const r = replaying
  if (r === undefined) return NOT_REPLAYED
  if (r.answer === undefined) {
    try {
      r.answer = { receipt: r.handler(r.args) }
    } catch (error) {
      throw unwrapped(error)
    }
  }
  return r.answer.receipt
}

/**
 * The recorder is a prototype's wrapper around eess's own functions; in a build where the builders
 * record their own steps it is not there. So an error that passes through it does not name it.
 */
function unwrapped(error: unknown): unknown {
  if (
    error instanceof Error &&
    typeof error.stack === 'string' &&
    error.stack.includes('native-seam')
  ) {
    error.stack = error.stack
      .split('\n')
      .filter((line) => !/native-seam\.(?:ts|js)/.test(line))
      .join('\n')
  }
  return error
}

/**
 * An exported function the caller is handed as a value, recording each call it makes (a function
 * that is no declaration: `export const f = nativeRecorded('f', FROM, …)`, and eess-md's entries):
 * as {@link called}, around the function.
 */
export function recorded<F>(name: string, from: string, fn: F): F
export function recorded(name: string, from: string, fn: unknown): unknown {
  if (!isFunction(fn) || isClass(fn) || wrapped.has(fn)) return fn
  return proxied(fn, (_self, args, run) => entryCall(name, from, args, run))
}

/** Whether `v` is a function: what the recorder wraps, keeping its name, length and members. */
function isFunction(v: unknown): v is (...a: never[]) => unknown {
  return typeof v === 'function'
}

/**
 * An exported function records the call the caller makes of it where it is defined (finding 4281):
 * its body is `run`, and `given` what it was called with (`passed`), `name` and `from` the name and the entry point it
 * is exported under. What the call makes knows it was made by `name(...given)` of `from` (its plan's
 * head); a preset's receipt or expansion, and an entry whose builder the glue makes, are answered
 * here. Typed as the body it runs, written as an overload rather than an `as` (ADR-005).
 */
export function called<R>(name: string, from: string, given: ArrayLike<unknown>, run: () => R): R
export function called(
  name: string,
  from: string,
  given: ArrayLike<unknown>,
  run: () => unknown,
): unknown {
  // Copied by index: `Array.from` walks `arguments` by its iterator, the dearer part of a call of a
  // function asked once per node (finding 5686).
  const args: unknown[] = new Array<unknown>(given.length)
  for (let i = 0; i < given.length; i++) args[i] = given[i]
  return entryCall(name, from, args, run)
}

/**
 * What a function was called with, read from its own parameters rather than its `arguments` (eess's
 * lint asks for rest parameters, finding 5918): `fixed`, the parameters before a rest parameter, and
 * `rest`, the rest parameter. A rest parameter that holds something follows every fixed one, as in
 * `arguments`; with none, the trailing `undefined`s are left out, so a call that leaves a parameter
 * out is recorded as written. The function cannot tell a parameter left out from one passed
 * `undefined`, nor see what was passed past its parameters, so neither changes what it makes.
 */
export function passed(fixed: readonly unknown[], rest?: readonly unknown[]): unknown[] {
  if (rest !== undefined && rest.length > 0) return [...fixed, ...rest]
  let n = fixed.length
  while (n > 0 && fixed[n - 1] === undefined) n--
  return fixed.slice(0, n)
}

/** One call of an exported function: `run` is the function as eess wrote it, `args` what it was given. */
function entryCall(name: string, from: string, args: unknown[], run: () => unknown): unknown {
  if (probing !== undefined) {
    const made: unknown = run()
    if (isObj(made)) {
      if (!recipes.has(made)) recipes.set(made, [{ name, from, args }])
      probing.push(made)
    }
    return made
  }
  if (depth > 0) {
    try {
      const r: unknown = run()
      return r
    } catch (error) {
      throw unwrapped(error)
    }
  }
  // Inside a preset the engine judges whole, a receipt it asks for is the engine's.
  if (RECEIPT_CALLS.has(name)) {
    const receipt = replayed()
    if (receipt !== NOT_REPLAYED) return receipt
  }
  // A preset the engine judges whole: its own function runs, replaying the engine's receipt.
  // The entry's key, joined once per call.
  const key = `${from}#${name}`
  const preset = presets.get(key)
  if (preset !== undefined && replaying === undefined) {
    replaying = { args, handler: preset }
    entered++
    try {
      const r: unknown = run()
      return r
    } catch (error) {
      throw unwrapped(error)
    } finally {
      entered--
      replaying = undefined
    }
  }
  // A preset whose rules the engine expands: its own function runs; the glue reads what it built.
  const rules = presetRules.get(key)
  if (rules !== undefined && replaying === undefined && expanding === undefined) {
    expanding = { args, rules, made: [] }
    entered++
    try {
      const r: unknown = run()
      rules.returned(args, r)
      return r
    } catch (error) {
      throw unwrapped(error)
    } finally {
      entered--
      expanding = undefined
    }
  }
  let out: unknown
  entered++
  try {
    const own = made.get(key)
    out = own === undefined ? run() : own(args, () => run())
  } catch (error) {
    throw unwrapped(error)
  } finally {
    entered--
  }
  if (isObj(out) && !recipes.has(out) && !args.includes(out))
    recipes.set(out, [{ name, from, args }])
  return out
}

/**
 * A method the dialect's glue defines on one of eess's builder classes (`Object.defineProperty`)
 * records its steps as the class's own methods do ({@link steps}, finding 4281): `descriptor`'s
 * function, wrapped before it is defined.
 */
export function step(_target: object, name: string, d: PropertyDescriptor): void {
  // `d.value` is a descriptor's own `any`: a function, checked here, wrapped as it is.
  const fn: unknown = d.value
  if (!isFunction(fn) || wrapped.has(fn)) return
  d.value = method(fn, name)
}

function method<F extends (...a: never[]) => unknown>(fn: F, name: string): F {
  return proxied(fn, (self, args, run) => stepCall(self, name, args, run))
}

/**
 * A builder class records each call the caller makes of one of its own methods as a step of the
 * builder's plan, declared where the class is defined (`nativeSteps(Class)` on the line that closes
 * it, finding 4281): its methods are wrapped then, once, not on first use. A class records only its
 * own methods; each class eess's builders extend declares its own.
 */
export function steps(cls: { prototype: object }): void {
  const p = cls.prototype
  for (const key of Object.getOwnPropertyNames(p)) {
    if (key === 'constructor') continue
    const d = Object.getOwnPropertyDescriptor(p, key)
    // `d.value` is a descriptor's own `any`: a function, checked here, wrapped as it is.
    const fn: unknown = d?.value
    if (!d || !isFunction(fn) || !d.configurable || wrapped.has(fn)) continue
    Object.defineProperty(p, key, { ...d, value: method(fn, key) })
  }
}

/** One call of a builder method: `run` is the method as eess wrote it, `args` what it was given. */
function stepCall(self: unknown, name: string, args: unknown[], run: () => unknown): unknown {
  if (depth === 0 && isObj(self)) headRecorded(self, { name, args })
  if (depth === 0 && name === 'violations') {
    const receipt = replayed()
    if (receipt !== NOT_REPLAYED) return receipt
    if (expanding !== undefined && isObj(self)) {
      presetReceipts(expanding, false)
      expanding.rules.built(expanding.args, self)
    }
  }
  if (
    depth === 0 &&
    ELEMENT_CALLS.has(name) &&
    !(
      name === 'select' &&
      isObj(self) &&
      kernelKind(self) === 'rule' &&
      dialectOf(self) === undefined &&
      !collectors.some((c) => c.owns(self))
    )
  )
    jsAnswered(`${name}()`, self)
  if (depth > 0 || TERMINALS.has(name)) {
    depth++
    try {
      const r: unknown = run()
      return r
    } catch (error) {
      throw unwrapped(error)
    } finally {
      depth--
    }
  }
  depth++
  let out: unknown
  try {
    out = run()
  } catch (error) {
    throw unwrapped(error)
  } finally {
    depth--
  }
  if (isObj(self) && isObj(out)) {
    // As they are: a recipe that waits on its preset's expansion keeps waiting (finding 4930).
    let base = recipes.held(self)
    if (base === undefined) {
      base = [
        {
          name: '(built outside the recorder)',
          args: [],
          unrecorded: classNameOf(self) ?? 'object',
        },
      ]
      recipes.set(self, base)
    }
    if (out === self) base.push({ name, args })
    else if (!recipes.has(out) && !args.includes(out)) {
      const steps = [...base, { name, args }]
      recipes.set(out, steps)
      waitsAs(base, steps)
    }
  }
  return out
}

/** `fn`, each call of it answered by `call` (with `run`, the call as made), marked as the recorder's. */
function proxied<F extends (...a: never[]) => unknown>(
  fn: F,
  call: (self: unknown, args: unknown[], run: () => unknown) => unknown,
): F {
  const proxy = new Proxy(fn, {
    apply(target, self: unknown, args: unknown[]) {
      return call(self, args, () => {
        const r: unknown = Reflect.apply(target, self, args)
        return r
      })
    },
  })
  wrapped.set(proxy, true)
  return proxy
}

/** An exported value that is not a function (a predicate constant): named as its entry exports it. */
export function named<T>(name: string, from: string, value: T): T {
  // A pattern exported as a value (`STUB_PATTERNS`) is data, written as the pattern it is.
  if (isObj(value) && !recipes.has(value) && !Array.isArray(value) && !(value instanceof RegExp))
    recipes.set(value, [{ name, from, args: [] }])
  return value
}

/** The handle a request on this depth goes to: a corpus is held per handle. */
export function currentHandle(): object {
  return engine()
}

/**
 * Whether what is made now is made by the caller, not by eess inside a recorded entry, method or
 * terminal: a builder records its own plan as it is made only then (ADR-025 clause 2, finding
 * 4590). An entry's wrapper records what it returns as its call; what eess makes inside one (a
 * preset's rules) is eess's own, whose functions are not the caller's.
 */
export function outsideRecorded(): boolean {
  return depth === 0 && entered === 0
}

/** Run `fn` as eess itself: nothing it calls is recorded. */
export function unrecorded<T>(fn: () => T): T {
  depth++
  try {
    return fn()
  } finally {
    depth--
  }
}

// ─── The rule as data (the recorder's `eess-conformance/1` values) ──

export interface PlanContext {
  opaque: string[]
  unrecorded: string[]
  /** Values a dialect names by reference (a corpus), with how it names them. */
  refer?: (value: object) => Record<string, unknown> | undefined
}

export function toPlan(value: unknown, ctx: PlanContext, level = 0): unknown {
  if (value === null || value === undefined) return null
  if (typeof value === 'string' || typeof value === 'boolean') return value
  if (typeof value === 'number')
    return Number.isFinite(value)
      ? value
      : (ctx.opaque.push(String(value)), { opaque: String(value) })
  if (level > 14) {
    ctx.opaque.push('a value nested too deep')
    return { opaque: 'too deep' }
  }
  if (typeof value === 'bigint' || typeof value === 'symbol') {
    ctx.opaque.push(typeof value)
    return { opaque: typeof value }
  }
  const obj: object = value
  const named = ctx.refer?.(obj)
  if (named !== undefined) return named
  const steps = recipes.get(obj)
  if (steps !== undefined) return { chain: chainToPlan(steps, ctx, level) }
  if (typeof value === 'function') {
    ctx.opaque.push('a hand-written function')
    return { opaque: 'function', source: sourceOf(value) }
  }
  if (value instanceof RegExp) return { regex: value.source, flags: value.flags }
  if (value instanceof Set) return { set: [...value].map((v) => toPlan(v, ctx, level + 1)) }
  if (value instanceof Map)
    return {
      map: [...value].map(([k, v]) => [toPlan(k, ctx, level + 1), toPlan(v, ctx, level + 1)]),
    }
  if (Array.isArray(value)) return value.map((v) => toPlan(v, ctx, level + 1))
  const proto = protoOf(value)
  if (proto !== Object.prototype && proto !== null) {
    const what = `an instance of ${classNameOf(value) ?? 'a class'} made outside the recorded entry points`
    ctx.opaque.push(what)
    return { opaque: what }
  }
  const entries = Object.entries(value)
  const unplanned = (v: unknown): boolean => typeof v === 'function' && !recipes.has(v)
  const fns = entries.filter(([, v]) => unplanned(v))
  if (fns.length > 0) {
    ctx.opaque.push('a hand-written function')
    return {
      opaque: 'object with functions',
      members: fns.map(([k]) => k),
      data: Object.fromEntries(
        entries.filter(([, v]) => !unplanned(v)).map(([k, v]) => [k, toPlan(v, ctx, level + 1)]),
      ),
      sources: Object.fromEntries(fns.map(([k, v]) => [k, sourceOf(v)])),
    }
  }
  return Object.fromEntries(entries.map(([k, v]) => [k, toPlan(v, ctx, level + 1)]))
}

export function chainToPlan(steps: readonly Step[], ctx: PlanContext, level = 0): unknown[] {
  return steps.map((s) => {
    if (s.unrecorded !== undefined) {
      ctx.unrecorded.push(s.unrecorded)
      return { name: s.name, opaque: s.unrecorded }
    }
    return {
      name: s.name,
      ...(s.from !== undefined ? { from: s.from } : {}),
      args: argsFromHere(s).map((a) => toPlan(a, ctx, level + 1)),
    }
  })
}

function sourceOf(fn: unknown): string | null {
  try {
    const text = Function.prototype.toString.call(fn)
    return text.length <= 4000 ? text : text.slice(0, 4000) + '…'
  } catch (error) {
    void error // deliberate: a value with no source text is sent without one
    return null
  }
}

// ─── The answer, as a receipt ────────────────────────────────────

/**
 * A native finding (the kernel's serde form, or the recorder's form with `null` for absent) as the
 * JavaScript `ArchViolation`, in the key order of the dialect's own constructor (`withFix`: eess-md's
 * `mdViolation`, which carries `fix` before `codeFrame`).
 */
export function violationOf(f: Record<string, unknown>, withFix = false): ArchViolation {
  // An answer that names the object's keys (`keys`, findings 4496 and 4501: eess-ts's findings, an
  // adopter's condition's through eess-md's callback) is written with exactly those, in that order,
  // `null` as `undefined`: the object eess's own constructor makes, which a test runner prints.
  if (Array.isArray(f['keys'])) {
    const keyed: Record<string, unknown> = {}
    // A member the engine tags `{ $null: true }` is `null` (a hand-written predicate's cause, finding 5711).
    for (const k of arrayOf(f['keys']).map(String))
      keyed[k] = f[k] === null ? undefined : isNullTag(f[k]) ? null : f[k]
    if (f['bypassFilters'] === true && !('bypassFilters' in keyed)) keyed['bypassFilters'] = true
    return asViolation(keyed)
  }
  // eess-md's answer has every member its constructor writes (`null` where it has none) and leaves
  // out what the constructor never writes (an unread finding's `because`, `docs`, `codeFrame`, `fix`):
  // a key is written exactly when the answer has it (finding 4326). eess-ts's answer leaves out what
  // is absent, and its findings carry the five optional keys, as step 6 built them.
  const u = (x: unknown): unknown => (x === null ? undefined : x)
  const has = (k: string): boolean => (withFix ? k in f : true)
  const v: Record<string, unknown> = { rule: f['rule'] }
  if (has('ruleId')) v['ruleId'] = u(f['ruleId'])
  v['element'] = f['element']
  v['file'] = f['file'] ?? ''
  v['line'] = f['line'] ?? 0
  v['message'] = f['message']
  for (const k of ['because', 'suggestion', 'docs', ...(withFix ? ['fix'] : []), 'codeFrame'])
    if (has(k)) v[k] = u(f[k])
  for (const k of [
    'relatedFiles',
    'identity',
    'measured',
    'measuredUnit',
    'severity',
    ...(withFix ? [] : ['fix']),
  ]) {
    if (f[k] !== undefined && f[k] !== null) v[k] = f[k]
  }
  if (f['bypassFilters'] === true) v['bypassFilters'] = true
  return asViolation(v)
}

/** The engine's tag for a member that is `null`, where its `null` is `undefined`. */
function isNullTag(v: unknown): boolean {
  return (
    typeof v === 'object' &&
    v !== null &&
    Reflect.get(v, '$null') === true &&
    Object.keys(v).length === 1
  )
}

/** The evidence an answer carries (`examined`, and each flag it says), as the kernel's constructor takes it. */
function evidenceOf(r: Record<string, unknown>): Evidence {
  return {
    examined: typeof r['examined'] === 'number' ? r['examined'] : 0,
    ...(r['sourceEmpty'] === true ? { sourceEmpty: true } : {}),
    ...(r['declaredEmpty'] === true ? { declaredEmpty: true } : {}),
    ...(r['notRun'] === true ? { notRun: true } : {}),
    ...(typeof r['deadGlob'] === 'string' ? { deadGlob: r['deadGlob'] } : {}),
    ...(typeof r['undecided'] === 'number' && r['undecided'] > 0
      ? { undecided: r['undecided'] }
      : {}),
    declaredMissing: declaredMissingOf(r['declaredMissing']),
    looked: lookedOf(r['looked']),
  }
}

/** What the rules of an answer declare missing, as the engine lists it; none where it lists none. */
export function declaredMissingOf(listed: unknown): readonly DeclaredMissing[] {
  return arrayOf(listed)
    .filter(isRecord)
    .map((one) => ({
      rule: String(one['rule']),
      ...(typeof one['ruleId'] === 'string' ? { ruleId: one['ruleId'] } : {}),
      examined: typeof one['examined'] === 'number' ? one['examined'] : 0,
      missing: stringsOf(one['missing']),
    }))
}

/** How much each rule of an answer looked at, as the engine lists it; none where it lists none. */
export function lookedOf(listed: unknown): readonly LookedAt[] {
  return arrayOf(listed)
    .filter(isRecord)
    .map((one) => ({
      rule: String(one['rule']),
      ...(typeof one['ruleId'] === 'string' ? { ruleId: one['ruleId'] } : {}),
      examined: typeof one['examined'] === 'number' ? one['examined'] : 0,
      ...(typeof one['of'] === 'number' ? { of: one['of'] } : {}),
      unit: String(one['unit']),
      ...sidesOf(one['sides']),
      ...(typeof one['project'] === 'string' ? { project: one['project'] } : {}),
      ...(isRecord(one['declaredMissing'])
        ? { declaredMissing: countsOf(one['declaredMissing']) }
        : {}),
    }))
}

/** How many each side of a rule that compares two holds; no member for a rule that compares none. */
function sidesOf(listed: unknown): Pick<LookedAt, 'sides'> {
  const sides = arrayOf(listed)
    .filter(isRecord)
    .map((side) => ({ label: String(side['label']), count: Number(side['count']) }))
  return sides.length === 0 ? {} : { sides }
}

/** The members of `counts` that are numbers. */
function countsOf(counts: Record<string, unknown>): Record<string, number> {
  const numbers = Object.entries(counts).flatMap(([name, count]) =>
    typeof count === 'number' ? [[name, count] as const] : [],
  )
  return Object.fromEntries(numbers)
}

/** The engine's receipt, through the kernel's one constructor (clause 4). */
export function receiptOf(r: Record<string, unknown>, withFix = false): CollectResult {
  const violations = arrayOf(r['violations'])
    .filter(isRecord)
    .map((f) => violationOf(f, withFix))
  // A receipt's answer is not read for `notRun`, as before.
  return collectResult(violations, { ...evidenceOf(r), notRun: false })
}

/**
 * The receipt of a dialect's answer that names its findings `findings` (eess-md's, eess-gherkin's,
 * eess-mermaid's), with the evidence {@link receiptOf} reads of it.
 */
export function findingsReceiptOf(answer: Record<string, unknown>, withFix = false): CollectResult {
  const receipt = receiptOf({ ...answer, violations: answer['findings'] }, withFix)
  if (Array.isArray(answer['waiverFiles'])) waiverFiles.set(receipt, answer['waiverFiles'])
  return receipt
}

/**
 * The files of the project that hold a waiver of the rule a receipt is of, as the engine that judged
 * the rule names them (`waiverFiles`, eess-md's): handed on, unread, to the kernel's terminal, which
 * has the receipt and no project and finds there each waiver that waives nothing (ADR-028 clause 2).
 * Each is a path, or `{ file, examined: false }` where the rule examined nothing of it (clause 7).
 */
const waiverFiles = new WeakMap<object, readonly unknown[]>()

// ─── Dialects whose kernel terminals are answered natively ───────

const collectors: {
  owns: (builder: object) => boolean
  collect: (builder: object) => CollectResult
}[] = []

/** A dialect whose builders run on the kernel's terminals routes their evidence to the engine. */
export function registerNativeCollector(
  owns: (builder: object) => boolean,
  collect: (builder: object) => CollectResult,
): void {
  collectors.push({ owns, collect })
}

/** The engine's evidenced receipt for a builder of a registered dialect, or `undefined`. */
export function nativeEvidenced(builder: object): CollectResult {
  for (const c of collectors) {
    if (!c.owns(builder)) continue
    const receipt = c.collect(builder)
    nativeReceipts.set(receipt, true)
    return receipt
  }
  // No dialect's engine owns it: the kernel judges it (its own `correspondence()`, a builder
  // extending `RuleBuilder`/`TerminalBuilder` outside eess), or it is refused by name. Never a
  // JavaScript answer (finding 4630).
  return kernelEvidenced(builder)
}

/**
 * A builder's own `collectViolations()` where eess's engine judges the rule (finding 5201): eess's
 * builders judge nothing in JavaScript, so it is never called; were it called, it refuses by name.
 */
export function judgedByTheEngine(builder: object): never {
  return decline(
    'eess',
    subjectOfBuilder(builder),
    'rule-kind-not-ported',
    `${classOf(builder)}.collectViolations() is the native engine's: eess judges the rule there, never in JavaScript`,
  )
}

// ─── The kernel's own rules over the host's elements (finding 4630) ──

/** The kernel's builder classes, registered by their modules (no import here: a cycle). */
interface KernelClasses {
  rule?: abstract new (...a: never[]) => object
  terminal?: abstract new (...a: never[]) => object
  correspondence?: abstract new (...a: never[]) => object
}
const kernelClasses: KernelClasses = {}
export function registerKernelBuilders(classes: KernelClasses): void {
  Object.assign(kernelClasses, classes)
}

/** A builder's member, read and called as its class has it (protected members are the kernel's). */
const call = (b: object, name: string, ...args: unknown[]): unknown =>
  unrecorded(() => {
    const f = member(b, name)
    if (typeof f !== 'function')
      throw new TypeError(`${classNameOf(b) ?? 'builder'}.${name} is not a function`)
    const out: unknown = Reflect.apply(f, b, args)
    return out
  })
/** `name()` of `o`, called on `o`, if `o` has it; `undefined` otherwise. */
export const callIf = (o: unknown, name: string, ...args: unknown[]): unknown => {
  const f = member(o, name)
  if (typeof f !== 'function') return undefined
  const out: unknown = Reflect.apply(f, o, args)
  return out
}
const overrides = (
  b: object,
  base: abstract new (...a: never[]) => object,
  name: string,
): boolean => member(b, name) !== member(base.prototype, name)

type KernelKind = 'rule' | 'collected' | 'correspondence'
/** How the kernel judges `builder`: by its own `collectViolations()`, or the builder's, called back. */
function kernelKind(builder: object): KernelKind | undefined {
  const { rule, terminal, correspondence } = kernelClasses
  for (const [base, kind] of [
    [correspondence, 'correspondence'],
    [rule, 'rule'],
  ] as const) {
    if (base !== undefined && builder instanceof base)
      return overrides(builder, base, 'collectViolations') ? 'collected' : kind
  }
  return terminal !== undefined && builder instanceof terminal ? 'collected' : undefined
}

/**
 * Each dialect package's builder classes on the kernel's builders, registered by the dialect beside
 * its collector (finding 4633): a builder of one is that dialect's whoever made it and however.
 */
const dialectClasses: { from: string; classes: (abstract new (...a: never[]) => object)[] }[] = []
export function registerDialectBuilders(
  from: string,
  ...classes: (abstract new (...a: never[]) => object)[]
): void {
  dialectClasses.push({ from, classes })
}

/**
 * The dialect package a builder is of, when it is not the kernel: by its class (one a dialect
 * registered), else by where its recorded chain begins. Never judged by the kernel as a stranger.
 */
function dialectOf(builder: object): string | undefined {
  const by = dialectClasses.find((d) => d.classes.some((c) => builder instanceof c))
  if (by !== undefined) return by.from
  const from = recipes.get(builder)?.[0]?.from
  return from === undefined || from === '@nielspeter/eess' ? undefined : from
}

function classOf(builder: object): string {
  return classNameOf(builder) ?? 'builder'
}

/** A builder's facts and declaration, as every kernel rule's plan carries them. */
function factsOf(
  builder: object,
  base: abstract new (...a: never[]) => object,
  hooks: Record<string, string>,
): Record<string, unknown> {
  const meta = member(builder, '_metadata')
  return {
    class: classOf(builder),
    // Asked for where a finding of the rule's own needs it (`facts.describeRule()`, finding 6202).
    describe: { ask: true },
    reason: member(builder, '_reason'),
    id: member(meta, 'id'),
    suggestion: member(meta, 'suggestion'),
    docs: member(meta, 'docs'),
    expectEmpty: member(builder, '_expectEmpty'),
    hooks: Object.entries(hooks)
      .filter(([, method]) => overrides(builder, base, method))
      .map(([hook]) => hook),
  }
}

/** `describeRule()`'s `rule` and `id`, called now: what a finding of the rule's own names it by. */
function describedAnswer(builder: object): Record<string, unknown> {
  const described = call(builder, 'describeRule')
  const id = member(described, 'id')
  return { rule: member(described, 'rule'), ...(id !== undefined ? { id } : {}) }
}

const HOOKS = {
  sourceEmpty: 'sourceEmpty',
  deadGlob: 'deadGlobDiagnosis',
  fault: 'cardinalitySelectorFault',
  cardinality: 'assertsCardinality',
}

interface Judging {
  plan: Record<string, unknown>
  elements?: unknown[]
  answer: (
    call: Record<string, unknown>,
    returned: ArchViolation[],
    reads: ReadAt[],
  ) => Record<string, unknown>
}

/**
 * The findings one call back returned, read there (finding 6184): which of the host's findings
 * they are (`from`, `n`), their columns as a terminal reads them ({@link plainFindings};
 * `undefined` where they are not plain), and at which call back they were read ({@link calledBack}).
 */
interface ReadAt {
  from: number
  n: number
  columns: Record<string, unknown> | undefined
  at: number
}

/** The kernel rule `builder` is, as a plan and the host its functions are called back on. */
function judgingOf(builder: object, kind: KernelKind, select = false): Judging {
  const { rule, terminal, correspondence } = kernelClasses
  if (kind === 'correspondence' && correspondence !== undefined)
    return correspondenceJudging(builder, correspondence)
  if (kind === 'collected') {
    const base =
      [correspondence, rule, terminal].find((k) => k !== undefined && builder instanceof k) ??
      Object
    return {
      plan: {
        kind,
        ...factsOf(builder, base, { fault: HOOKS.fault, cardinality: HOOKS.cardinality }),
      },
      answer: (c, returned, reads) => {
        if (c['call'] === 'hook') return hookAnswer(builder, c)
        if (c['call'] === 'describe') return describedAnswer(builder)
        const collected = call(builder, 'collectViolations')
        const r = arrayOf(collected).filter(isRecord).map(asViolation)
        const from = returned.length
        const examined = member(collected, 'examined')
        const ev = (k: string): unknown => member(collected, k)
        // Read once, here, as a terminal reads them, and pushed one at a time (finding 6184); the
        // evidence read after them must run nothing of the caller's for that reading to stand at
        // the terminal.
        const columns = plainFindings(r, returned)
        const evidenceRead = EVIDENCE.every((k) => readsNoCode(collected, k))
        reads.push({
          from,
          n: r.length,
          columns: evidenceRead ? columns : undefined,
          at: calledBack,
        })
        return {
          // Plain findings, of which the kernel reads nothing here, as their count (finding 6184).
          ...(columns !== undefined
            ? { plain: r.length }
            : { violations: [...r], keys: r.map((v) => Object.keys(v)) }),
          evidence:
            typeof examined === 'number'
              ? {
                  examined,
                  sourceEmpty: ev('sourceEmpty'),
                  declaredEmpty: ev('declaredEmpty'),
                  notRun: ev('notRun'),
                  deadGlob: ev('deadGlob'),
                  undecided: ev('undecided'),
                  declaredMissing: ev('declaredMissing'),
                  looked: ev('looked'),
                }
              : null,
        }
      },
    }
  }
  const base = rule ?? Object
  // By index, as the kernel names them back.
  const predicates = arrayOf(member(builder, '_predicates'))
  const conditions = arrayOf(member(builder, '_conditions'))
  const elements = arrayOf(call(builder, 'getElements'))
  const own = (name: string): boolean => overrides(builder, base, name)
  // A context the builder makes itself is its own object; the kernel's is made here once, in
  // `conditionContextFrom`'s key order, from what the kernel says it is.
  const made = own('buildConditionContext') ? call(builder, 'buildConditionContext') : undefined
  const overriddenContext = isRecord(made) ? made : undefined
  let context: Record<string, unknown> | undefined = overriddenContext
  const plan: Record<string, unknown> = {
    kind,
    ...factsOf(builder, base, HOOKS),
    elements: elements.length,
    predicates: predicates.map((p) => ({ description: member(p, 'description') })),
    conditions: conditions.map((c) => ({
      description: member(c, 'description'),
      cardinality: isObj(c) && assertsCardinality(c),
    })),
    reachedShould: member(builder, '_reachedShould') === true,
    misplaced: member(builder, '_misplaced'),
    ...(own('assertsSomething') ? { assertsSomething: call(builder, 'assertsSomething') } : {}),
    ...(own('assertionAdvice') ? { advice: call(builder, 'assertionAdvice') } : {}),
    ...(overriddenContext !== undefined ? { context: overriddenContext } : {}),
    ...(select ? { select: true } : {}),
  }
  const at = (c: Record<string, unknown>): unknown[] =>
    numbersOf(c['elements']).map((i) => elements[i])
  return {
    plan,
    elements,
    answer: (c, returned, reads) => {
      switch (c['call']) {
        case 'select': {
          // The selection, the kernel's evaluation of the predicates (`partition`, finding 5586).
          const { admitted, undecided } = partitionPlaces(elements, predicates)
          return {
            admitted,
            undecided: undecided.map((u) => ({
              file: member(u, 'file'),
              line: member(u, 'line'),
              element: member(u, 'element'),
              message: member(u, 'message'),
            })),
          }
        }
        case 'evaluate': {
          const condition = conditions[Number(c['fn'])]
          if (condition === undefined)
            return { threw: 'the kernel named a condition this rule does not hold' }
          if (context === undefined) {
            const k = recordOf(c['context'])
            context = {
              rule: k['rule'],
              because: k['because'],
              ruleId: k['ruleId'],
              suggestion: k['suggestion'],
              docs: k['docs'],
            }
          }
          const found = arrayOf(callIf(condition, 'evaluate', at(c), context))
          const from = returned.length
          // Plain findings, of which the kernel reads nothing here, as their count, read once, here,
          // as a terminal reads them (finding 6184).
          const columns = plainFindings(found, returned)
          reads.push({ from, n: found.length, columns, at: calledBack })
          if (columns !== undefined) return { plain: found.length }
          return { violations: found, keys: found.map((v) => (isRecord(v) ? Object.keys(v) : [])) }
        }
        case 'hook':
          return hookAnswer(builder, c)
        case 'describe':
          return describedAnswer(builder)
      }
      return { threw: `the kernel asked a ${String(c['call'])} this rule does not answer` }
    },
  }
}

// ─── Dialects whose rules judge a list of elements (eess-gherkin's scenarios, eess-mermaid's classes) ───

/** The rule's id, as the builder describes it, or `(no id)`; a description that throws names no id. */
export function dialectSubject(builder: object): string {
  try {
    const id = member(callIf(builder, 'describeRule'), 'id')
    return typeof id === 'string' ? id : '(no id)'
  } catch (error) {
    void error // deliberate: the rule's own description throws again where the rule is reported
    return '(no id)'
  }
}

/** The method call a builder's head is read at (`side(name, source, keyFn)`), where one is. */
export interface HeadCall {
  name: string
  args: unknown[]
}
/** Each builder class whose head the recorder reads from its fields, by its prototype. */
const heads = new Map<object, (builder: object, call?: HeadCall) => Step[] | undefined>()

/**
 * A dialect's builder class whose plan's head the recorder reads from the builder's own fields
 * (`read`: the steps that made it, or `undefined` where its fields do not say) the first time the
 * caller uses one made with `new` (finding 4749), so the class itself records nothing as it is
 * made; its methods record their steps where they are defined (`nativeSteps(Class)`).
 */
export function registerHead(
  cls: { prototype: object },
  read: (builder: object, call?: HeadCall) => Step[] | undefined,
): void {
  heads.set(cls.prototype, read)
}

/**
 * `builder`'s head, read by its nearest class's reader, where it has no plan yet and is used outside
 * a terminal (inside one, eess's own calls are no steps of a plan); `call` is the method it is first
 * used by, for a class whose fields do not hold what its head names.
 */
export function headRecorded(builder: object, call?: HeadCall): void {
  if (recipes.has(builder) || depth > 0) return
  for (
    let p: object | null = protoOf(builder);
    p !== null && p !== Object.prototype;
    p = protoOf(p)
  ) {
    const read = heads.get(p)
    if (read === undefined) continue
    const steps = read(builder, call)
    if (steps !== undefined) recipes.set(builder, steps)
    return
  }
}

/** A builder records how it was made, `name(...args)` of `from`: its plan's head (a builder already recorded keeps its own). */
export function recordHead(builder: object, name: string, from: string, args: unknown[]): void {
  if (recipes.has(builder)) return
  recipes.set(builder, [{ name, from, args }])
}

/**
 * A predicate or condition the adopter wrote: an object with `test` or `evaluate` that is not data. A
 * pattern has a `test` too: it is data, never a host function; and one recorded is the adopter's only
 * where it holds a function itself (`definePredicate(…, fn)` and the like).
 */
export function adopterWrote(v: object): boolean {
  if (v instanceof RegExp || Array.isArray(v)) return false
  if (typeof member(v, 'test') !== 'function' && typeof member(v, 'evaluate') !== 'function')
    return false
  const steps = recipes.get(v)
  return steps === undefined || steps.some((s) => s.args.some((a) => typeof a === 'function'))
}

/**
 * One `rule` request of a dialect whose rules judge a list of elements: the builder's recorded plan,
 * each predicate or condition the adopter wrote named by its id and called back on the elements the
 * engine names by their index in `elements()` (clause 6). Answers the engine's answer (a `threw` the
 * engine says the adopter's code threw, when the host holds no error of its own, is the dialect's to
 * throw); declines by the reason; throws the adopter's own error again.
 */
function dialectJudged(
  asker: Asker,
  builder: object,
  at: { subject: string; tally: string; select: boolean; describe?: boolean },
  elements: () => readonly unknown[],
  noun: string,
): Record<string, unknown> {
  const { subject, tally, select, describe } = at
  const steps = recipes.get(builder)
  if (steps === undefined) {
    return decline(
      tally,
      subject,
      'value-not-data',
      `a ${classNameOf(builder) ?? 'builder'} made outside the recorded entry points`,
    )
  }
  const hosts: object[] = []
  const ctx: PlanContext = {
    opaque: [],
    unrecorded: [],
    refer: (v) => {
      if (!adopterWrote(v) || typeof member(v, 'undecided') === 'function') return undefined
      hosts.push(v)
      // `satisfy()` reads an object with `test` as a predicate wherever it is given.
      const description: unknown = member(v, 'description') ?? ''
      return {
        host: hosts.length - 1,
        description: String(description),
        as: 'test' in v ? 'predicate' : 'condition',
      }
    },
  }
  const plan = { chain: chainToPlan(steps, ctx) }
  if (ctx.unrecorded.length > 0) {
    return decline(
      tally,
      subject,
      'value-not-data',
      `a rule built where the recorder does not reach: ${ctx.unrecorded[0] ?? ''}`,
    )
  }
  if (ctx.opaque.length > 0)
    return decline(tally, subject, 'value-not-data', ctx.opaque[0] ?? 'a value that is not data')
  const { answer, thrown } = askWithHost(
    asker,
    subject,
    {
      op: 'rule',
      plan,
      ...(select ? { select: true } : {}),
      ...(describe === true ? { describe: true } : {}),
    },
    hosts.length === 0 ? undefined : (c) => elementsAnswer(c, hosts, elements(), noun),
  )
  if (typeof answer['threw'] === 'string') {
    if (thrown !== undefined) throw thrown.error
    return answer
  }
  if (answer['judged'] !== true)
    return decline(tally, subject, 'rule-kind-not-ported', String(answer['reason']))
  judged(tally)
  return answer
}

/**
 * eess-gherkin's and eess-mermaid's rules (finding 5956 step 11c), each a `rule` request over the
 * builder's elements ({@link dialectJudged}; `noun` names one in a refusal, `a class this diagram`):
 * the adopter's own error thrown again, and a `threw` the host holds no error for thrown as a
 * {@link NativeHostError}. `collect` is `collectViolations()`, the receipt before the filters, over
 * what `elementsOf(subject)` reads when the engine calls back (what the builder lacks is refused
 * under `subject`); `select` is `.select({ label, identify })`, with `sourceEmpty` where the engine
 * says the source loaded nothing (eess-mermaid's never does, as stock's `sourceEmpty()` never does);
 * `describe` is `describeRule()`, the engine's words and metadata read off the plan (finding 6053).
 */
export function elementRules<E>(asker: Asker, noun: string) {
  const { dialect } = askedOf(asker)
  const judgedBy = (
    builder: object,
    at: { subject: string; tally: string; select: boolean; describe?: boolean },
    elements: () => readonly E[],
  ): Record<string, unknown> => {
    const answer = dialectJudged(asker, builder, at, elements, noun)
    if (typeof answer['threw'] === 'string') throw new NativeHostError(answer['threw'])
    return answer
  }
  return {
    collect(builder: object, elementsOf: (subject: string) => () => readonly E[]): CollectResult {
      const subject = dialectSubject(builder)
      return findingsReceiptOf(
        judgedBy(builder, { subject, tally: dialect, select: false }, elementsOf(subject)),
        true,
      )
    },
    select(
      builder: object,
      elements: () => readonly E[],
      opts: { label: string; identify: (element: E) => ElementInfo },
    ): Selection<E> {
      const tally = `${dialect} select()`
      const answer = judgedBy(builder, { subject: 'select()', tally, select: true }, elements)
      const all = elements()
      const picked = numbersOf(answer['elements']).map((i) => all[i])
      const kept = picked.filter((e): e is E => e !== undefined)
      if (kept.length !== picked.length)
        return decline(
          tally,
          'select()',
          'rule-kind-not-ported',
          `the engine selected ${noun} does not hold`,
        )
      return {
        elements: kept,
        label: opts.label,
        identify: opts.identify,
        ...(answer['sourceEmpty'] === true ? { sourceEmpty: true as const } : {}),
      }
    },
    describe(builder: object): RuleDescription {
      const subject = 'describeRule()'
      const tally = `${dialect} ${subject}`
      const said = recordOf(
        judgedBy(builder, { subject, tally, select: false, describe: true }, () => [])['described'],
      )
      const rule = said['rule']
      if (typeof rule !== 'string')
        return decline(
          tally,
          subject,
          'rule-kind-not-ported',
          'the engine answered describeRule() with no words',
        )
      const text = (k: string): string | undefined =>
        typeof said[k] === 'string' ? said[k] : undefined
      // `ruleDescriptionFrom`'s members, in its order: an absent one is there and `undefined`.
      return {
        rule,
        id: text('id'),
        because: text('because'),
        suggestion: text('suggestion'),
        docs: text('docs'),
        imperative: text('imperative'),
      }
    },
  }
}

/** The engine's call back: the adopter's function, run on the elements by index. */
function elementsAnswer(
  c: Record<string, unknown>,
  hosts: readonly object[],
  all: readonly unknown[],
  noun: string,
): Record<string, unknown> {
  const fn = hosts[Number(c['fn'])]
  if (fn === undefined) return { threw: 'the engine named a function this rule does not hold' }
  const elements = numbersOf(c['elements']).map((i) => all[i])
  if (elements.some((e) => e === undefined))
    return { threw: `the engine named ${noun} does not hold` }
  if (c['call'] === 'test' && typeof member(fn, 'test') === 'function') {
    // `test`'s truthiness, read by the kernel's text (finding 5956's E1).
    const run = predicateRead(fn, 'two')
    if (run !== undefined) return { values: elements.map((e) => run(e)) }
  }
  if (c['call'] === 'evaluate' && typeof member(fn, 'evaluate') === 'function') {
    const violations = arrayOf(callIf(fn, 'evaluate', elements, c['context']))
    // Each finding's own keys, in its order: JSON leaves out a key whose value is `undefined`.
    return {
      violations,
      keys: violations.map((v) => (v !== null && typeof v === 'object' ? Object.keys(v) : [])),
    }
  }
  return { threw: `the engine asked a ${String(c['call'])} of a function that has none` }
}

function hookAnswer(builder: object, c: Record<string, unknown>): Record<string, unknown> {
  const name = String(c['name'])
  const method = Object.entries(HOOKS).find(([hook]) => hook === name)?.[1]
  if (method === undefined) return { threw: `not a hook: ${name}` }
  return { value: call(builder, method) ?? null }
}

/** `correspondence(opts)`: its two sides by index, each function of `opts` called back. */
function correspondenceJudging(
  builder: object,
  base: abstract new (...a: never[]) => object,
): Judging {
  // `opts` as `correspondence(opts)` took it: each side's elements, label and functions, read as
  // they are; each function the caller wrote is called as it wrote it.
  type Side = { elements: readonly unknown[]; label: unknown; sourceEmpty: boolean; raw: unknown }
  const opts = member(builder, 'opts')
  const sideFrom = (raw: unknown): Side => ({
    elements: arrayOf(member(raw, 'elements')),
    label: member(raw, 'label'),
    sourceEmpty: member(raw, 'sourceEmpty') === true,
    raw,
  })
  const o = {
    left: sideFrom(member(opts, 'left')),
    right: sideFrom(member(opts, 'right')),
    keyBy: member(opts, 'keyBy'),
    matchBy: member(opts, 'matchBy'),
    suggest: member(opts, 'suggest'),
  }
  const identify = (side: Side, e: unknown): unknown => callIf(side.raw, 'identify', e)
  const checks = arrayOf(member(builder, '_checks')).map((c) =>
    isObj(c) ? kernelChecks.get(c) : undefined,
  )
  const missing = checks.findIndex((c) => c === undefined)
  if (missing >= 0)
    decline(
      'eess',
      subjectOfBuilder(builder),
      'value-not-data',
      'a correspondence check the kernel did not make',
    )
  const identity = new Map<unknown, number>()
  const ids = (side: Side): number[] =>
    side.elements.map((e) => {
      let id = identity.get(e)
      if (id === undefined) identity.set(e, (id = identity.size))
      return id
    })
  const plan = {
    kind: 'correspondence',
    ...factsOf(builder, base, { cardinality: HOOKS.cardinality }),
    left: { label: o.left.label, ids: ids(o.left), sourceEmpty: o.left.sourceEmpty },
    right: { label: o.right.label, ids: ids(o.right), sourceEmpty: o.right.sourceEmpty },
    matchBy: Boolean(o.matchBy),
    suggest: {
      left: Boolean(member(o.suggest, 'left')),
      right: Boolean(member(o.suggest, 'right')),
    },
    checks: checks.map((c, i) => ({ check: c?.check, direction: c?.direction, fn: i })),
  }
  const sideOf = (c: Record<string, unknown>): Side => (c['side'] === 'left' ? o.left : o.right)
  const at = (c: Record<string, unknown>): unknown[] =>
    numbersOf(c['elements']).map((i) => sideOf(c).elements[i])
  const callOf = (f: unknown, self: unknown, ...args: unknown[]): unknown => {
    if (typeof f !== 'function') return undefined
    const out: unknown = Reflect.apply(f, self, args)
    return out
  }
  return {
    plan,
    answer: (c) => {
      const side = sideOf(c)
      const left = c['side'] === 'left'
      switch (c['call']) {
        case 'identify':
          return { values: at(c).map((e) => identify(side, e)) }
        case 'key': {
          const keyBy = o.keyBy
          const key = (e: unknown): unknown =>
            keyBy === undefined
              ? member(identify(side, e), 'name')
              : typeof keyBy === 'function'
                ? callOf(keyBy, undefined, e)
                : callIf(keyBy, left ? 'left' : 'right', e)
          return { values: at(c).map((e) => key(e)) }
        }
        case 'match': {
          const matchBy = o.matchBy
          if (matchBy === undefined) return { threw: 'no matchBy' }
          const pairs = arrayOf(c['pairs']).map((p) => numbersOf(p))
          // A `matchBy` that is no function is called as nothing, as before; a function's answer is
          // read by its truthiness in the kernel's text (`matchedRead`, finding 5976).
          if (!isPairFunction(matchBy)) return { values: pairs.map(() => false) }
          // What it answered of the pair, kept beside the reading: a function that answers nothing
          // (`undefined`, as one that ends without a `return`; `null`) has not answered, and read as
          // "no match" it left a rule of relations alone green with nothing compared (bug 1076). It
          // is sent as `null`, which the kernel refuses by name; a falsy value is an answer.
          let answered: unknown
          const matched = matchedRead((l: never, r: never): unknown => (answered = matchBy(l, r)))
          return {
            values: pairs.map(([l, r]) => {
              answered = false
              const is = matched(o.left.elements[l ?? -1], o.right.elements[r ?? -1])
              return answered === undefined || answered === null ? null : is
            }),
          }
        }
        case 'suggest': {
          const element = side.elements[Number(c['element'])]
          const other = left ? o.right : o.left
          // Each is called as `correspondence()` calls it: on its own, not as a method of `suggest`.
          const value = callOf(
            member(o.suggest, left ? 'left' : 'right'),
            undefined,
            identify(side, element),
            other.raw,
          )
          return { value: value ?? null }
        }
        case 'relations': {
          const spec = checks[Number(c['fn'])]?.spec
          if (spec === undefined)
            return { threw: 'the kernel named a relation this rule does not hold' }
          // What the function answered, as it is: the kernel knows what a relation is, and refuses an
          // answer of another kind by name. Made a list of here, a text or `null` was an element
          // related to nothing, and the rule passed without it (bug 1077).
          return {
            values: at(c).map((e) => {
              const answered = callOf(member(spec, left ? 'left' : 'right'), undefined, e)
              return answered === undefined ? null : answered
            }),
          }
        }
        case 'hook':
          return hookAnswer(builder, c)
        case 'describe':
          return describedAnswer(builder)
      }
      return { threw: `the kernel asked a ${String(c['call'])} this rule does not answer` }
    },
  }
}

/** What a correspondence's check is, noted when `beComplete()`/`preserveRelations()` makes it. */
const kernelChecks = new WeakMap<
  object,
  { check: 'complete' | 'relations'; direction?: string; spec?: unknown }
>()
export function noteCheck<C extends object>(
  data: { check: 'complete' | 'relations'; direction?: string; spec?: unknown },
  check: C,
): C {
  kernelChecks.set(check, data)
  return check
}

/**
 * What the kernel noted of a correspondence's check (`{ check, direction }`), or `null` for one it
 * did not make: what `correspondenceAssertsCardinality` reads (finding 5956).
 */
export function checkNoted(check: object): Record<string, unknown> | null {
  const noted = kernelChecks.get(check)
  return noted === undefined ? null : { check: noted.check, direction: noted.direction ?? null }
}

function subjectOfBuilder(builder: object): string {
  try {
    const d = call(builder, 'describeRule')
    const named = member(d, 'id') ?? member(d, 'rule')
    return typeof named === 'string' ? named : classOf(builder)
  } catch (error) {
    void error // deliberate: a builder whose describeRule() throws is named by its class
    return classOf(builder)
  }
}

/** One `rule` request of the kernel: its answer, a decline by its reason, or the caller's own throw. */
function kernelJudged(
  builder: object,
  judging: Judging,
  returned: ArchViolation[],
  reads: ReadAt[] = [],
): Record<string, unknown> {
  // Named only where a decline or a fault names it: `describeRule()` is the caller's to override,
  // and stock calls it where its terminal reads it (finding 6202).
  const subject = (): string => subjectOfBuilder(builder)
  const { answer, thrown } = askWithHost(KERNEL, subject, { op: 'rule', plan: judging.plan }, (c) =>
    judging.answer(c, returned, reads),
  )
  if (typeof answer['threw'] === 'string') {
    if (thrown !== undefined) throw thrown.error
    throw new NativeHostError(answer['threw'])
  }
  const config = recordOf(answer['configError'])
  if (typeof config['subject'] === 'string' && typeof config['message'] === 'string')
    throw new ArchConfigError(config['subject'], config['message'])
  if (answer['judged'] !== true)
    return decline('eess', subject(), 'rule-kind-not-ported', String(answer['reason']))
  return answer
}

/** The kernel's evidenced receipt for a builder no dialect owns, or a decline by name. */
function kernelEvidenced(builder: object): CollectResult {
  const kind = kernelKind(builder)
  const dialect = dialectOf(builder)
  if (kind === undefined || dialect !== undefined) {
    return decline(
      'eess',
      subjectOfBuilder(builder),
      'rule-kind-not-ported',
      dialect !== undefined
        ? `a ${classOf(builder)} of ${dialect} that no native engine of that dialect claims`
        : `a ${classOf(builder)}, which is no builder the kernel knows`,
    )
  }
  const returned: ArchViolation[] = []
  const reads: ReadAt[] = []
  const answer = kernelJudged(builder, judgingOf(builder, kind), returned, reads)
  const refs = arrayOf(answer['violations'])
  // The host's own findings, all of them in order (one run, finding 6184), are the list itself.
  const [first] = refs
  const all =
    refs.length === 1 &&
    member(first, 'host') === 0 &&
    (member(first, 'to') ?? 1) === returned.length &&
    member(first, 'violation') === undefined
  const list: ArchViolation[] = all ? returned : []
  for (const r of all ? [] : refs) {
    // The host's own: `{ host }`, or a run of them, `{ host, to }` (finding 6184), pushed one at a
    // time (a spread of a rule's violations throws past V8's limit: bug 0667, finding 6117).
    const host = member(r, 'host')
    if (typeof host === 'number') {
      const to = member(r, 'to')
      for (let i = host; i < (typeof to === 'number' ? to : host + 1); i++) {
        const found = returned[i]
        if (found !== undefined) list.push(found)
      }
      if (typeof to === 'number' || returned[host] !== undefined) continue
    }
    const violation = member(r, 'violation')
    if (isRecord(violation)) list.push(violationOf(violation))
  }
  const receipt = collectResult(list, evidenceOf(recordOf(answer['evidence'])))
  judged('eess')
  nativeReceipts.set(receipt, true)
  const read = readWhole(reads, refs)
  if (read !== undefined) readAtTheCondition.set(receipt, { ...read, builder })
  return receipt
}

/**
 * The columns read where the condition returned the receipt's findings (finding 6184): where one
 * call back returned them all, plain, read last, and the receipt is them, in order, and nothing
 * else (`refs`, the answer's, one run of them or none).
 */
function readWhole(
  reads: readonly ReadAt[],
  refs: readonly unknown[],
): { columns: Record<string, unknown>; at: number } | undefined {
  const [read] = reads
  if (reads.length !== 1 || read === undefined || read.columns === undefined) return undefined
  if (read.at !== calledBack) return undefined
  if (refs.length === 0) return read.n === 0 ? { columns: read.columns, at: read.at } : undefined
  const [ref] = refs
  const host = member(ref, 'host')
  const to = member(ref, 'to')
  const whole =
    refs.length === 1 &&
    member(ref, 'violation') === undefined &&
    host === read.from &&
    (to === undefined ? read.n === 1 : to === read.from + read.n)
  return whole ? { columns: read.columns, at: read.at } : undefined
}

/** The receipts whose findings were read where the condition returned them, and by which builder. */
const readAtTheCondition = new WeakMap<
  object,
  { columns: Record<string, unknown>; at: number; builder: object }
>()

/**
 * The columns of `receipt` read where its condition returned it (finding 6184), where nothing of
 * the caller's can have run since: no call back ({@link calledBack}), and none of what a terminal
 * runs before it reads the findings is the caller's ({@link runsNothingOfTheCaller}). Read once.
 */
function readBefore(
  receipt: readonly ArchViolation[],
  options: CheckOptions | undefined,
): Record<string, unknown> | undefined {
  const read = readAtTheCondition.get(receipt)
  if (read === undefined) return undefined
  readAtTheCondition.delete(receipt)
  if (read.at !== calledBack || !runsNothingOfTheCaller(read.builder, options)) return undefined
  return read.columns
}

/**
 * `collectViolations()` of a correspondence, the kernel's (finding 5291): what its checks collect,
 * before a terminal's evidence gate, each function the caller wrote called back.
 */
export function kernelCollected(builder: object): CollectResult {
  const judging = judgingOf(builder, 'correspondence')
  const returned: ArchViolation[] = []
  const answer = kernelJudged(
    builder,
    { ...judging, plan: { ...judging.plan, collect: true } },
    returned,
  )
  const list = arrayOf(answer['violations']).flatMap((r): ArchViolation[] => {
    const violation = member(r, 'violation')
    return isRecord(violation) ? [violationOf(violation)] : []
  })
  return collectResult(list, evidenceOf(recordOf(answer['evidence'])))
}

/**
 * `RuleBuilder.select()` for a builder no dialect owns (finding 4630): the elements the kernel
 * admits. `undefined` for a builder a dialect owns, whose own `select()` answers it.
 */
export function nativeSelected<T>(
  builder: object,
  opts: { label: string; identify: (element: T) => ElementInfo },
): Selection<T> {
  if (collectors.some((c) => c.owns(builder))) {
    return decline(
      'eess',
      `${classOf(builder)}.select()`,
      'rule-kind-not-ported',
      `select() of a ${classOf(builder)}, whose dialect's engine answers no select()`,
    )
  }
  const kind = kernelKind(builder)
  const dialect = dialectOf(builder)
  if (kind !== 'rule' || dialect !== undefined) {
    return decline(
      'eess',
      'select()',
      'rule-kind-not-ported',
      `select() of a ${classOf(builder)}${dialect !== undefined ? ` of ${dialect}` : ''} that no native engine claims`,
    )
  }
  const judging = judgingOf(builder, kind, true)
  const answer = kernelJudged(builder, judging, [])
  const all = judging.elements ?? []
  const sourceEmpty =
    arrayOf(judging.plan['hooks']).includes('sourceEmpty') && call(builder, 'sourceEmpty') === true
  judged('eess select()')
  return {
    elements: asElements<T>(numbersOf(answer['elements']).map((i) => all[i])),
    label: opts.label,
    identify: opts.identify,
    ...(sourceEmpty ? { sourceEmpty: true as const } : {}),
  }
}

// ─── Reporting: the native kernel filters and reports (ADR-025 clause 1, finding 4285) ──

/**
 * The handle that keeps the run's reporting state (the comment suppressions, the diff notice said,
 * the violations written): what this module's realm would keep in the kernel's module variables.
 * Not one of `handles`, so `clearNative()` (`clearRegisteredCaches`) leaves the run's state alone,
 * as it leaves those variables alone.
 */
let reporter: Handle | undefined
function reporterHandle(): Handle {
  reporter ??= newHandle()
  return reporter
}

/** A write a terminal made: on which stream, and what. */
type Write = [stream: 'stderr' | 'stdout', text: string]
/** A violation of the answer: the receipt's own (`at`, with what the filters stamped), or a new one. */
type Ref =
  | { at: number; to?: number; set?: Record<string, unknown> }
  | { violation: Record<string, unknown> }
interface Done {
  writes: Write[]
  result: { violations: Ref[]; evidence: Record<string, unknown> | null } | null
  threw: {
    violations: Ref[]
    reason: string | null
    evidence: Record<string, unknown> | null
    from?: unknown
  } | null
}

/** One request to the kernel, on the run's handle: its answer line, parsed. A decline throws. */
function kernelAsk(
  subject: Subject,
  request: Record<string, unknown>,
  host?: HostCall,
): Record<string, unknown> {
  // A request asked while the run's handle judges one (the rule's `describeRule()` its terminal
  // calls back, finding 6202) is asked on a handle of its depth: the judging one refuses it.
  const h = reporting === 0 ? reporterHandle() : nestedReporter(reporting)
  reporting++
  try {
    return reported(h, subject, request, host)
  } finally {
    reporting--
  }
}

/** How many of the kernel's requests are being judged, one inside another's call back. */
let reporting = 0
/** The handles a request asked inside another's call back is judged on, by depth. */
const nestedReporters: (Handle | undefined)[] = []
function nestedReporter(depth: number): Handle {
  const kept = nestedReporters[depth]
  if (kept !== undefined) return kept
  const made = newHandle()
  nestedReporters[depth] = made
  return made
}

/** {@link kernelAsk} on `h`: its answer line, read. */
function reported(
  h: Handle,
  subject: Subject,
  request: Record<string, unknown>,
  host?: HostCall,
): Record<string, unknown> {
  const body = requestOf(KERNEL, {
    cwd: process.cwd(),
    env: envOf(),
    stdoutIsTerminal: process.stdout?.isTTY === true,
    // A terminal's writes, and a formatter's report, handed beside the answer line, not escaped
    // into it (finding 6184, bug 0710).
    ...(request['op'] === 'terminal' || isFormatterCall(request) ? { beside: true } : {}),
    ...request,
  })
  const said = stdoutOf(h, judgedOn(h, body, host, false), 'eess', subject, 'reporting')
  return besideRead(said, isFormatterCall(request))
}

/** Whether `request` calls one of eess's exported formatters, whose report is handed beside. */
function isFormatterCall(request: Record<string, unknown>): boolean {
  const fn = request['function']
  return request['op'] === 'call' && typeof fn === 'string' && fn.startsWith('formatViolations')
}

/**
 * An answer line, read, each write whose text was handed beside it (`["stderr", { beside: n }]`,
 * finding 6184) given that text: the next `n` code units after the line's line break; and, where the
 * request asked for it (`valueBeside`: a formatter's call, bug 0710), a value handed beside it
 * (`{ beside: n }`), the units after those. No other answer's value is read as one.
 */
function besideRead(text: string, valueBeside: boolean): Record<string, unknown> {
  const end = text.indexOf('\n')
  const answer = recordOf(JSON.parse(end < 0 ? text : text.slice(0, end)))
  let at = end + 1
  for (const w of arrayOf(answer['writes'])) {
    if (!Array.isArray(w)) continue
    const units = member(w[1], 'beside')
    if (typeof units !== 'number') continue
    w[1] = text.slice(at, at + units)
    at += units
  }
  const units = valueBeside ? member(answer['value'], 'beside') : undefined
  if (typeof units === 'number') answer['value'] = text.slice(at, at + units)
  return answer
}

/**
 * One of the kernel's functions eess exports, called in the native kernel (finding 5201): its
 * value. `host` answers the caller's own functions the kernel calls back (a mask).
 */
export function kernelCall(fn: string, args: readonly unknown[], host?: HostCall): unknown {
  const said = kernelAsk(`${fn}()`, { op: 'call', function: fn, args }, host)
  // What the function wrote (a baseline that is not one, git that could not run), written here.
  if (said['writes'] !== undefined) written(doneOf(said).writes)
  return said['value']
}

/**
 * The caller's own objects a kernel function kept, by their places in what it was handed (finding
 * 5209): as eess's filters hand back the very objects they were given.
 */
export function kernelKept<T>(given: readonly T[], places: unknown): T[] {
  return numbersOf(places).flatMap((i) => {
    const v = given[i]
    return v === undefined ? [] : [v]
  })
}

/**
 * `violations`, the findings of several rules, without those that say a waiver comment waives
 * nothing where one of the rules used it, or one of its id did not judge (ADR-028 clause 7): the
 * kernel's own fold at the end of a run, for a door that hands the findings on and ends none. The
 * kernel is handed the configuration findings, among which both are.
 */
export function kernelWithoutWaiversInUse<T extends ArchViolation>(violations: readonly T[]): T[] {
  const own = violations.filter((v) => v.bypassFilters === true)
  if (own.length === 0) return [...violations]
  const kept = new Set(kernelKept(own, kernelCall('withoutWaiversInUse', [own])))
  return violations.filter((v) => v.bypassFilters !== true || kept.has(v))
}

/**
 * eess's exported formatter `fn` over the caller's own findings (`violations`, or a receipt as
 * `{ violations, evidence }`), each member that is not a primitive held here and written where the
 * kernel's formatter reads it, as stock's formatter writes it there (`memberWrites`, finding 5875);
 * what writing one throws is thrown here.
 */
export function kernelFormatted(fn: string, given: unknown, rest: readonly unknown[]): string {
  const held: unknown[] = []
  // `formatViolations`' `path.relative(options?.cwd ?? process.cwd(), v.file)` (finding 5887): a
  // held `file` is written by the host from the caller's `cwd`; a `cwd` that is no text is the
  // caller's to `path.relative`, so each finding's `file` is then the host's to write.
  const [reason, options] = rest
  const own: unknown = fn === 'formatViolations' ? member(options, 'cwd') : undefined
  const cwd: unknown = own ?? process.cwd()
  const hostsCwd = typeof cwd !== 'string'
  const data = (list: unknown): unknown =>
    Array.isArray(list) ? list.map((v: ArchViolation) => violationData(v, held, hostsCwd)) : list
  const handed =
    isRecord(given) && Array.isArray(given['violations'])
      ? { ...given, violations: data(given['violations']) }
      : data(given)
  const host: HostCall | undefined =
    held.length === 0 && keptFiles.length === 0
      ? undefined
      : (call) =>
          call['call'] === 'write'
            ? memberWrites(held, call, cwd)
            : { threw: `not a call a formatter answers: ${String(call['call'])}` }
  const args = hostsCwd && isRecord(options) ? [reason, { ...options, cwd: null }] : rest
  const said = kernelAsk(`${fn}()`, { op: 'call', function: fn, args: [handed, ...args] }, host)
  const raise = said['raise']
  if (isRecord(raise)) {
    throw raisedOf(raise)
  }
  const value = said['value']
  if (typeof value !== 'string')
    throw new NativeFaultError(`eess-native answered ${fn}() with no text`)
  return value
}

/** Whether `f` is a function a pair is handed to (`matchBy(left, right)`). */
function isPairFunction(f: unknown): f is (left: never, right: never) => unknown {
  return typeof f === 'function'
}

/**
 * `dispatchRule`'s `'warn'` rule over the findings the caller's rule answered (finding 5956): the
 * kernel writes them on stderr as `formatViolations` writes them, each member the host holds
 * written where the formatter reads it (what writing one throws, thrown here before anything is
 * written), and answers the places of those it keeps, the errors whatever the rule's severity.
 */
export function kernelWarned(violations: readonly ArchViolation[]): number[] {
  const held: unknown[] = []
  const handed = violations.map((v) => violationData(v, held))
  const host: HostCall | undefined =
    held.length === 0 && keptFiles.length === 0
      ? undefined
      : (call) =>
          call['call'] === 'write'
            ? memberWrites(held, call)
            : { threw: `not a call a formatter answers: ${String(call['call'])}` }
  const said = kernelAsk(
    'dispatchRule()',
    { op: 'call', function: 'dispatchRule.warn', args: [handed] },
    host,
  )
  const raise = said['raise']
  if (isRecord(raise)) throw raisedOf(raise)
  if (said['writes'] !== undefined) written(doneOf(said).writes)
  return numbersOf(member(said['value'], 'kept'))
}

/** {@link kernelCall} of a function whose value is a text. */
export function kernelText(fn: string, args: readonly unknown[]): string {
  const value = kernelCall(fn, args)
  if (typeof value !== 'string')
    throw new NativeFaultError(`eess-native answered ${fn}() with no text`)
  return value
}

/**
 * {@link kernelCall} of a function whose refusal is the caller's `ArchConfigError`, the kernel's
 * words (finding 5956): its value, or the refusal (`{"error": {"subject", "message"}}`) thrown.
 */
export function kernelDecided(fn: string, args: readonly unknown[]): unknown {
  const value = kernelCall(fn, args)
  const refused = member(value, 'error')
  if (isRecord(refused))
    throw new ArchConfigError(String(refused['subject']), String(refused['message']))
  return value
}

/** {@link kernelDecided} of a function whose value is one of `values`. */
export function kernelOneOf<T>(fn: string, args: readonly unknown[], values: readonly T[]): T {
  const value = kernelDecided(fn, args)
  const one = values.find((v) => v === value)
  if (one === undefined)
    throw new NativeFaultError(`eess-native answered ${fn}() with none of its values`)
  return one
}

/** The violations an answer names: the receipt's own (`at`, with what was stamped), or new ones. */
function refsOf(v: unknown): Ref[] {
  return arrayOf(v).flatMap((r): Ref[] => {
    const at = member(r, 'at')
    const set = member(r, 'set')
    // A run of the receipt's own, `at` to the one before `to` (finding 6184).
    const to = member(r, 'to')
    if (typeof at === 'number')
      return [{ at, ...(typeof to === 'number' ? { to } : {}), ...(isRecord(set) ? { set } : {}) }]
    const violation = member(r, 'violation')
    return isRecord(violation) ? [{ violation }] : []
  })
}

/** A terminal's answer (`Done`), read: its writes, and its result or what it threw. */
function doneOf(a: Record<string, unknown>): Done {
  const writes = arrayOf(a['writes']).flatMap((w): Write[] => {
    const [stream, text] = arrayOf(w)
    return typeof text === 'string' && (stream === 'stderr' || stream === 'stdout')
      ? [[stream, text]]
      : []
  })
  const evidence = (r: Record<string, unknown>): Record<string, unknown> | null =>
    isRecord(r['evidence']) ? r['evidence'] : null
  const result = isRecord(a['result'])
    ? { violations: refsOf(a['result']['violations']), evidence: evidence(a['result']) }
    : null
  const t = a['threw']
  const threw = isRecord(t)
    ? {
        violations: refsOf(t['violations']),
        reason: typeof t['reason'] === 'string' ? t['reason'] : null,
        evidence: evidence(t),
        from: t['from'],
      }
    : null
  return { writes, result, threw }
}

/** A predicate as stock's `judge` and `not()` ask it: its `test`, and its `undecided` if any. */
export interface AskedPredicate {
  test(element: unknown): unknown
  undecided?: (element: unknown) => { readonly length: number } | null | undefined
}

/** Whether a caller's value is an object, which stock asks as a predicate whatever it holds. */
export function isAskedPredicate(v: unknown): v is AskedPredicate {
  return typeof v === 'object' && v !== null
}

/**
 * A hand-written predicate's answer for each element as the context that reads it asks it, for
 * eess-md's and eess-ts's hosts alike (findings 5665, 5712, 5713, 5714, 5738): the kernel's text for
 * the reading (`predicateRead`), fetched once for the elements of one call, which calls the
 * predicate, reads its answer and spreads a value that is not a boolean as stock's code does; a
 * reading the engine did not say is not answered (finding 5738), at the first element. Each cause's
 * four members are handed as the host hands them (`tagged`: eess-md holds them, eess-ts's door names
 * them), a cause that is `null` or `undefined`, which stock's readers throw on or skip, named as such
 * (finding 5711).
 */
export function predicateJudged(
  predicate: AskedPredicate,
  read: unknown,
  tagged: (v: unknown) => unknown,
): (element: unknown) => boolean | unknown[] {
  const run = predicateRead(predicate, read)
  if (run === undefined)
    return () => {
      throw new NativeFaultError(
        `the engine asked a predicate without saying how it reads the answer: ${String(read)}`,
      )
    }
  return (element) => {
    const m = run(element)
    if (typeof m === 'boolean') return m
    return arrayOf(m).map((u) =>
      u === null || u === undefined
        ? { $cause: String(u) }
        : Object.fromEntries(
            ['element', 'file', 'line', 'message'].map((k) => [
              k,
              tagged(Reflect.get(Object(u), k)),
            ]),
          ),
    )
  }
}

/**
 * What the engine says JavaScript threw where the host holds no error of its own (`{ name, message }`:
 * writing a caller's member, findings 5711, 5737, 5759), as JavaScript throws it: a `TypeError`, or
 * the caller's own throw, an error named `Error`.
 */
export function raisedOf(raise: unknown): Error {
  const message = String(member(raise, 'message'))
  return member(raise, 'name') === 'TypeError'
    ? new TypeError(message)
    : new NativeHostError(message)
}

/**
 * What a read or a function the engine answered threw, as eess threw it (findings 5322, 5340, 5341,
 * 5513): a `TypeError`, `JSON.parse`'s `SyntaxError`, Node's `fs` error with its own fields `errno`,
 * `code`, `syscall` and `path`, or else an error named `Error`. A message that holds half of a
 * surrogate pair comes whole as its UTF-16 code units, `units`, which the answer's JSON text cannot
 * carry. One reading for the kernel's baseline and eess-ts's calls (finding 5894). A rule the engine
 * refuses by name comes as the `ArchConfigError` it names, with its `subject` (finding 5560).
 */
export function thrownOf(threw: object): Error {
  const units: unknown = Reflect.get(threw, 'units')
  const message = Array.isArray(units)
    ? String.fromCharCode(...units.map(Number))
    : String(Reflect.get(threw, 'message'))
  const name: unknown = Reflect.get(threw, 'name')
  const subject: unknown = Reflect.get(threw, 'subject')
  if (name === 'ArchConfigError' && typeof subject === 'string')
    return new ArchConfigError(subject, message)
  if (name === 'TypeError') return new TypeError(message)
  if (name === 'SyntaxError') return new SyntaxError(message)
  const fields = ['errno', 'code', 'syscall', 'path'].filter((field) => field in threw)
  const error = fields.length > 0 ? new NativeNodeError(message) : new NativeHostError(message)
  for (const field of fields) Reflect.set(error, field, Reflect.get(threw, field))
  return error
}

/**
 * A value written as stock's template literal writes it (`${v}`: its `toString`, a symbol's throw),
 * whatever it is: the caller's own value, which stock's reader typed as text.
 */
function templated(v: unknown): unknown {
  return Reflect.apply(asTemplate, undefined, [v])
}
const asTemplate = (v: string): string => `${v}`

/** A value written as stock's `v + ''` writes it (its `Symbol.toPrimitive` asked for `default`, else `valueOf`). */
function concatenated(v: unknown): unknown {
  return Reflect.apply(asConcat, undefined, [v])
}
const asConcat = (v: string): string => v + ''

/**
 * What stock's readers write of a member that JSON does not hold as it is (an object, a function, a
 * symbol, a bigint, a number JSON writes as `null`; finding 5737): its template literal (`${v}`,
 * which throws on a symbol), `String(v)` (a line's), and `JSON.stringify` (`json` left out where
 * it leaves the member out; what it throws on a bigint).
 */
export function memberWritten(v: unknown): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  const thrown = (error: unknown): Record<string, unknown> => ({
    name: member(error, 'name'),
    message: member(error, 'message'),
  })
  try {
    out['text'] = templated(v)
  } catch (error) {
    out['threw'] = thrown(error)
  }
  out['string'] = String(v)
  try {
    const json = JSON.stringify(v)
    if (json !== undefined) out['json'] = JSON.parse(json)
  } catch (error) {
    out['jsonThrew'] = thrown(error)
  }
  return out
}

/** Whether JSON holds a finding's member as the host's object holds it. */
const heldAsIs = (v: unknown): boolean =>
  v === null ||
  v === undefined ||
  typeof v === 'string' ||
  typeof v === 'boolean' ||
  (typeof v === 'number' && Number.isFinite(v))

/**
 * A finding as the kernel reads it: one about what a predicate could not judge (`bypassFilters`)
 * with a member JSON does not hold as it is, or any finding with a member that is not a primitive
 * (or a bigint: a hand-written condition's, finding 5863), that member held here (`{ $member: {
 * held } }`, its place in `held`, one place for one value, as stock's `Set` of files keeps it
 * once), which the host writes each time the kernel's filters and report read it (findings 5737,
 * 5758); the kernel's answer names the host's own object by its place.
 */
function violationData(v: ArchViolation, held: unknown[], holdsFile = false): unknown {
  const odd = MEMBERS.filter(
    (k) =>
      (holdsFile && k === 'file') ||
      (v.bypassFilters === true ? !heldAsIs(Reflect.get(v, k)) : holdsValue(Reflect.get(v, k))),
  )
  if (odd.length === 0) return v
  return {
    ...v,
    ...Object.fromEntries(
      odd.map((k) => {
        const value: unknown = Reflect.get(v, k)
        const at = held.indexOf(value)
        const place = at >= 0 ? at : held.push(value) - 1
        // A `file` that is falsy (`0n`): the terminal format reads it as no location (finding 5874).
        return [
          k,
          {
            $member:
              k === 'file'
                ? { held: place, ...(value ? {} : { falsy: true }), ...lookedUp(value) }
                : { held: place },
          },
        ]
      }),
    ),
  }
}
/** A member that is not a primitive, or a bigint: the caller's own value, which the host holds. */
const holdsValue = (v: unknown): boolean =>
  v !== null &&
  (typeof v === 'object' ||
    typeof v === 'function' ||
    typeof v === 'symbol' ||
    typeof v === 'bigint')

/**
 * What the waiver scan's `sourceLookup()(file)` reads for a `file` the host holds (findings 5850,
 * 5864, 5874) is the kernel's, under the realm's registry the request carries (finding 5956): no
 * registry, the disk; one that cannot be read, its refusal around the file's text; else what
 * `isAbsolute(file)` throws for the caller's value, which is Node's to say and is read here. It
 * calls nothing of the caller's.
 */
function lookedUp(file: unknown): Record<string, unknown> {
  try {
    Reflect.apply(absolute, undefined, [file])
    return {}
  } catch (error) {
    return { isAbsolute: { name: member(error, 'name'), message: member(error, 'message') } }
  }
}
/** `isAbsolute(p)` of the registry's lookup, which reads the POSIX form first: what it throws is Node's. */
const absolute = (p: string): boolean => posix.isAbsolute(p)
/**
 * What `isAbsolute` throws for the first `file` of `receipt` that JSON holds as it is and is no text
 * (`undefined`, `null`, a number, a boolean): stock's scan looks it up before any other, and under a
 * registry of this kernel's shape that throws (the kernel says whether it does). Node's to say.
 */
function notAPath(receipt: readonly ArchViolation[]): Record<string, unknown> | undefined {
  for (const v of receipt) {
    const file: unknown = v.file
    if (typeof file === 'string' || (v.bypassFilters === true ? !heldAsIs(file) : holdsValue(file)))
      continue
    const threw = lookedUp(file)['isAbsolute']
    if (isRecord(threw)) return threw
  }
  return undefined
}
const MEMBERS = ['element', 'file', 'line', 'message'] as const

/**
 * A member the host holds, written as each reader of stock writes it, there and then (finding
 * 5758): `{"call": "write", "members": [{ held, as, key? }…], "before"?}` (`before`: what the
 * kernel's terminal wrote before, made here first), each `as` a template literal does
 * (`text`), `String(v)` (`string`), `+` with text (`concat`, `valueOf` first), or `JSON.stringify`
 * as the member `key` of an object (`json`, its `toJSON(key)`); each answer its text, its JSON (or
 * `omitted`), or what it threw, and none after the first that threw.
 */
export function memberWrites(
  held: readonly unknown[],
  call: Record<string, unknown>,
  cwd: unknown = process.cwd(),
): Record<string, unknown> {
  // What the kernel's terminal wrote before its report reads the member, made first (finding 5759).
  written(doneOf({ writes: call['before'] }).writes)
  const values: unknown[] = []
  for (const m of arrayOf(call['members'])) {
    const as = member(m, 'as')
    const kept = member(m, 'kept')
    // A file the run keeps among its comment suppressions (`keep`), or one it kept before (finding 5887).
    const v =
      as !== 'keep' && typeof kept === 'number' ? keptFiles[kept] : held[Number(member(m, 'held'))]
    try {
      if (as === 'keep') {
        keptFiles[Number(kept)] = v
        values.push({ text: '' })
      } else if (as === 'json') {
        const key = String(member(m, 'key'))
        const written: unknown = JSON.parse(JSON.stringify({ [key]: v }))
        values.push(
          isRecord(written) && key in written ? { json: written[key] } : { omitted: true },
        )
      } else if (as === 'read') values.push(readOf(v))
      else if (as === 'within')
        values.push({ within: within(v, Number(member(m, 'from')), Number(member(m, 'to'))) })
      else if (as === 'relative') {
        const text: unknown = Reflect.apply(relative, undefined, [cwd, v])
        values.push({ text })
      } else if (as === 'github') values.push({ text: `${escapeGitHub(v)}` })
      else
        values.push({
          text: as === 'string' ? String(v) : as === 'concat' ? concatenated(v) : templated(v),
        })
    } catch (error) {
      values.push({ threw: { name: member(error, 'name'), message: member(error, 'message') } })
      break
    }
  }
  return { values }
}

/**
 * The `file`s the host holds that the run keeps among its comment suppressions, by the number the
 * kernel keeps each under (finding 5887): stock's `recordCommentSuppression(ruleId, v.file)` keeps
 * the caller's value, which a later JSON report writes by its `toJSON` and the notice by its
 * `toString`. A number is the suppression's place in the kernel's list, so one kept again after a
 * reset replaces the last.
 */
const keptFiles: unknown[] = []

/**
 * The waiver scan's `fs.readFileSync(file, 'utf-8')` of a `file` the host holds where no
 * source-text registry exists (finding 5864): what it throws is discarded, as stock's scan discards
 * it (`text: ''`, no waivers); what it reads is handed over (`read`), the kernel parsing its
 * waivers under the caller's value (finding 5874).
 */
function readOf(file: unknown): Record<string, unknown> {
  let read: unknown
  try {
    read = Reflect.apply(readFileSync, undefined, [file, 'utf-8'])
  } catch (err) {
    // Deliberate discard, as stock's scan discards it (`execute-rule.ts`): an unreadable file
    // simply has no exclusion comments.
    void err
    return { text: '' }
  }
  return { text: '', read: String(read) }
}

/**
 * A block waiver's `violationLine >= comment.line && violationLine <= comment.endLine` of a `line`
 * the host holds (finding 5873): the caller's value compared as stock compares it (its `valueOf`,
 * then its `toString`; a symbol throws).
 */
function within(line: unknown, from: number, to: number): boolean {
  return reachesAsLine(line) && line >= from && line <= to
}
/** Stock's `commentCoversViolation` takes `number`; a caller's value reaches it whatever it is. */
function reachesAsLine(_value: unknown): _value is number {
  return true
}

/** GitHub's `escapeGitHub(text)` of a message the host holds: its own `replace`, as stock calls it (finding 5863). */
function escapeGitHub(text: unknown): string {
  if (!reachesAsText(text)) return ''
  return text.replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A')
}
/** Stock's `escapeGitHub` takes `string`; a caller's value reaches it whatever it is, so its `replace` is called as is. */
function reachesAsText(_value: unknown): _value is string {
  return true
}

/**
 * The findings of `list` as the kernel's columns of a receipt (`{ n, <member>: [...] | { all } }`,
 * finding 6184), where each is a plain object (its prototype `Object`'s or none, no `toJSON`) whose
 * every member `JSON.stringify` writes is what the kernel reads it as (a text; a text or nothing; a
 * line, a whole number from 0 to 2³²−1; a measure; a severity; the related files; each text well
 * formed; `undefined`, which it leaves out, for any of them; any other member
 * one `JSON.stringify` writes as it is or leaves out), and none bypasses the filters: each member
 * read once, in its order, as `JSON.stringify` reads it, so the kernel reads the finding it would
 * have read from the object's JSON. `undefined` where one is not; else `{ n }`, with a column of
 * each member the kernel reads (the fifteen named below) that any finding holds. A column whose every
 * finding's member is one and the same text, number or nothing is kept as that one while it is.
 * Each finding that is an object is pushed onto `returned`, where given, in order.
 */
function plainFindings(
  list: readonly unknown[],
  returned?: ArchViolation[],
): Record<string, unknown> | undefined {
  const n = list.length
  // Each finding that is an object is the host's own, pushed one at a time as it is read (a spread
  // of a rule's violations throws past V8's limit: bug 0667, finding 6117); where one is not plain,
  // the rest are pushed unread.
  const rest = (from: number): undefined => {
    if (returned !== undefined)
      for (let j = from; j < n; j++) {
        const w = list[j]
        if (isRecord(w)) returned.push(asViolation(w))
      }
    return undefined
  }
  const columns: Record<string, Column> = {}
  let i = 0
  const put = (k: string, x: unknown): void => {
    const cell = x ?? null
    const c = columns[k]
    if (c === undefined) {
      // Before `i`, none held it: as `null`, so it is the same for all while `cell` is `null`.
      columns[k] =
        i === 0 || cell === null
          ? { first: cell, upTo: i + 1, cells: undefined }
          : { first: null, upTo: 0, cells: materialised(n, null, 0, cell, i) }
    } else if (c.cells !== undefined) c.cells[i] = cell
    else if (cell === c.first && (c.upTo === i || cell === null)) c.upTo = i + 1
    else c.cells = materialised(n, c.first, c.upTo, cell, i)
  }
  for (; i < n; i++) {
    const v = list[i]
    if (!isRecord(v)) return rest(i + 1)
    returned?.push(asViolation(v))
    const proto: unknown = Object.getPrototypeOf(v)
    if ((proto !== Object.prototype && proto !== null) || typeof v['toJSON'] === 'function')
      return rest(i + 1)
    // `for…in` is the object's own enumerable keys here: its prototype is `Object`'s or none.
    for (const k in v) {
      const x = v[k]
      switch (k) {
        case 'rule':
        case 'element':
        case 'file':
        case 'message':
          // `undefined` is left out, and read as the kernel's default.
          if (x !== undefined && (typeof x !== 'string' || !wellFormed(x))) return rest(i + 1)
          put(k, x)
          break
        case 'ruleId':
        case 'identity':
        case 'measuredUnit':
        case 'because':
        case 'codeFrame':
        case 'suggestion':
        case 'docs':
          if (x !== undefined && x !== null && (typeof x !== 'string' || !wellFormed(x)))
            return rest(i + 1)
          put(k, x)
          break
        case 'line':
          if (
            x !== undefined &&
            (typeof x !== 'number' || !Number.isInteger(x) || x < 0 || x > 0xffffffff)
          )
            return rest(i + 1)
          put(k, x)
          break
        case 'measured':
          if (x !== undefined && x !== null && typeof x !== 'number') return rest(i + 1)
          put(k, x)
          break
        case 'severity':
          if (x !== undefined && x !== null && x !== 'error' && x !== 'warn') return rest(i + 1)
          put(k, x)
          break
        case 'relatedFiles':
          if (x !== undefined && x !== null && !textsOnly(x)) return rest(i + 1)
          put(k, x)
          break
        case 'bypassFilters':
          if (x !== undefined && x !== false) return rest(i + 1)
          break
        default:
          if (typeof x === 'object' ? x !== null : typeof x === 'bigint') return rest(i + 1)
          if (typeof x === 'string' && !wellFormed(x)) return rest(i + 1)
      }
    }
  }
  const out: Record<string, unknown> = { n }
  for (const [k, c] of Object.entries(columns)) {
    // One member every finding holds alike (a rule's sentence, its file) is sent once.
    out[k] =
      c.cells !== undefined
        ? c.cells
        : c.upTo === n || c.first === null
          ? { all: c.first }
          : materialised(n, c.first, c.upTo)
  }
  return out
}

/**
 * A column of {@link plainFindings} as it is read: while every finding before `upTo` holds `first`
 * (a text, a number or `null`; for `null`, every finding before the next), that alone; else `cells`.
 */
interface Column {
  first: unknown
  upTo: number
  cells: unknown[] | undefined
}
/** `n` cells, `first` before `upTo` and `null` after, but the `at`-th, which is `cell`. */
function materialised(n: number, first: unknown, upTo: number, cell?: unknown, at = -1): unknown[] {
  const cells = new Array<unknown>(n).fill(null)
  if (first !== null) cells.fill(first, 0, upTo)
  if (at >= 0) cells[at] = cell
  return cells
}
/** A list of texts only, as the kernel reads `relatedFiles` (a hole is `null` in its JSON). */
function textsOnly(x: unknown): boolean {
  if (!Array.isArray(x)) return false
  for (let i = 0; i < x.length; i++) {
    const f: unknown = x[i]
    if (typeof f !== 'string' || !wellFormed(f)) return false
  }
  return true
}

/**
 * Whether `text` holds no half of a surrogate pair alone, which `JSON.stringify` writes as an escape
 * the kernel reads otherwise (its stand-in): `String.prototype.isWellFormed` (ES2024, past this
 * package's `lib`), else a search for one. A finding with such a text is not plain.
 */
const wellFormed: (text: string) => boolean = (() => {
  const native: unknown = Reflect.get(String.prototype, 'isWellFormed')
  if (typeof native === 'function')
    return (text: string) => Reflect.apply(native, text, []) === true
  return (text: string) => !/\p{Surrogate}/u.test(text)
})()

/**
 * A receipt as the kernel reads it: its violations (where `columns` holds them, a terminal's plain
 * findings, {@link plainFindings}: their count, and the columns the terminal reads when it asks for
 * them, finding 6184), and its evidence (`null`: a bare array).
 */
function receiptData(
  receipt: readonly ArchViolation[],
  held: unknown[],
  columns?: Record<string, unknown>,
): Record<string, unknown> {
  return {
    ...(columns !== undefined
      ? { columns: { n: receipt.length }, ask: true }
      : { violations: receipt.map((v) => violationData(v, held)) }),
    evidence: hasEvidence(receipt)
      ? {
          examined: receipt.examined,
          sourceEmpty: receipt.sourceEmpty,
          declaredEmpty: receipt.declaredEmpty,
          notRun: receipt.notRun,
          deadGlob: receipt.deadGlob,
          undecided: receipt.undecided,
          declaredMissing: receipt.declaredMissing,
          looked: receipt.looked,
        }
      : null,
  }
}

/** What the kernel's answer names, as the host's violations: its own objects, stamped in place. */
const STAMPED = ['ruleId', 'because', 'suggestion', 'docs'] as const
function violationsOf(given: readonly ArchViolation[], refs: readonly Ref[]): ArchViolation[] {
  const out: ArchViolation[] = []
  for (const r of refs) {
    if (!('at' in r)) {
      out.push(violationOf(r.violation))
      continue
    }
    // Stamped in place, as the JavaScript filters stamp the receipt's own objects: each member
    // the kernel set, in the filters' order, by one assignment each (`Object.assign` sets them so).
    const set = r.set
    const stamp: Record<string, unknown> | undefined = set === undefined ? undefined : {}
    if (set !== undefined && stamp !== undefined)
      for (const k of STAMPED) if (k in set) stamp[k] = set[k]
    // One at a time: a spread of a rule's violations throws past V8's limit (bug 0667).
    for (let i = r.at; i < (r.to ?? r.at + 1); i++) {
      const v = given[i]
      if (v === undefined) continue
      if (stamp !== undefined) Object.assign(v, stamp)
      out.push(v)
    }
  }
  return out
}

/**
 * The receipt a native report gated: with the evidence the kernel says it carries. The kernel says
 * none only for a receipt that carried none (a bare array, which the receipt's type refuses and only
 * untyped JavaScript can hand over), and then the list is handed back bare, as it came, typed as the
 * receipt it stands for: written as an overload rather than an `as` (ADR-005).
 */
function gatedOf(
  given: readonly ArchViolation[],
  refs: readonly Ref[],
  evidence: Record<string, unknown> | null,
): CollectResult {
  const list = violationsOf(given, refs)
  return evidence === null ? asReceipt(list) : collectResult(list, evidenceOf(evidence))
}
function asReceipt(list: ArchViolation[]): CollectResult
function asReceipt(list: ArchViolation[]): unknown {
  return list
}

/** Each write a terminal made, made here, in its order (stderr through the kernel's own channel). */
export function written(writes: readonly Write[]): void {
  for (const [stream, text] of writes) {
    if (stream === 'stderr') writeStderr(text)
    else process.stdout.write(text)
  }
}

/** The filter context a terminal hands over (`ExecuteRuleContext`), as data. */
interface FilterContext {
  reason?: string
  metadata?: { id?: string; suggestion?: string; docs?: string }
  exclusions?: (string | RegExp)[]
  silentIndices?: Set<number>
  unstatedIndices?: Set<number> | undefined
  expectAllExcluded?: boolean
  expectEmpty?: boolean
  describe?: () => string
}

function ruleData(ctx: FilterContext): Record<string, unknown> {
  return {
    id: ctx.metadata?.id,
    reason: ctx.reason,
    suggestion: ctx.metadata?.suggestion,
    docs: ctx.metadata?.docs,
    // Asked for where the kernel's filters read it, as stock's do (finding 6202).
    ...(ctx.describe === undefined ? {} : { describe: { ask: true } }),
    exclusions: (ctx.exclusions ?? []).map((p) =>
      typeof p === 'string' ? { text: p } : { regex: p.source, flags: p.flags },
    ),
    silent: [...(ctx.silentIndices ?? [])],
    unstated: [...(ctx.unstatedIndices ?? [])],
    expectAllExcluded: ctx.expectAllExcluded === true,
    ...(ctx.expectEmpty === true ? { expectEmpty: true } : {}),
  }
}

/**
 * A check option as data, or a decline: a `Baseline` and a `DiffFilter` made by eess are handed over
 * by what they hold; any other object with `filterNew`/`filterToChanged` is a hand-written function.
 */
export function optionsData(
  dialect: string,
  subject: Subject,
  options: CheckOptions | undefined,
  baselineOf: (b: unknown) => Record<string, unknown> | undefined,
  callable = false,
): Record<string, unknown> {
  const out: Record<string, unknown> = {}
  if (options?.format !== undefined) out['format'] = options.format
  if (options?.baseline !== undefined) {
    const data = baselineOf(options.baseline)
    if (data === undefined && !callable) {
      decline(
        dialect,
        subjectText(subject),
        'value-not-data',
        'a check option `baseline` that is not a Baseline eess made (a hand-written `filterNew`)',
      )
    }
    // A `filterNew` the caller wrote, called back across the seam (finding 5252).
    out['baseline'] = data ?? { caller: true }
  }
  if (options?.diff !== undefined) {
    if (options.diff instanceof DiffFilter) {
      const diff = options.diff
      out['diff'] = heldData(diff, () => diffHeld(diff))
    } else if (callable) out['diff'] = { caller: true }
    else
      decline(
        dialect,
        subjectText(subject),
        'value-not-data',
        'a check option `diff` that is not a DiffFilter eess made (a hand-written `filterToChanged`)',
      )
  }
  return out
}

/** The kernel's `Baseline` (`withBaseline`), by what it holds. */
function kernelBaseline(b: unknown): Record<string, unknown> | undefined {
  return b instanceof Baseline ? heldData(b, () => baselineHeld(b)) : undefined
}

/**
 * The check options a caller wrote (a `filterNew`, a `filterToChanged` of its own), called back when
 * the kernel's terminal asks (finding 5252): each with the host's own objects, the receipt itself
 * while the kernel says it is still that, and its answer as the places of what it kept in what it
 * was handed. What the caller's function threw is kept, to be thrown where eess's own call threw it.
 */
function callerFilters(
  receipt: ArchViolation[],
  options: CheckOptions | undefined,
): { host: HostCall; threw: () => { error: unknown } | undefined } {
  let threw: { error: unknown } | undefined
  const host: HostCall = (call) => {
    // What the kernel's terminal wrote before it calls the filter back, made first (finding 5850).
    written(doneOf({ writes: call['before'] }).writes)
    const name = call['call']
    // The findings left, stamped in place as eess's filters stamp them; the receipt itself while
    // no filter made a new list of it.
    const listed = violationsOf(receipt, refsOf(call['violations']))
    const handed = call['receipt'] === true ? receipt : listed
    let kept: unknown
    try {
      if (name === 'filterNew' && options?.baseline !== undefined)
        kept = options.baseline.filterNew(handed)
      else if (name === 'filterToChanged' && options?.diff !== undefined)
        kept = options.diff.filterToChanged(handed)
      else return { threw: `not a check option the caller wrote: ${String(name)}` }
    } catch (error) {
      threw = { error }
      throw error
    }
    return {
      kept: arrayOf(kept).map((v) => {
        const at = handed.findIndex((h) => h === v)
        return at >= 0 ? at : { violation: v }
      }),
      same: kept === handed,
    }
  }
  return { host, threw: () => threw }
}

/**
 * The rule's `describe()` the kernel's terminal asks for where its filters read it (`{ call:
 * 'describe', before }`, finding 6202): what the terminal wrote before it made first, then the
 * caller's `describeRule()` called now, as stock's `applyFilters` calls it there. What it throws is
 * kept, to be thrown where eess's own call let it through. Every other call is `host`'s.
 */
function describing(
  ctx: FilterContext,
  host?: HostCall,
): { host: HostCall; threw: () => { error: unknown } | undefined } {
  let threw: { error: unknown } | undefined
  const answer: HostCall = (call) => {
    if (call['call'] !== 'describe')
      return host === undefined
        ? { threw: `not a call this terminal answers: ${String(call['call'])}` }
        : host(call)
    written(doneOf({ writes: call['before'] }).writes)
    try {
      return { value: ctx.describe?.() ?? null }
    } catch (error) {
      threw = { error }
      throw error
    }
  }
  return { host: answer, threw: () => threw }
}

/** Receipts a native engine judged: the only ones a terminal hands the native kernel. */
const nativeReceipts = new WeakMap<object, true>()

/**
 * A terminal's request over `receipt`, asked: what the kernel's terminal did. Each member of its
 * findings the host holds is written when the kernel's report reads it (`memberWrites`, finding
 * 5758); `host` answers the rest of its calls.
 */
function asked(
  subject: Subject,
  receipt: readonly ArchViolation[],
  request: Record<string, unknown>,
  host?: HostCall,
  options?: CheckOptions,
): Done {
  const held: unknown[] = []
  // A terminal's receipt of plain findings, read where its condition returned them where nothing
  // of the caller's ran since, else here, as `JSON.stringify` read them: the columns of the members
  // the terminal reads, handed when it asks for them (finding 6184).
  const read =
    request['op'] === 'terminal'
      ? (readBefore(receipt, options) ?? plainFindings(receipt))
      : undefined
  const data = receiptData(receipt, held, read)
  const columns: HostCall = (call) => {
    if (call['call'] !== 'columns')
      return host === undefined
        ? { threw: `not a call this terminal answers: ${String(call['call'])}` }
        : host(call)
    const asked: Record<string, unknown> = { n: receipt.length }
    for (const name of stringsOf(call['names']))
      if (read !== undefined && name in read) asked[name] = read[name]
    return { columns: asked }
  }
  return doneOf(
    heldAsked(subject, held, { ...request, receipt: data }, read === undefined ? host : columns),
  )
}

/**
 * Whether a terminal runs nothing the caller wrote between its rule's condition and its reading of
 * the findings (finding 6184), so that what the condition returned, read there, is what it would
 * read: `filterContext()` and `describeRule()` are the kernel's own, and what they and the
 * terminal's request read (the builder's fields, its rule's metadata, each predicate's and
 * condition's `description`, each exclusion, the check options) is data, read with no getter, no
 * proxy's trap and no `toString` the caller wrote. Anything else is read again at the terminal.
 */
function runsNothingOfTheCaller(builder: object, options: CheckOptions | undefined): boolean {
  const { rule, terminal } = kernelClasses
  const own = rule !== undefined && builder instanceof rule ? rule : terminal
  if (own === undefined || terminal === undefined) return false
  const kernels = (name: string, base: abstract new (...a: never[]) => object): boolean =>
    member(builder, name) === member(base.prototype, name)
  if (!kernels('describeRule', own) || !kernels('filterContext', terminal)) return false
  if (own === rule && !kernels('buildRuleDescription', own)) return false
  if (!BUILDER_FIELDS.every((k) => readsNoCode(builder, k))) return false
  const meta = member(builder, '_metadata')
  if (meta !== undefined && !METADATA.every((k) => readsNoCode(meta, k))) return false
  for (const field of ['_predicates', '_conditions']) {
    for (const p of arrayOf(member(builder, field))) {
      if (!readsNoCode(p, 'description')) return false
      const d = member(p, 'description')
      if (typeof d === 'object' ? d !== null : typeof d === 'function') return false
    }
  }
  for (const x of arrayOf(member(builder, '_exclusions'))) {
    // A pattern is read by RegExp's own `source` and `flags`: a pattern of RegExp itself, with no
    // member of its own but `lastIndex`.
    if (typeof x === 'string') continue
    if (!isObj(x) || types.isProxy(x) || Object.getPrototypeOf(x) !== RegExp.prototype) return false
    if (Reflect.ownKeys(x).some((k) => k !== 'lastIndex')) return false
  }
  return (
    options === undefined || ['format', 'baseline', 'diff'].every((k) => readsNoCode(options, k))
  )
}

/** The builder's fields a terminal reads before its request. */
const BUILDER_FIELDS = [
  '_reason',
  '_metadata',
  '_exclusions',
  '_silentIndices',
  '_unstatedIndices',
  '_expectAllExcluded',
  '_predicates',
  '_conditions',
]
/** The rule metadata `describeRule()` and a terminal's request read. */
const METADATA = ['id', 'because', 'suggestion', 'docs', 'imperative']
/** The evidence of a receipt a builder's own `collectViolations()` returns, as the host reads it. */
const EVIDENCE = [
  'sourceEmpty',
  'declaredEmpty',
  'notRun',
  'deadGlob',
  'undecided',
  'declaredMissing',
  'looked',
]

/**
 * Whether reading `key` of `o` runs no code: `o` is no proxy, and `key` is absent or a value
 * wherever along its prototypes it is found first.
 */
function readsNoCode(o: unknown, key: string): boolean {
  for (let p: unknown = o; isObj(p); p = Object.getPrototypeOf(p)) {
    if (types.isProxy(p)) return false
    const d = Object.getOwnPropertyDescriptor(p, key)
    if (d !== undefined) return 'value' in d
  }
  return true
}

/**
 * A request whose findings' members the host holds in `held`, asked: the kernel's answer line. Each
 * such member is written when the kernel's report reads it (`memberWrites`, finding 5758); `host`
 * answers the rest of its calls.
 */
function heldAsked(
  subject: Subject,
  held: unknown[],
  request: Record<string, unknown>,
  host?: HostCall,
): Record<string, unknown> {
  // The registered texts the kernel's waiver scan reads, asked for as it needs them (ADR-024).
  const claims = isRecord(request['registry']) && request['registry']['claimed'] !== undefined
  const writing: HostCall | undefined =
    held.length === 0 && keptFiles.length === 0 && !claims
      ? host
      : (call) =>
          call['call'] === 'write'
            ? memberWrites(held, call)
            : call['call'] === 'sourceTexts'
              ? sourceTexts(call)
              : host === undefined
                ? { threw: `not a call this terminal answers: ${String(call['call'])}` }
                : host(call)
  const answer = kernelAsk(subject, request, writing)
  heldBack(answer, held)
  // What JavaScript throws writing the report of a finding's member (`${symbol}`, `JSON.stringify`
  // of a bigint, a caller's `toString` that throws: findings 5737, 5759), thrown here after what the
  // terminal wrote before it, as stock's format throws it before its report is written.
  const raise = answer['raise']
  if (isRecord(raise)) {
    written(doneOf(answer).writes)
    throw raisedOf(raise)
  }
  return answer
}

/**
 * A finding the kernel made whose `file` the host holds (`{ $member: { held } }`: a refusal of a
 * held file's waivers, finding 5874), given the caller's own value back.
 */
function heldBack(answer: Record<string, unknown>, held: readonly unknown[]): void {
  for (const part of [answer['result'], answer['threw']]) {
    if (!isRecord(part)) continue
    for (const r of arrayOf(part['violations'])) {
      const v = member(r, 'violation')
      const file = member(member(v, 'file'), '$member')
      if (isRecord(v) && isRecord(file)) v['file'] = held[Number(file['held'])]
    }
  }
}

function subjectOf(ctx: FilterContext): string {
  return ctx.metadata?.id ?? ctx.describe?.() ?? '(no id)'
}

function terminalRequest(
  terminal: string,
  receipt: readonly ArchViolation[],
  ctx: FilterContext,
  options?: CheckOptions,
): Record<string, unknown> {
  const files = waiverFiles.get(receipt)
  const reads = receipt.length > 0 || (files !== undefined && files.length > 0)
  const registry = reads ? sourceRegistry() : undefined
  const unread = registry === undefined ? undefined : notAPath(receipt)
  return {
    op: 'terminal',
    terminal,
    rule: { ...ruleData(ctx), ...(files === undefined ? {} : { waiverFiles: files }) },
    // The realm's source-text registry (ADR-024): the kernel reads each claimed file's waivers from
    // it, and what looking up a `file` that is no text throws first is Node's (`notAPath`).
    ...(registry === undefined ? {} : { registry }),
    ...(unread === undefined ? {} : { notAPath: unread }),
    ...optionsData('eess', () => subjectOf(ctx), options, kernelBaseline, true),
  }
}

/**
 * `applyFilters(receipt, ctx)` for a receipt a native engine judged: the native kernel's filters,
 * their notices written. The receipt's own violations come back, stamped in place, as the
 * JavaScript filters stamped them. Any receipt the host hands is the native kernel's to filter: no
 * JavaScript filters one (finding 5201).
 */
export function nativeFiltered(
  receipt: readonly ArchViolation[],
  ctx: FilterContext,
): ArchViolation[] {
  const described = describing(ctx)
  let done: Done
  try {
    done = asked(
      () => subjectOf(ctx),
      receipt,
      terminalRequest('violations', receipt, ctx),
      described.host,
    )
  } catch (error) {
    // What the rule's `describe()` threw, thrown as stock's `applyFilters` let it through.
    throw described.threw()?.error ?? error
  }
  written(done.writes)
  countReported('eess violations')
  return violationsOf(receipt, done.result?.violations ?? [])
}

/** What `reportViolations` replays after a native check: the list it gated, and whether it threw. */
interface ReportReplay {
  gated: CollectResult
  threw: boolean
}
let pending: ReportReplay | undefined

/**
 * `executeCheck`/`executeWarn` for a receipt a native engine judged (finding 4285): the native
 * kernel filters, narrows, reports and decides; its writes are made here. What comes back is what the
 * JavaScript holds at its throw: for `check`, the list it reports and throws (none for a pass), the
 * report left for `reportViolations` to replay; for `warn`, the findings it escalates. The
 * JavaScript then throws where it always has, so a failing test's stack is eess's own.
 */
export function nativeExecuted(
  terminal: 'check' | 'warn',
  receipt: ArchViolation[],
  ctx: FilterContext,
  options?: CheckOptions,
): ArchViolation[] {
  const callers = callerFilters(receipt, options)
  const described = describing(ctx, callers.host)
  let done: Done
  try {
    done = asked(
      () => subjectOf(ctx),
      receipt,
      terminalRequest(terminal, receipt, ctx, options),
      described.host,
      options,
    )
  } catch (error) {
    // What a check option the caller wrote, or the rule's `describe()`, threw, thrown as eess's
    // own call let it through.
    throw callers.threw()?.error ?? described.threw()?.error ?? error
  }
  written(done.writes)
  countReported(`eess ${terminal}`)
  const threw = done.threw
  if (threw === null) return []
  const gated = gatedOf(receipt, threw.violations, threw.evidence)
  if (terminal === 'check') {
    pending = { gated, threw: threw.from === 'report' }
  }
  return gated
}

/**
 * `reportViolations(receipt, options)` by the native kernel: the report a native check just made
 * (handed over by `nativeExecuted`), or a new one, written here.
 */
export function nativeReported(
  receipt: CollectResult,
  options: { format?: string; reason?: string },
): ReportReplay {
  const made = pending
  pending = undefined
  if (made !== undefined) return made
  const done = asked('reportViolations', receipt, { op: 'report', ...options })
  written(done.writes)
  countReported('eess report')
  if (done.threw !== null)
    return { gated: gatedOf(receipt, done.threw.violations, done.threw.evidence), threw: true }
  return {
    gated: gatedOf(receipt, done.result?.violations ?? [], done.result?.evidence ?? null),
    threw: false,
  }
}

/**
 * What `finishPreset` replays: the gated receipt (what a `throw` mode throws, when it is not empty)
 * and what a `warn` mode escalates.
 */
interface PresetReplay {
  gated: CollectResult
  escalated: ArchViolation[]
}

/** `finishPreset(receipt, options)` by the native kernel, the report mode read (`undefined`: as above). */
export function nativeFinished(
  receipt: CollectResult,
  options: { report: string; expectEmpty?: boolean; format?: string; reason?: string },
): PresetReplay {
  const done = asked('finishPreset', receipt, { op: 'finish-preset', ...options })
  written(done.writes)
  countReported('eess finishPreset')
  if (done.threw === null) {
    return {
      gated: gatedOf(receipt, done.result?.violations ?? [], done.result?.evidence ?? null),
      escalated: [],
    }
  }
  const list = gatedOf(receipt, done.threw.violations, done.threw.evidence)
  return options.report === 'throw'
    ? { gated: list, escalated: [] }
    : { gated: collectResult([], { examined: 0 }), escalated: list }
}

// ─── A run's end (finding 5956, D2) ──────────────────────────────

/** What a run hands the kernel: the findings' members the host holds, and its own findings. */
interface Handed {
  /** A receipt as the kernel reads it; what reading it throws, thrown as a terminal's would. */
  receipt: (receipt: readonly ArchViolation[]) => Record<string, unknown>
  /** Findings the host made, as the kernel reads them. */
  findings: (list: readonly ArchViolation[]) => unknown
  /** The request that ends the run, asked: its answer line, the caller's filters called back. */
  ask: (
    subject: string,
    request: Record<string, unknown>,
    options: CheckOptions | undefined,
  ) => Record<string, unknown>
  /** The host's own findings, in the order they were handed over: what the kernel's places name. */
  given: ArchViolation[]
}

/**
 * The end of a run that reports once, by the native kernel (`{"op":"run"}`, `kernel/run.rs`): what
 * its rules answered is handed over as they answer it, each finding's members the host holds kept
 * in one list, and one request ends the run. The kernel gates, dedupes, filters and reports, and says
 * what was checked; its writes are made here.
 */
function runHanded(): Handed {
  const held: unknown[] = []
  const given: ArchViolation[] = []
  const receipt = (r: readonly ArchViolation[]): Record<string, unknown> => {
    const data = receiptData(r, held)
    for (const v of r) given.push(v)
    return data
  }
  const ask = (
    subject: string,
    request: Record<string, unknown>,
    options: CheckOptions | undefined,
  ): Record<string, unknown> => {
    const opts = optionsData('eess', subject, options, kernelBaseline, true)
    // A diff the caller wrote is read where its notice reads it: its `size` and `baseBranch`.
    if (isRecord(opts['diff']) && opts['diff']['caller'] === true && options?.diff !== undefined)
      opts['diff'] = { caller: true, size: options.diff.size, baseBranch: options.diff.baseBranch }
    const callers = callerFilters(given, options)
    let answer: Record<string, unknown>
    try {
      answer = heldAsked(subject, held, { op: 'run', ...request, ...opts }, callers.host)
    } catch (error) {
      // What a filter the caller wrote threw, thrown as eess's own call let it through.
      throw callers.threw()?.error ?? error
    }
    written(doneOf(answer).writes)
    countReported(`eess run ${String(request['run'])}`)
    return answer
  }
  return { receipt, findings: (list) => receipt(list)['violations'], ask, given }
}

/**
 * What a rule file or a builder threw, as eess-ts's commands tell it apart (`failureOrViolations`):
 * a rule error's findings (the host's own, `findings`), a misconfigured builder, an `Error`'s
 * message, or any other value as `String` writes it. The findings made of it are the engine's
 * (finding 5988).
 */
export function thrownData(
  error: unknown,
  findings: (list: readonly ArchViolation[]) => unknown,
): Record<string, unknown> {
  if (isArchRuleError(error))
    return { rule: { message: error.message, violations: findings(error.violations) } }
  if (isArchConfigError(error)) {
    const cause = error.cause instanceof Error ? error.cause.message : null
    return { config: { subject: error.subject, message: error.message, cause } }
  }
  if (error instanceof Error) return { error: error.message }
  return { value: String(error) }
}

/** Node's `fs` error the kernel answers (`{"fs": {"message", "code", "syscall", "errno"?, "path"?}}`). */
function nodeErrorOf(fs: Record<string, unknown>): Error {
  const fields: Record<string, unknown> = {}
  for (const k of ['errno', 'code', 'syscall', 'path']) if (fs[k] !== undefined) fields[k] = fs[k]
  return Object.assign(new NativeNodeError(String(fs['message'])), fields)
}

/**
 * eess-ts's commands' rule files, as each finds them, for the kernel's end of the run (`check`,
 * finding 5956's D2; `check --fix` and `baseline`, finding 5988).
 */
export function nativeRuleFiles() {
  const handed = runHanded()
  const files: Record<string, unknown>[] = []
  let builders: unknown[] = []
  const thrown = (error: unknown): Record<string, unknown> => thrownData(error, handed.findings)
  /** The run ended by the kernel: its writes made, what writing a file threw thrown. */
  const ended = (subject: string, request: Record<string, unknown>): Record<string, unknown> => {
    const answer = handed.ask(subject, request, undefined)
    const fs = answer['fs']
    if (isRecord(fs)) throw nodeErrorOf(fs)
    return answer
  }
  return {
    /** A rule file whose loading threw, and whether it wrote findings while it loaded. */
    failed: (file: string, error: unknown, leaked: boolean): void => {
      files.push({ file, threw: thrown(error), leaked })
    },
    /** A rule file that loaded: its builders follow, each a receipt or what running it threw. */
    loaded: (file: string): void => {
      builders = []
      files.push({ file, builders })
    },
    /** A builder's receipt (`builder.violations()`): what reading it throws is thrown here. */
    receipt: (receipt: CollectResult): void => {
      builders.push({ receipt: handed.receipt(receipt) })
    },
    /** What running a builder threw. */
    threw: (error: unknown): void => {
      builders.push({ threw: thrown(error) })
    },
    /**
     * The command's end (`runCheckInner`): every builder's receipt gated and located at its rule
     * file, one option one finding, the baseline, the diff, the report and the summary line, written;
     * what `runCheck` returns (the errors left) and how many findings the report wrote. `filters`:
     * the baseline's file and `--changed`, which a rule file that reported itself escaped.
     */
    finish: (
      format: string,
      started: number,
      options: CheckOptions,
      filters: { baseline: string | undefined; changed: boolean },
    ): { count: number; written: number } => {
      const answer = handed.ask(
        'eess-ts check',
        { run: 'eess-ts', ruleFiles: files, format, started, filters },
        options,
      )
      return { count: Number(answer['count']), written: Number(answer['written']) }
    },
    /** `runFix`'s end (`check --fix`, `--apply`: `write`): what it returns. */
    fix: (write: boolean): number =>
      Number(
        ended('eess-ts check --fix', { run: 'eess-ts-fix', ruleFiles: files, write })['count'],
      ),
    /** `runBaseline`'s end: the baseline written to `output`; what it returns. */
    baseline: (output: string): number =>
      Number(
        ended('eess-ts baseline', { run: 'eess-ts-baseline', ruleFiles: files, output })['code'],
      ),
  }
}

/**
 * eess-ts's `doctor` and `explain` ends, by the kernel (finding 5988): `request` is what the command
 * found (`run: 'eess-ts-doctor' | 'eess-ts-explain'`); what it says is written here, and the exit
 * code answered.
 */
export function nativeCommandEnded(subject: string, request: Record<string, unknown>): number {
  const answer = kernelAsk(subject, { op: 'run', ...request })
  written(doneOf(answer).writes)
  countReported(`eess run ${String(request['run'])}`)
  return Number(answer['code'])
}

/** The ids of the objects whose data the engine holds, each released when its object is collected. */
const heldIds = new WeakMap<object, number>()
/**
 * A hold or a release, on the handle of the current depth of host calls: a value is first held
 * while a run's own handle may be judging (a caller's `filterNew` called back from the end of a run).
 */
function heldAsk(request: Record<string, unknown>): Record<string, unknown> {
  const h = engine()
  const answer = binding().answered(h.judge(requestOf(KERNEL, request)))
  if (typeof answer['declined'] === 'string') {
    decline('eess', 'a held value', answer['declined'], String(answer['detail']))
  }
  if (typeof answer['fault'] === 'string') dropFaulted(h)
  return recordOf(JSON.parse(String(answer['stdout'])))
}
const releasing = new FinalizationRegistry<number>((id) => {
  try {
    heldAsk({ op: 'release', held: id })
  } catch (error) {
    void error // deliberate: a release that fails leaves a value the engine holds, nothing else
  }
})

/**
 * `{"$held": <id>}` for an object whose data every request reads (a baseline, a diff filter;
 * finding 5956, step 13): the data sent to the engine once, the first time, and named after.
 */
export function heldData(o: object, data: () => Record<string, unknown>): Record<string, unknown> {
  let id = heldIds.get(o)
  if (id === undefined) {
    id = Number(heldAsk({ op: 'hold', value: data() })['held'])
    heldIds.set(o, id)
    releasing.register(o, id)
  }
  return { $held: id }
}

/**
 * `checkAll(rules, options)`'s end over the merged receipt, by the kernel: gated, deduped, filtered
 * and reported, what rides the throw left to a caller that aggregates (`aggregating`). Answers the
 * errors it throws (the host's own findings, stamped in place) and how many findings it wrote.
 */
export function nativeCheckAllFinished(
  receipt: CollectResult,
  options: CheckOptions | undefined,
  aggregating: boolean,
): { errors: ArchViolation[]; written: number } {
  const handed = runHanded()
  const data = handed.receipt(receipt)
  const answer = handed.ask(
    'checkAll',
    { run: 'checkAll', receipt: data, format: options?.format, aggregating },
    options,
  )
  const threw = doneOf(answer).threw
  return {
    errors: threw === null ? [] : violationsOf(handed.given, threw.violations),
    written: Number(answer['written']),
  }
}

/**
 * A run that reports each rule as it goes, by the kernel: begun on the handle, each rule file's own
 * finding and each rule's receipt reported as they come, then what was checked said. Each request's
 * writes are made here.
 */
export function nativeReportingRun(format: string) {
  const ask = (request: Record<string, unknown>, handed = runHanded()): Record<string, unknown> =>
    handed.ask('eess-mermaid check', { run: 'eess-mermaid', format, ...request }, undefined)
  ask({ begin: true })
  return {
    /** A finding about the rule file itself (it could not be loaded, or contributed no rules). */
    fileFinding: (file: string, finding: ArchViolation): void => {
      const handed = runHanded()
      const [made] = arrayOf(handed.findings([finding]))
      ask({ file, finding: made }, handed)
    },
    /** One rule's receipt (`builder.violations()`): gated, located at the rule file, reported. */
    rule: (file: string, receipt: CollectResult): void => {
      const handed = runHanded()
      ask({ file, receipt: handed.receipt(receipt) }, handed)
    },
    /** What was checked, said; what `runCheck` returns (the rules that failed, the rule-file findings). */
    finish: (files: number, started: number): number =>
      Number(ask({ finish: { files, started } })['count']),
  }
}

/** The run's reporting state, as the native kernel holds it. */
interface RunState {
  suppressions: { ruleId: string; file: string }[]
  diffNoticed: boolean
  written: number
  untested: {
    rule: string
    subjects: number
    edges: number
    reason: 'no-edges' | 'all-filtered' | 'none-matched'
  }[]
  commentNotice: string | null
  coverageNotice: string | null
  notice: string | null
}

/** Read or change the run's reporting state (`{read}`, `{reset}`, `{record, diffNoticed}`, `{active}`). */
export function nativeRunState(request: Record<string, unknown>): RunState {
  return runStateOf(kernelAsk('the run state', { op: 'state', ...request }))
}

/** The run state as the kernel answers it (`RunState`), read. */
function runStateOf(a: Record<string, unknown>): RunState {
  const text = (v: unknown): string | null => (typeof v === 'string' ? v : null)
  const reasons = ['no-edges', 'all-filtered', 'none-matched'] as const
  return {
    suppressions: arrayOf(a['suppressions']).flatMap((s) => {
      const ruleId = member(s, 'ruleId')
      const file = member(s, 'file')
      return typeof ruleId === 'string' && typeof file === 'string' ? [{ ruleId, file }] : []
    }),
    diffNoticed: a['diffNoticed'] === true,
    written: typeof a['written'] === 'number' ? a['written'] : 0,
    untested: arrayOf(a['untested']).flatMap((u) => {
      const reason = reasons.find((r) => r === member(u, 'reason'))
      const subjects = member(u, 'subjects')
      const edges = member(u, 'edges')
      return reason === undefined || typeof subjects !== 'number' || typeof edges !== 'number'
        ? []
        : [{ rule: String(member(u, 'rule')), subjects, edges, reason }]
    }),
    commentNotice: text(a['commentNotice']),
    coverageNotice: text(a['coverageNotice']),
    notice: text(a['notice']),
  }
}

// ─── applyFixes (finding 4631) ───────────────────────────────────

/** What `applyFixes` returns (`ApplyResult`). */
interface Applied {
  applied: number
  skipped: number
  files: string[]
  descriptions: string[]
}

/**
 * `applyFixes(violations, { write })` by the native kernel: the fixes the violations carry, as data,
 * applied (or, in a dry run, measured) by `apply_fixes.rs`; a file it cannot read or write throws
 * Node's own `fs` error.
 */
export function nativeApplied(
  violations: readonly ArchViolation[],
  opts: { write: boolean },
): Applied {
  const fixes: Record<string, unknown>[] = []
  const whole = (n: unknown): boolean => typeof n === 'number' && Number.isInteger(n) && n >= 0
  for (const v of violations) {
    const f = v.fix
    if (f === undefined) continue
    if (
      typeof f.file !== 'string' ||
      !whole(f.start) ||
      !whole(f.end) ||
      typeof f.replacement !== 'string' ||
      typeof f.describe !== 'string'
    ) {
      decline(
        'eess',
        'applyFixes',
        'value-not-data',
        'a fix whose file, offsets, replacement or description is not the data an ArchFix holds',
      )
    }
    fixes.push({
      file: f.file,
      start: f.start,
      end: f.end,
      replacement: f.replacement,
      describe: f.describe,
    })
  }
  const said = kernelAsk('applyFixes', { op: 'apply-fixes', fixes, write: Boolean(opts.write) })
  if (typeof said['error'] === 'string') {
    // Node's own error, as `readFileSync`/`writeFileSync` throw it.
    const error = new NativeNodeError(said['error'])
    const fields: Record<string, unknown> = {}
    for (const k of ['errno', 'code', 'syscall', 'path'])
      if (said[k] !== undefined) fields[k] = said[k]
    throw Object.assign(error, fields)
  }
  countReported('eess applyFixes')
  const strings = (v: unknown): string[] => arrayOf(v).map(String)
  return {
    applied: typeof said['applied'] === 'number' ? said['applied'] : 0,
    skipped: typeof said['skipped'] === 'number' ? said['skipped'] : 0,
    files: strings(said['files']),
    descriptions: strings(said['descriptions']),
  }
}
