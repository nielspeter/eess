import {
  called as nativeCalled,
  passed as nativePassed,
  kernelCall,
  checkNoted,
} from './native-seam.js'
import { steps as nativeSteps } from './native-seam.js'
import type { Predicate } from './predicate.js'
import { partition, refuseUndecided, type Door } from './undecided.js'
import { TerminalBuilder, type CollectResult } from './terminal-builder.js'
import {
  kernelCollected,
  noteCheck,
  registerKernelBuilders,
  step as nativeStep,
} from './native-seam.js' // prettier-ignore: one line (finding 4630)
import { marksAssertsCardinality } from './cardinality.js'

/** How to identify an element for a two-sided violation message. */
export interface ElementInfo {
  readonly name: string
  readonly file?: string
  readonly line?: number
}

/**
 * A labelled set of elements produced by a dialect's `.select()` terminal.
 * Engine-neutral: `T` is opaque; `identify` yields message metadata.
 */
export interface Selection<T> {
  readonly elements: readonly T[]
  readonly label: string
  readonly identify: (element: T) => ElementInfo
  /**
   * The source this side was selected from loaded nothing at all: an empty project or corpus, as the
   * dialect that built the selection knows it (ADR-013). Not an empty selection: two loaded sides
   * that select nothing can be the right answer (a release gate's empty diff). A correspondence over
   * a side that carries it reports the empty source once (spike 0640): under the rule when the join
   * examined nothing, as `emitter/source-empty` beside what it did examine.
   */
  readonly sourceEmpty?: true
}

export type Direction = 'left-to-right' | 'right-to-left' | 'both'

/** Extract related endpoints from an element (for `preserveRelations`). */
export interface RelationSpec<L, R> {
  readonly left: (element: L) => readonly string[]
  readonly right: (element: R) => readonly string[]
  readonly direction?: Direction
}

/**
 * Join-key extraction for a correspondence (O(n+m) indexed matching).
 *
 * - A single function keys both sides — each element is `L | R`. Convenient
 *   when both sides share a key shape.
 * - A `{ left, right }` pair keys each side with its own type — no
 *   union-narrowing at the call site, and the join key may differ from the
 *   display name (show "ADR 001", join on "001").
 *
 * Omit `keyBy` entirely to key by each side's `identify().name`.
 */
export type KeyBy<L, R> =
  | ((element: L | R) => string)
  | { readonly left: (l: L) => string; readonly right: (r: R) => string }

export interface CorrespondenceOptions<L, R> {
  readonly left: Selection<L>
  readonly right: Selection<R>
  /** Fast path: extract a join key per element (O(n+m)). Defaults to `identify().name`. */
  readonly keyBy?: KeyBy<L, R>
  /**
   * General fallback: arbitrary predicate (O(n×m)). Use only when no key exists. Its answer is
   * read by its truth, except that no answer (`undefined`, `null`) refuses the rule by name: a
   * function that ends without a `return` has not said "no match".
   */
  readonly matchBy?: (left: L, right: R) => boolean
  /** Optional per-side fix suggestions for the two-sided message. */
  readonly suggest?: {
    readonly left?: (info: ElementInfo, right: Selection<R>) => string
    readonly right?: (info: ElementInfo, left: Selection<L>) => string
  }
}

/**
 * One chained check (`beComplete()`, `preserveRelations()`): what it is, noted as it is made, and
 * judged by the kernel's `correspondence` rule (finding 5291); the object is what
 * `assertsCardinality()` reads its exemption from.
 */
type Check = object

/**
 * Builder binding two element selections and asserting they correspond. A
 * `TerminalBuilder` (it operates over two selections, like the pair builders),
 * so `because`/`rule`/`warn`/`excluding`/baseline come for free. It does NOT
 * compose with the `not`/`and`/`or` combinators (those act on
 * `Predicate`/`Condition`). Chain checks with `.andShould()`.
 */
export class CorrespondenceBuilder<L, R> extends TerminalBuilder {
  private readonly _checks: Check[] = []

  constructor(private readonly opts: CorrespondenceOptions<L, R>) {
    super()
  }

  /** Readability marker; the condition phase is implicit. */
  should(): this {
    return this
  }

  /** Chain another correspondence check (AND). */
  andShould(): this {
    return this
  }

  /**
   * Every element on the named side(s) has a counterpart on the other. An
   * absence assertion — "no element lacks a counterpart" — so it's marked
   * cardinality-exempt (see `assertsCardinality()`).
   */
  beComplete(opts: { direction?: Direction } = {}): this {
    void opts // what it checks is noted as it is made (below), and judged by the kernel
    this._checks.push(marksAssertsCardinality({ check: 'complete' }))
    return this
  }

  /**
   * Related endpoints on one side have matching relations on the other. Also
   * an absence assertion — "no matched pair disagrees" — cardinality-exempt
   * for the same reason `beComplete()` is.
   */
  preserveRelations(spec: RelationSpec<L, R>): this {
    void spec // what it checks is noted as it is made (below), and judged by the kernel
    this._checks.push(marksAssertsCardinality({ check: 'relations' }))
    return this
  }

  /**
   * What the chained checks collect, judged by the kernel's `correspondence` rule (finding 5291):
   * each check's findings and the units it read (ADR-010 §1), summed over the chain, and a side whose
   * source loaded nothing outranking what the join examined (spike 0640).
   */
  protected collectViolations(): CollectResult {
    return kernelCollected(this)
  }

  /**
   * ADR-010: mirrors `RuleBuilder.assertsCardinality()` — per-check, not a
   * blanket class-wide exemption. `beComplete()`/`preserveRelations()` mark
   * the function they push via `marksAssertsCardinality()`, the same
   * unforgeable registry `.notExist()` uses, because both are absence
   * assertions ("no element lacks a counterpart", "no matched pair
   * disagrees") that can never produce a violation from an empty side — an
   * empty selection here is the correctly computed input (e.g. release-gate's
   * "no packages changed this diff" on a clean tree), not a broken instrument.
   * `.every()`, not `.some()`, for the same reason `RuleBuilder` uses it: a
   * future check type that isn't an absence assertion must not silently
   * inherit this exemption just because it's chained alongside one that is.
   * An empty `_checks` list is not exempt — nothing was asserted yet.
   */
  protected override assertsCardinality(): boolean {
    // The kernel's reading of the checks as it noted them (finding 5956).
    return (
      kernelCall('correspondenceAssertsCardinality', [this._checks.map((c) => checkNoted(c))]) ===
      true
    )
  }
}
nativeSteps(CorrespondenceBuilder)

/** Bind two selections into a correspondence. */
export function correspondence<L, R>(
  opts: CorrespondenceOptions<L, R>,
): CorrespondenceBuilder<L, R> {
  return nativeCalled('correspondence', '@nielspeter/eess', nativePassed([opts]), () => {
    return new CorrespondenceBuilder(opts)
  })
}

/**
 * The elements a rule's predicates admit, as a `Selection`.
 *
 * A free function over the elements and the predicates rather than a method,
 * for the same reason as `recordExclusions`: the two builders that need it sit
 * in incompatible hierarchies — `eess-ts` has three levels where the kernel has
 * two — so there is no common base to hold it. The two copies were
 * byte-identical.
 */
export function selectMatching<T>(
  elements: readonly T[],
  predicates: readonly Predicate<T>[],
  opts: { label: string; identify: (element: T) => ElementInfo },
  door: string | Door = 'select()',
  sourceEmpty = false,
): Selection<T> {
  const { elements: admitted, undecided } = partition(elements, predicates)
  refuseUndecided(undecided, door)
  const evidence: { readonly sourceEmpty?: true } = sourceEmpty ? { sourceEmpty: true } : {}
  return {
    elements: admitted,
    label: opts.label,
    identify: opts.identify,
    ...evidence,
  }
}

/**
 * The elements every predicate admits.
 *
 * The same conjunction as `selectMatching`, without a `Selection` around it —
 * split out because `eess-ts`'s two GraphQL builders want the ARRAY, to memoise
 * it as the one set both `check()` and `diagnose()` read (plan 0096). They each
 * carried this filter inline, byte for byte, which `no-copy-paste` reported at
 * 100%; folding them onto `selectMatching` was not open, since a `Selection`
 * carries a label and an `identify` neither of them has at that point.
 *
 * Sharing it with `selectMatching` matters beyond the duplicate count: "the
 * elements a rule selected" must be ONE answer, or a builder's `.select()` side
 * and its condition side can disagree about which elements the predicates
 * admitted — the divergence ADR-010 exists to make impossible.
 */
export function matchingElements<T>(
  elements: readonly T[],
  predicates: readonly Predicate<T>[],
  door: string | Door,
): T[] {
  const { elements: admitted, undecided } = partition(elements, predicates)
  // ADR-021 clause 6: this door hands back elements only, so an undecided subject is refused here
  // rather than dropped. A builder's own `collectViolations` partitions instead and reports it.
  refuseUndecided(undecided, door)
  return admitted
}

// Finding 4630: the kernel judges `correspondence()` itself.
registerKernelBuilders({ correspondence: CorrespondenceBuilder })

// What each check is, noted as `beComplete()`/`preserveRelations()` make it, from outside their
// bodies, which stay eess's (finding 4832).
const lastCheck = (b: CorrespondenceBuilder<unknown, unknown>): object | undefined =>
  b['_checks'][b['_checks'].length - 1]
/** `name` of the builder, its pushed check noted with what `dataOf` reads of its argument. */
const noteMade = <A>(
  name: 'beComplete' | 'preserveRelations',
  dataOf: (arg: A) => Parameters<typeof noteCheck>[0],
): void => {
  const own: unknown = Reflect.get(CorrespondenceBuilder.prototype, name)
  if (typeof own !== 'function') return
  const d: PropertyDescriptor = {
    value: function (this: CorrespondenceBuilder<unknown, unknown>, arg: A): unknown {
      const out: unknown = Reflect.apply(own, this, [arg])
      const made = out instanceof CorrespondenceBuilder ? lastCheck(out) : undefined
      if (made !== undefined) noteCheck(dataOf(arg), made)
      return out
    },
    configurable: true,
    writable: true,
    enumerable: false,
  }
  nativeStep(CorrespondenceBuilder.prototype, name, d)
  Object.defineProperty(CorrespondenceBuilder.prototype, name, d) // a step, as the method it replaces (finding 4281)
}
noteMade('beComplete', (opts: { direction?: Direction } = {}) => ({
  check: 'complete',
  direction: opts.direction,
}))
noteMade('preserveRelations', (spec: RelationSpec<unknown, unknown>) => ({
  check: 'relations',
  direction: spec.direction,
  spec,
}))
