import { ArchConfigError } from './errors.js'
import type { Predicate, Undecided } from './predicate.js'
import { isRecord } from './type-guards.js'
import { decline, kernelCall, member, predicatesSource } from './native-seam.js'

/**
 * Whether predicates admit a subject, in three values (ADR-021): decided `true` or `false`, or the
 * causes that leave it undecided.
 */
export type Membership = boolean | readonly Undecided[]

/** What a `kleene` remembers: the last element it was asked of, and that element's membership. */
interface Memo {
  last?: { readonly element: unknown; readonly m: Membership }
}

/**
 * What `and()`, `or()` and `not()` made, of the kind stock's JavaScript makes it: `two`
 * (`every`/`some` of the inputs' `test`) and `not` (`!input.test`) when no input has `undecided`,
 * else `kleene` and `negated` (`negatedTest`). The kernel compiles each over its own inputs
 * (ADR-025 clause 17), and the JavaScript it emits calls each input as stock calls it, by its own
 * `test` and `undecided`, whether the caller wrote it or a combinator made it.
 */
type Made =
  | {
      readonly kind: 'two' | 'kleene'
      readonly op: 'all' | 'any'
      readonly inputs: readonly unknown[]
      readonly matcher: boolean
      readonly memo: Memo
      compiled?: Compiled
    }
  | {
      readonly kind: 'not' | 'negated'
      readonly op?: undefined
      readonly inputs: readonly unknown[]
      readonly matcher: boolean
      readonly memo?: undefined
      compiled?: Compiled
    }

/** What a door other than a partition runs: the kernel's instruction list as JavaScript, over the door's one element. */
type Run = (element: unknown) => unknown
/** A partition's per-element routine, the kernel's: the element as the walk read it, its place, the places and the elements admitted, and the causes. */
type Step = (
  element: unknown,
  place: number,
  places: number[],
  kept: unknown[],
  causes: unknown[],
) => void
/** A partition's answer: the places admitted, the elements admitted as the walk read them, and the causes. */
type Places = [number[], unknown[], unknown[]]
/** A walk of a partition's elements, handing each it reaches to the step. */
type Walk = (elements: readonly unknown[], step: Step) => Places
/** The walks a partition's text names (`undecided::list::Walk`). */
interface Walks {
  readonly each: Walk
  readonly filter: Walk
}
/** What a partition's text answers: the walk its list names, and its per-element routine. */
type Walked = readonly [Walk, Step]
/** The function the kernel's text defines, given the leaves, the memo slots, the refusal and the walks: a {@link Run}, or a partition's {@link Walked}. */
type Factory = (
  leaves: readonly unknown[],
  slots: readonly Memo[],
  refuse: (causes: readonly Undecided[]) => void,
  walks: Walks,
) => unknown

/**
 * Predicates as the kernel reads them (`undecided::Program`), the leaves its numbers name, the memo
 * slot of the `kleene` it is, and each door's run once loaded. A selection's also holds each leaf's
 * `undecided` as it read it ({@link flags}), so it is run again only while they read the same.
 */
interface Compiled {
  readonly program: readonly number[]
  readonly leaves: readonly unknown[]
  readonly slots: readonly Memo[]
  readonly matcher: boolean
  readonly runs: unknown[]
  readonly flags: readonly number[]
}

const KIND = { two: 1, not: 2, kleene: 3, negated: 4 } as const

/** A leaf's `undecided` as the program reads it: whether it is truthy (1) and whether it is there (2). */
function flags(u: unknown): number {
  return (u ? 1 : 0) | (u !== undefined && u !== null ? 2 : 0)
}

/**
 * A leaf: the caller's predicate or matcher, or a function a combinator made, either asked by its
 * own `test` and `undecided` (finding 5710: a combinator is its own program, as stock's is its own
 * closure). Whether its `undecided` is truthy is read here (what `partition` asks of each root, once
 * per selection); the kernel's text reads it again at each call, as stock's `?.` does (finding 5622).
 */
function leaf(code: number[], leaves: unknown[], p: unknown, matcher: boolean): number {
  const f = matcher ? 0 : flags(member(p, 'undecided'))
  code.push(0, leaves.push(p) - 1, f)
  return f
}

/** A selection's roots as the kernel reads them: each a leaf, as stock's `partition` and `membership` ask them. */
function compileRoots(roots: readonly unknown[]): Compiled {
  const code: number[] = [roots.length]
  const leaves: unknown[] = []
  const read: number[] = []
  for (const r of roots) read.push(leaf(code, leaves, r, false))
  return { program: code, leaves, slots: [], matcher: false, runs: [], flags: read }
}

/** What a combinator made, as the kernel reads it: its node over its inputs, each a leaf, its memo the one slot. */
function compileMade(node: Made): Compiled {
  const code: number[] = [1, KIND[node.kind]]
  if (node.op !== undefined) code.push(node.op === 'all' ? 0 : 1)
  if (node.kind === 'kleene') code.push(0)
  if (node.kind === 'two' || node.kind === 'kleene') code.push(node.inputs.length)
  const leaves: unknown[] = []
  for (const q of node.inputs) leaf(code, leaves, q, node.matcher)
  const slots = node.kind === 'kleene' ? [node.memo] : []
  return { program: code, leaves, slots, matcher: node.matcher, runs: [], flags: [] }
}

/**
 * A selection's roots compiled, held on its first root (finding 5710): asked again with the same
 * roots (by identity), whose `undecided` reads the same ({@link flags}), it is the same program over
 * the same leaves, and runs what was loaded for it.
 */
const selections = new WeakMap<object, Compiled>()

/** Whether `roots` are the roots `c` was compiled for, and read as they did. */
function readsSame(c: Compiled, roots: readonly unknown[]): boolean {
  if (roots.length !== c.leaves.length) return false
  for (let k = 0; k < roots.length; k++) {
    const p = roots[k]
    if (p !== c.leaves[k] || flags(member(p, 'undecided')) !== c.flags[k]) return false
  }
  return true
}

/** `roots` compiled, or what was compiled for them before if they read the same. */
function selectionOf(roots: readonly unknown[]): Compiled {
  const first = roots[0]
  if ((typeof first !== 'object' && typeof first !== 'function') || first === null)
    return compileRoots(roots)
  const held = selections.get(first)
  if (held !== undefined && readsSame(held, roots)) return held
  const c = compileRoots(roots)
  selections.set(first, c)
  return c
}

/**
 * What is asked of the predicates (`undecided::list::Asked`); the last four of one hand-written
 * predicate, as the context the engines say reads it (finding 5956's E1): `Judged` as `membership`
 * judges it (`three`), `Negand` as `not()` reads its input (`not`), `Truth` its `test`'s truthiness
 * (`two`), `Matched` `matchBy(l, r)`'s truthiness.
 */
const Asked = {
  Partition: 0,
  All: 1,
  Any: 2,
  Test: 3,
  Undecided: 4,
  Judged: 5,
  Negand: 6,
  Truth: 7,
  Matched: 8,
} as const
type Asked = (typeof Asked)[keyof typeof Asked]

/** The kernel's text loaded, once per program, door and kind of leaf. */
const factories = new Map<string, Factory>()

function isFactory(f: unknown): f is Factory {
  return typeof f === 'function'
}

/**
 * The walks a partition's list names, each one loop every selection shares, so V8 compiles and warms
 * it once, as it does stock's `partition` (finding 5710); each hands every element it reaches to the
 * kernel's per-element routine, which alone decides what is asked and admitted. `each` walks an
 * array as `for…of` does (stock's three-valued `partition`): the length read at each step, a hole
 * walked as `undefined`. `filter` walks it as `filter` does (stock's two-valued one): the length read
 * once, a hole passed over (finding 5720).
 */
const walks: Walks = {
  each(elements, step) {
    const places: number[] = []
    const kept: unknown[] = []
    const causes: unknown[] = []
    for (let i = 0; i < elements.length; i++) step(elements[i], i, places, kept, causes)
    return [places, kept, causes]
  },
  filter(elements, step) {
    const places: number[] = []
    const kept: unknown[] = []
    const causes: unknown[] = []
    const length = elements.length
    for (let i = 0; i < length; i++) if (i in elements) step(elements[i], i, places, kept, causes)
    return [places, kept, causes]
  },
}

/** `refuseUndecided(causes, 'test()')`: what the kernel's text calls to refuse. */
const refuseTest = (causes: readonly Undecided[]): void => {
  refuseUndecided(causes, 'test()')
}

/**
 * What the kernel's text for `c` and the door answers: the kernel's instruction list for the
 * program and door as JavaScript (`predicatesSource`), loaded with `new Function` once per program,
 * door and kind of leaf, and given the leaves and memo slots once per `c`. A process that forbids
 * code generation from strings is declined by that reason (ADR-025 clause 17).
 */
function loadedOf(c: Compiled, door: Asked): unknown {
  const held = c.runs[door]
  if (held !== undefined) return held
  const key = `${String(door)}:${c.matcher ? 'm' : 'p'}:${c.program.join(',')}`
  let make = factories.get(key)
  if (make === undefined) {
    const source = predicatesSource(Int32Array.from(c.program), door, c.matcher)
    let loaded: unknown
    try {
      // The kernel's text, built from numbers only: it carries none of the caller's text.
      // eess-exclude preset/recommended/no-function-constructor: ADR-025 clause 17 runs the kernel's instruction list as JavaScript, text built from numbers only
      loaded = new Function('L', 'S', 'refuse', 'walks', source) // eslint-disable-line @typescript-eslint/no-implied-eval -- ADR-025 clause 17
    } catch (error) {
      if (!(error instanceof EvalError)) throw error
      return decline(
        'eess',
        'predicates',
        'code-generation-disallowed',
        `this process forbids code generation from strings (${error.message}), and a caller's combinations run as the JavaScript the kernel compiles`,
      )
    }
    if (!isFactory(loaded))
      return decline(
        'eess',
        'predicates',
        'code-generation-disallowed',
        'new Function made no function',
      )
    make = loaded
    factories.set(key, make)
  }
  const run = make(c.leaves, c.slots, refuseTest, walks)
  c.runs[door] = run
  return run
}

/** The door's run of `c`, for any door but a partition. */
function runOf(c: Compiled, door: Asked): Run {
  const run = loadedOf(c, door)
  return isRun(run)
    ? run
    : decline(
        'eess',
        'predicates',
        'no-binary-for-this-platform',
        "the library's text for a door answered no function: it is not the library this core reads",
      )
}

function isRun(v: unknown): v is Run {
  return typeof v === 'function'
}

/** What the door of a pair runs (`Asked.Matched`): the kernel's text over the pair. */
type PairRun = (left: unknown, right: unknown) => unknown

function isPairRun(v: unknown): v is PairRun {
  return typeof v === 'function'
}

/** One leaf, its `undecided` not read here: the doors of one predicate read it at each call, as the kernel's text says. */
const ONE_LEAF: readonly number[] = [1, 0, 0, 0]

/** Each hand-written predicate's program (and each `matchBy`'s, apart), held on it, its doors' runs loaded on first use. */
const asked = new WeakMap<object, Compiled>()
const askedPairs = new WeakMap<object, Compiled>()

function askedOf(leaf: object, matcher: boolean): Compiled {
  const held = matcher ? askedPairs : asked
  let c = held.get(leaf)
  if (c === undefined) {
    c = { program: ONE_LEAF, leaves: [leaf], slots: [], matcher, runs: [], flags: [] }
    held.set(leaf, c)
  }
  return c
}

/** How the engines say a context reads a hand-written predicate, and the door the kernel compiles for it. */
const READS = new Map<unknown, Asked>([
  ['three', Asked.Judged],
  ['not', Asked.Negand],
  ['two', Asked.Truth],
])

/**
 * A hand-written predicate as the context that reads it asks it (`read`: `three`, `not`, `two`,
 * findings 5665, 5712, 5713, 5714, 5738), the kernel's text for that door (`undecided::list`): what
 * it calls and in what order, its short-circuit, the truthiness read and the spread of a value that
 * is not a boolean are the text's, which names the predicate as stock's code does, so a `TypeError`
 * says what stock's says. Its answer is a boolean or the causes the spread made; `undefined` for a
 * reading the engine did not say.
 */
export function predicateRead(predicate: object, read: unknown): Run | undefined {
  const door = READS.get(read)
  return door === undefined ? undefined : runOf(askedOf(predicate, false), door)
}

/** `matchSelections`' `matchBy(l, r)` read by its truthiness, the kernel's text (`Asked.Matched`). */
export function matchedRead(matchBy: (left: never, right: never) => unknown): PairRun {
  const run = loadedOf(askedOf(matchBy, true), Asked.Matched)
  return isPairRun(run)
    ? run
    : decline(
        'eess',
        'predicates',
        'no-binary-for-this-platform',
        "the library's text for a door answered no function: it is not the library this core reads",
      )
}

/** A partition's walk and step of `c`. */
function walkedOf(c: Compiled): Walked {
  const walked = loadedOf(c, Asked.Partition)
  return isWalked(walked)
    ? walked
    : decline(
        'eess',
        'predicates',
        'no-binary-for-this-platform',
        "the library's text for a partition answered no walk and step: it is not the library this core reads",
      )
}

function isWalked(v: unknown): v is Walked {
  return Array.isArray(v) && typeof v[0] === 'function' && typeof v[1] === 'function'
}

/** The causes a door answered, as the `Undecided` its contract types them: none for a value that is not a list. */
function causesOf(v: unknown): readonly Undecided[]
function causesOf(v: unknown): readonly unknown[] {
  const causes: readonly unknown[] = Array.isArray(v) ? v : []
  return causes
}

/** The run of a door of what a combinator made as `node`: its program compiled once, on the node. */
function madeRun(node: Made, d: Asked): Run {
  node.compiled ??= compileMade(node)
  return runOf(node.compiled, d)
}

/**
 * The one truth table, strong Kleene, compiled by the kernel (`undecided::list`). `all`: false as
 * soon as one input is decided false, otherwise undecided if any input is. `any`: true as soon as one
 * input is decided true, otherwise undecided if any input is. An empty `all` is true and an empty
 * `any` false, as `every` and `some` are. Every combinator in the family and every builder's
 * selection read it, so what a rule selects and what it reports cannot disagree.
 */
export function membership<T>(
  predicates: readonly Predicate<T>[],
  op: 'all' | 'any',
  element: T,
): Membership {
  const value = runOf(selectionOf(predicates), op === 'all' ? Asked.All : Asked.Any)(element)
  return typeof value === 'boolean' ? value : causesOf(value)
}

/**
 * The places of the subjects every predicate definitely admits, and the causes of those it cannot
 * decide: the kernel's list for the selection, run here, each of the caller's functions called
 * element by element as stock calls it (finding 5586, ADR-025 clause 17).
 */
export function partitionPlaces(
  elements: readonly unknown[],
  predicates: readonly unknown[],
): { readonly admitted: number[]; readonly undecided: readonly Undecided[] } {
  const r = placesOf(elements, predicates)
  return { admitted: r[0], undecided: causesOf(r[2]) }
}

/** The selection over `elements`, its walk handing each element to its step: the places and the elements admitted, and the causes. */
function placesOf(elements: readonly unknown[], predicates: readonly unknown[]): Places {
  const [walk, step] = walkedOf(selectionOf(predicates))
  return walk(elements, step)
}

/** The elements admitted, as the walk read each (stock's `filter` and `for…of` push the element they read, finding 5730), typed as the selection's elements. */
function keptOf<T>(r: Places, _elements: readonly T[]): T[]
function keptOf(r: Places): unknown[] {
  return r[1]
}

/** The subjects every predicate definitely admits, and the causes of those it cannot decide (the kernel's, {@link partitionPlaces}). */
export function partition<T>(
  elements: readonly T[],
  predicates: readonly Predicate<T>[],
): { readonly elements: T[]; readonly undecided: readonly Undecided[] } {
  const r = placesOf(elements, predicates)
  return { elements: keptOf(r, elements), undecided: causesOf(r[2]) }
}

/**
 * A door that hands no findings back refuses an undecided subject (ADR-021 clause 6, ADR-014's rule
 * for such doors): an `ArchConfigError` naming the first cause and how many there are.
 */
export interface Door {
  /** What the caller called, as the message names it: `select()`, `test()`. */
  readonly name: string
  /** What to do instead, beside fixing the cause. */
  readonly remedy: string
}

export function refuseUndecided(undecided: readonly Undecided[], door: string | Door): void {
  // The first cause read as stock reads it: by destructuring, whatever the value is (a string's first
  // letter, nothing at all for one whose first item is `undefined`; a value that is not iterable
  // throws as stock's does, finding 5661).
  const [first] = undecided
  if (first === undefined) return
  // The native kernel's refusal (finding 5209), thrown here. It names the first cause as stock's
  // template reads it (`${first.element}: ${first.message}`, whatever the cause is: a `test()` that
  // answered a string spreads its letters as causes, finding 5586) and counts the rest.
  const named = { file: '', line: 0, element: `${first.element}`, message: `${first.message}` }
  const causes = Array.from({ length: undecided.length }, () => named)
  const refused = kernelCall('refuseUndecided', [
    causes,
    typeof door === 'string' ? door : { name: door.name, remedy: door.remedy },
  ])
  if (isRecord(refused))
    throw new ArchConfigError(String(refused['subject']), String(refused['message']))
}

// Each `test` below is the kernel's run of its node's program, loaded on the first call and held.
// Each kind has its own function where the run is called, as stock's has its own closure per kind, so
// V8 sees one kind of program at each call (finding 5710: one function shared there is megamorphic,
// and a two-valued `test` asked in a selection is then not inlined). Each is named as stock's closure
// of its kind is (finding 5721): `test` where stock's is a member `test`, anonymous where stock
// returns an arrow, `fn` where stock's is the binding `fn`.

/**
 * `not`'s `test` for an input that can be undecided: it refuses rather than negating a guess, so a
 * hand-written wrapper around `not(p).test` cannot select a subject `p` could not judge, even when
 * `p`'s own `test` does not refuse. The kernel judges it (findings 5291, 5586).
 */
export function negatedTest<T>(input: Predicate<T>): (element: T) => boolean {
  const node: Made = { kind: 'negated', inputs: [input], matcher: false }
  let held: Run | undefined
  return (element: T): boolean => (held ??= madeRun(node, Asked.Test))(element) === true
}

/** The causes a door answered as they are: `not()`'s `undecided` hands back what its input's gave. */
function asGiven(v: unknown): readonly Undecided[]
function asGiven(v: unknown): unknown {
  return v
}

/**
 * `not`'s `undecided` for an input that can be undecided: the input's own (`input.undecided?.(element)
 * ?? []`), asked by the kernel's text (finding 5956's E1). Named `undecided`, as stock's member is.
 */
export function negatedUndecided<T>(input: Predicate<T>): (element: T) => readonly Undecided[] {
  const node: Made = { kind: 'negated', inputs: [input], matcher: false }
  let held: Run | undefined
  const undecided = (element: T): readonly Undecided[] =>
    asGiven((held ??= madeRun(node, Asked.Undecided))(element))
  return undecided
}

/** `not`'s `test` for an input that cannot be undecided, judged by the kernel (finding 5587). */
export function negatedTwoValued<T>(input: Predicate<T>): (element: T) => boolean {
  const node: Made = { kind: 'not', inputs: [input], matcher: false }
  let held: Run | undefined
  const test = (element: T): boolean => (held ??= madeRun(node, Asked.Test))(element) === true
  return test
}

/** `and()`'s or `or()`'s `test` over inputs none of which can be undecided, judged by the kernel (finding 5587). */
export function combinedTest<T>(
  predicates: readonly Predicate<T>[],
  op: 'all' | 'any',
): (element: T) => boolean {
  const node: Made = { kind: 'two', op, inputs: predicates, matcher: false, memo: {} }
  let held: Run | undefined
  const test = (element: T): boolean => (held ??= madeRun(node, Asked.Test))(element) === true
  return test
}

/** `and()`, `or()` (`op`) or `not()` (`op` undefined) of matchers, judged by the kernel (finding 5587). */
export function matcherOf<V>(
  inputs: readonly ((value: V) => boolean)[],
  op?: 'all' | 'any',
): (value: V) => boolean {
  let held: Run | undefined
  if (op === undefined) {
    const node: Made = { kind: 'not', inputs, matcher: true }
    return (value: V): boolean => (held ??= madeRun(node, Asked.Test))(value) === true
  }
  const node: Made = { kind: 'two', op, inputs, matcher: true, memo: {} }
  const fn = (value: V): boolean => (held ??= madeRun(node, Asked.Test))(value) === true
  return fn
}

/**
 * A combinator's `test` and `undecided`, from the one truth table, the kernel's. It remembers the
 * last element it was asked of and that element's membership, as stock's `kleene` does (PR #243's
 * review: a nesting of depth d asks its leaves linearly, not 2^d times): the kernel reads and
 * updates what it remembers, so a predicate that counts its calls sees stock's count.
 */
export function kleene<T>(
  predicates: readonly Predicate<T>[],
  op: 'all' | 'any',
): Required<Pick<Predicate<T>, 'test' | 'undecided'>> {
  const node: Made = { kind: 'kleene', op, inputs: predicates, matcher: false, memo: {} }
  let held: Run | undefined
  const test = (element: T): boolean => (held ??= madeRun(node, Asked.Test))(element) === true
  let run: Run | undefined
  return {
    undecided: (element: T) => causesOf((run ??= madeRun(node, Asked.Undecided))(element)),
    test,
  }
}
