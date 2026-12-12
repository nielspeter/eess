import { nativeParses } from '../native-parse.js'
import { registerCacheReset } from '@nielspeter/eess/internal'
import { createParseMemo, type ParseMemo, type ParseMemoStats } from './parse-memo.js'

/**
 * eess-md's one parse, and the readers of a document's prose (bugs 0286, 0287, 0547): every tree is
 * eess-md-native's reading of the text (finding 4313), and what is read of its code blocks the
 * engine's too (finding 5209). The parse memo here keeps the bound a corpus reserves (finding 5966).
 */
export { proseText, unclosedFences } from '../native-functions.js'
export type { ParseMemoStats }

/**
 * Which code a reader sets aside (bug 0287).
 *
 * - `'code-blocks'` — every code block the parser reports, which is how CommonMark reads the document.
 *   For a reader that reports what it cannot read: the ledger reads this way, and reports a fence that
 *   never closes and a `State:` line found only in code. Not named `'commonmark'`: both readings deviate
 *   from it by one deliberate step, the fenced example inside an HTML block below.
 * - `'closed-fences'` — only a fence with its closing line, the one shape that is certainly an example.
 *   For a reader that cannot report: an indented block, or a fence that never closes, is read. A reader
 *   whose findings grow with what it reads — a term, a citation — then errs toward a false red, never a
 *   silent pass. A reader that keeps only the **last** of something does not have that property: an
 *   example read after the real line becomes the verdict. Such a reader must refuse below a fence with
 *   no closing line rather than pick a side — {@link unclosedFences} is the fact it refuses on, and the
 *   proposal-ruling gate script is the one that does it.
 *
 * In both, a closed fence inside an HTML block is set aside too.
 */
export type SetAside = 'code-blocks' | 'closed-fences'

// Bug 0547's memo: the engine parses each text once per process (finding 4694), and the memo keeps
// the bound a corpus reserves (finding 5966): 2^24 characters, grown to hold the largest corpus that
// reserves its size, up to 2^25 (bug 0666).
const memo: ParseMemo = createParseMemo(2 ** 24, { cap: 2 ** 25 })
let nativeAtReset = 0
registerCacheReset(() => {
  memo.reset()
  nativeAtReset = nativeParses()
}) // the engine's parses count from here (finding 4796)

/** Bug 0666: the total length of the texts a corpus is about to parse, before it parses one. */
export function reserveParseMemo(chars: number): void {
  memo.reserve(chars)
}

/** What the process-wide parse memo has done since its last reset (bug 0666). */
export function parseMemoStats(): ParseMemoStats {
  const stats = memo.stats()
  return { ...stats, parses: stats.parses + nativeParses() - nativeAtReset } // the texts the engine parsed count as the memo's (finding 4796)
}

/**
 * A sentence when a corpus since the last reset was larger than the memo can hold, else `undefined`: a
 * corpus built over it again parses what did not fit. A fact for the caller to print (ADR-008); it
 * costs time, never a verdict, so it is no finding (spike 0546).
 */
export function parseMemoNotice(): string | undefined {
  // The largest corpus since the last reset, not the last: a gate builds several corpora, and the
  // last is often the smallest (the build review of bug 0666).
  const { largestReserved, bound, refused } = memo.stats()
  if (largestReserved <= bound && refused === 0) return undefined
  const m = (n: number): string => `${(n / 1e6).toFixed(1)} M`
  return (
    `eess-md: a corpus read ${m(largestReserved)} characters and the parse memo holds ${m(bound)}, so ` +
    `a corpus built over the same files again parses what did not fit (bug 0666).`
  )
}
