import type { ArchViolation } from './violation.js'
import { isRecord } from './type-guards.js'
import { kernelCall } from './native-seam.js'

/**
 * One option, one finding — ts-archunit's plan 0074, deciding 0069's appendix item 4. Built for a
 * preset's fan-out, it collapses every configuration finding a run repeats (bug 0461), so the note
 * it appends says only what holds for all of them.
 *
 * A preset generates rules combinatorially. `strictBoundaries` emits one
 * `shared-isolation` rule per (shared glob × boundary folder) pair, so one
 * wrong character in one option produces a finding per pair — same id, same
 * glob, same cause, same remedy.
 *
 * **Measured on this repository**, `strictBoundaries({ folders: '**\/src/*',
 * shared: ['**\/src/not-built-yet/**'] })`: 84 rules, **83 configuration
 * findings, 2 distinct messages**. (0069's appendix recorded 38 for the same
 * shape; the repo has grown more boundary folders since.) Every one is *true*,
 * which is why exempting them is wrong — bug 0018 is precisely a preset
 * silently enforcing nothing. But a report shaped like that makes a one-line
 * fix look like an 83-line disaster, and it contradicts this project's own rule
 * that findings are **identities, never totals**.
 *
 * So the fan-out collapses to the identity that matches the edit: the option
 * the user actually wrote. The count survives as *context on that finding*
 * rather than as 83 rows — which is not the snapshot ADR-009 rule 4 bars,
 * because it is attached to a named identity rather than standing in for one.
 *
 * ## What the key is, and why each part is in it
 *
 * `(file, rule id, element, line, message, remedy)`: two are one where a reader could not tell them
 * apart (bug 0782). For a preset's fan-out the element is the offending glob, for other producers
 * whatever their finding names, a cause or, for some, only a place (bug 0621).
 *
 * - **The glob.** 0069's appendix is explicit: two different `shared` entries that both match
 *   nothing are **two findings, because they are two edits**.
 * - **The line, the message and the remedy**, which were left out until bug 0782: a rule keeps each
 *   cause of its own apart by them (`undecided`), and without them the collapse merged three
 *   packages that one module imports and nothing holds, listed the first, and said it was reported
 *   three times. A fan-out says one thing in the same words, so it is one still.
 * - **The rule id**, so `shared-discovery` and `shared-isolation` stay
 *   distinct: they are different faults about the same glob and have different
 *   remedies.
 * - **The rule file.** Two rule files that instantiate the same preset with the
 *   same bad glob are two edits in two places, and collapsing them would hide
 *   one. Empty in a test-file context, where every rule shares one origin, so
 *   the key degrades to `(id, glob)` there rather than merging across files
 *   that were never distinguished.
 *
 * ## What is deliberately NOT deduplicated
 *
 * Ordinary violations. Each names a distinct element at a distinct position and
 * every one is a separate edit — collapsing them is the snapshot rule 4 bars,
 * and it would hide real work. Only **configuration findings** fan out from a
 * single authored mistake, and `bypassFilters` is exactly the flag that marks
 * one.
 */

/**
 * Collapse each configuration finding a run repeats under one key (file, rule id or description,
 * element, line, message, remedy; never an emitter's own finding), a preset's fan-out among them: the first kept, on a copy
 * whose message and remedy say how many times it was reported. Order-preserving.
 *
 * The native kernel's (finding 5209): it answers the place of each finding it keeps in what it was
 * handed, and the message and remedy of one it folded others into.
 */
export function dedupeConfigFindings(violations: readonly ArchViolation[]): ArchViolation[] {
  const kept = kernelCall('dedupeConfigFindings', [violations])
  return (Array.isArray(kept) ? kept : []).flatMap((k): ArchViolation[] => {
    const at = isRecord(k) ? k['at'] : undefined
    const v = typeof at === 'number' ? violations[at] : undefined
    if (v === undefined || !isRecord(k)) return []
    if (typeof k['message'] !== 'string') return [v]
    const suggestion = k['suggestion']
    return [
      {
        ...v,
        message: k['message'],
        suggestion: typeof suggestion === 'string' ? suggestion : undefined,
      },
    ]
  })
}
