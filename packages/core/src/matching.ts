import { askWithHost, KERNEL, kernelKept, member } from './native-seam.js'
import { matchedRead } from './undecided.js'

/**
 * The single matching engine shared by `correspondence()` and `eess-ts`'s
 * `crossLayer` — "given two element sets and how to match them, which pairs
 * form and which elements are left unmatched." Extracting this removes the
 * duplicate pair-matching implementations the two builders used to carry.
 */

interface Pair<L, R> {
  readonly left: L
  readonly right: R
}

interface MatchResult<L, R> {
  /** Every matched (left, right) pair. */
  readonly pairs: Pair<L, R>[]
  /** Left elements with no matching right. */
  readonly leftUnmatched: L[]
  /** Right elements with no matching left. */
  readonly rightUnmatched: R[]
  /** Left elements that matched more than one right (ambiguous correspondence). */
  readonly leftAmbiguous: L[]
}

interface MatchOptions<L, R> {
  /** Arbitrary predicate — O(n×m) Cartesian matching. */
  readonly matchBy?: (left: L, right: R) => boolean
  /** Join key per left element — O(n+m) indexed matching (with `rightKey`). */
  readonly leftKey?: (element: L) => string
  /** Join key per right element. */
  readonly rightKey?: (element: R) => string
}

/** Each element named by its identity: the same element given twice has one id, as a `Set` has it. */
function idsOf<T>(elements: readonly T[]): number[] {
  const ids = new Map<T, number>()
  return elements.map((e) => {
    let id = ids.get(e)
    if (id === undefined) ids.set(e, (id = ids.size))
    return id
  })
}

/** The elements at the places the kernel named, as handed in. */
function at<T>(elements: readonly T[], places: unknown): T[] {
  return kernelKept(elements, places)
}

/**
 * Match two element sets by key (fast) or predicate (fallback), judged by the kernel (finding
 * 5291): which of the options is used, the pairs, and what each side leaves unmatched or ambiguous.
 * The caller's `matchBy`, `leftKey` and `rightKey` are called here, each key named by a number that
 * equal keys share (a `Map`'s equality); what one of them throws is thrown as it threw it.
 */
export function matchSelections<L, R>(
  left: readonly L[],
  right: readonly R[],
  opts: MatchOptions<L, R>,
): MatchResult<L, R> {
  const { matchBy, leftKey, rightKey } = opts
  const keyIds = new Map<string, number>()
  const keyed = <T>(elements: readonly T[], key: ((element: T) => string) | undefined): number[] =>
    elements.map((e) => {
      const k = key === undefined ? '' : key(e)
      let id = keyIds.get(k)
      if (id === undefined) keyIds.set(k, (id = keyIds.size))
      return id
    })
  const host = (c: Record<string, unknown>): Record<string, unknown> => {
    if (c['call'] === 'matrix' && matchBy !== undefined) {
      // `matchBy(l, r)` read by its truthiness as stock's `if` reads it: the kernel's text.
      const matched = matchedRead(matchBy)
      return { values: left.flatMap((l) => right.map((r) => matched(l, r))) }
    }
    if (c['call'] === 'keys')
      return { values: c['side'] === 'right' ? keyed(right, rightKey) : keyed(left, leftKey) }
    return { threw: `the kernel asked a ${String(c['call'])} this match does not answer` }
  }
  const given = {
    matchBy: Boolean(matchBy),
    leftKey: Boolean(leftKey),
    rightKey: Boolean(rightKey),
  }
  // What the caller's function threw is thrown in place of the kernel's decline or fault.
  const { answer } = askWithHost(
    KERNEL,
    'matchSelections()',
    { op: 'call', function: 'matchSelections', args: [given, idsOf(left), idsOf(right)] },
    host,
  )
  const said = answer['value']
  const threw = member(said, 'threw')
  if (threw !== undefined) throw new TypeError(String(member(threw, 'message')))
  const pairs = member(said, 'pairs')
  return {
    pairs: (Array.isArray(pairs) ? pairs : []).flatMap((p: unknown): Pair<L, R>[] => {
      const [l] = at(left, Array.isArray(p) ? [p[0]] : [])
      const [r] = at(right, Array.isArray(p) ? [p[1]] : [])
      return l === undefined || r === undefined ? [] : [{ left: l, right: r }]
    }),
    leftUnmatched: at(left, member(said, 'leftUnmatched')),
    rightUnmatched: at(right, member(said, 'rightUnmatched')),
    leftAmbiguous: at(left, member(said, 'leftAmbiguous')),
  }
}
