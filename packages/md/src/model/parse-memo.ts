/**
 * Bug 0547's parse memo, after the native cutover: eess-md-native parses every text, once per
 * process (finding 4694), so the memo keeps no tree of its own (finding 5966). What stays is what
 * a gate reads of it: the bound a corpus reserves (bug 0666) and the counts `parseMemoStats` reports,
 * the engine's parses among them (finding 4796).
 */
export interface ParseMemo {
  /**
   * Bug 0666: the total length of the texts a corpus is about to read, before it reads them. The
   * bound grows to hold them, up to the cap.
   */
  reserve(chars: number): void
  /** What the memo has done since its last reset, for the gates that must see it stay warm. */
  stats(): ParseMemoStats
  reset(): void
}

/** Counts since the last reset; `bound` and `reserved` are the current bound and last reservation. */
export interface ParseMemoStats {
  readonly parses: number
  readonly hits: number
  readonly evictions: number
  readonly refused: number
  readonly held: number
  readonly bound: number
  readonly reserved: number
  /** The largest reservation since the last reset: a gate that built several corpora reads this. */
  readonly largestReserved: number
}

/** A memo holding up to `limit` characters of text, or up to `cap` when a corpus reserves more. */
export function createParseMemo(
  limit: number,
  { cap = limit }: { readonly cap?: number } = {},
): ParseMemo {
  let bound = limit
  let reserved = 0
  let largestReserved = 0
  return {
    reserve(chars) {
      reserved = chars
      largestReserved = Math.max(largestReserved, chars)
      // 5% over the corpus, so a few texts parsed beside it (another, small corpus) still fit.
      bound = Math.max(bound, Math.min(cap, Math.ceil(chars * 1.05)))
    },
    stats() {
      return {
        parses: 0,
        hits: 0,
        evictions: 0,
        refused: 0,
        held: 0,
        bound,
        reserved,
        largestReserved,
      }
    },
    reset() {
      bound = limit
      reserved = 0
      largestReserved = 0
    },
  }
}

function deepFreeze(value: unknown): void {
  if (typeof value !== 'object' || value === null || Object.isFrozen(value)) return
  Object.freeze(value)
  for (const child of Object.values(value)) deepFreeze(child)
}

// The native host freezes the engine's trees as this memo freezes its own (one freeze, not a copy).
export { deepFreeze }
