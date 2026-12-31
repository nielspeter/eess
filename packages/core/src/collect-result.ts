import type { ArchViolation } from './violation.js'
import { isRecord } from './type-guards.js'
import {
  called as nativeCalled,
  declaredMissingOf,
  kernelCall,
  lookedOf,
  violationOf,
  passed as nativePassed,
} from './native-seam.js'

/**
 * The receipt — [ADR-014](../../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md).
 *
 * **An `ArchViolation[]` carrying its own evidence**, not an object wrapping
 * one. That shape is load-bearing and the review measured why: a plain object
 * turns every untyped consumer green, because `result.length` reads `undefined`
 * and `undefined > 0` is `false`. An array keeps `.length`, iteration,
 * `flatMap` and every existing `for…of` working and correct, so a JavaScript
 * consumer who never reads `examined` still exits non-zero on violations.
 * "`CollectResult`'s shape by name" is a tidiness argument and it loses to that.
 *
 * **The name stays `CollectResult`.** Plan 0235 calls it a "receipt" in prose;
 * there is deliberately no second exported name for one concept.
 *
 * `JSON.stringify` drops an array's own properties, which is why
 * `formatViolationsJson` carries `examined` across by hand — see the note there.
 */
export interface CollectResult extends Array<ArchViolation> {
  /** Units this rule actually reached its assertion over. The denominator. */
  readonly examined: number
  /** The source loaded nothing at all, before any selection ran. */
  readonly sourceEmpty?: boolean
  /** A caller declared this set legitimately empty, and the claim can expire. */
  readonly declaredEmpty?: boolean
  /**
   * This rule was never run — explicitly disabled, not merely empty.
   *
   * A third state, and it has to be distinguishable from both. A rule that RAN
   * and examined nothing is dead and the merge must say so. A rule turned off
   * never ran, so it has no denominator to be suspicious about — and marking it
   * `declaredEmpty` instead would mint the declaration ADR-014 §3's amendment
   * refuses to infer from `overrides: { id: 'off' }`.
   *
   * **It is falsifiable, like every other declaration here.** A rule that never
   * ran examined nothing and found nothing, so `notRun` beside a non-zero
   * `examined` or a violation is `emitter/contradictory-evidence` — checked at
   * the gate and in the merge. Without that check this would be the one
   * suppressing flag in the vocabulary that nothing can contradict, which is the
   * shape ADR-014 §3's amendment exists to refuse.
   *
   * The two are not interchangeable: without this, one disabled rule reddened a
   * whole preset whose other rules examined plenty (measured — `adrEnforcement`
   * with `adr/valid-tiers` off). With it, a preset where EVERY member is `notRun`
   * still sums to zero examined with no declaration, so the all-off case reports
   * exactly as §3 requires.
   */
  readonly notRun?: boolean
  /**
   * A specific dead-glob explanation for a zero-examined rule, pre-formatted
   * by the dialect that computed it (`RuleBuilder.deadGlobDiagnosis()`) — the
   * kernel never touches picomatch or a project type to build this itself.
   */
  readonly deadGlob?: string
  /**
   * How many causes left subjects undecided (ADR-021), each reported among the violations. A rule
   * that examined zero because every subject was undecided is explained by them, so the terminal
   * adds no generic zero-examined finding and claims no declared emptiness.
   */
  readonly undecided?: number
  /** What the rules of this receipt declare missing with `.expectMissing()`, an entry for each rule that declares anything. */
  readonly declaredMissing?: readonly DeclaredMissing[]
  /**
   * How much each rule of this receipt looked at, an entry for each. A run's report has them, and a merged receipt keeps
   * them apart: `examined` summed over rules says nothing of any one of them.
   */
  readonly looked?: readonly LookedAt[]
}

/** How much of what it could have looked at a rule did. */
export interface LookedAt {
  /** The rule in words. */
  readonly rule: string
  /** Its id, where it has one. */
  readonly ruleId?: string
  /** How many it examined. */
  readonly examined: number
  /** Of how many there are; absent where they are no part of a whole, as the pairs of a comparison are not. */
  readonly of?: number
  /** What it counts, in the plural: `modules`. */
  readonly unit: string
  /**
   * How many each side holds, of a rule that compares two: a `correspondence()`, `crossProject()`. Its sum does not say that one of
   * them has come to one. The label is the side's own, as the findings name it.
   */
  readonly sides?: readonly { readonly label: string; readonly count: number }[]
  /** The project it is about, as its author names it, where the rule's builder says so. */
  readonly project?: string
  /** What the rule declares missing with `.expectMissing()`, and how often it let something by on each. */
  readonly declaredMissing?: Readonly<Record<string, number>>
}

/** What one rule declares missing with `.expectMissing()`: a pass that rests on it is told from a plain one by this. */
export interface DeclaredMissing {
  /** The rule in words. */
  readonly rule: string
  /** Its id, where it has one. */
  readonly ruleId?: string
  /** What it examined. */
  readonly examined: number
  /** The texts, as the rule writes them. */
  readonly missing: readonly string[]
}

/** Evidence a caller supplies alongside the violations. */
export interface Evidence {
  readonly examined: number
  readonly sourceEmpty?: boolean
  readonly declaredEmpty?: boolean
  readonly notRun?: boolean
  readonly deadGlob?: string
  readonly undecided?: number
  readonly declaredMissing?: readonly DeclaredMissing[]
  readonly looked?: readonly LookedAt[]
}

/**
 * The one constructor. Every terminal produces its receipt through this.
 *
 * **Stamps a FRESH array, deliberately.** `applyFilters` returns the *same
 * reference* when no exclusion applies, so stamping `examined` onto what it
 * hands back would mutate whatever a family memoized — a rule's evidence
 * appearing on someone else's array, changing when it is re-read. The copy is
 * the cost of not having that bug.
 */
export function collectResult(
  violations: readonly ArchViolation[],
  evidence: Evidence,
): CollectResult {
  return nativeCalled(
    'collectResult',
    '@nielspeter/eess',
    nativePassed([violations, evidence]),
    () => {
      // `Object.assign` returns the intersection type, so no assertion is needed —
      // ADR-005. An earlier cut wrote `[...violations] as ArchViolation[] & {…}` and
      // the repo's own `check:arch` reported it, in the module this plan adds.
      return Object.assign([...violations], {
        examined: evidence.examined,
        ...(evidence.sourceEmpty === true ? { sourceEmpty: true as const } : {}),
        ...(evidence.declaredEmpty === true ? { declaredEmpty: true as const } : {}),
        ...(evidence.notRun === true ? { notRun: true as const } : {}),
        ...(evidence.deadGlob === undefined ? {} : { deadGlob: evidence.deadGlob }),
        ...(evidence.undecided === undefined || evidence.undecided === 0
          ? {}
          : { undecided: evidence.undecided }),
        ...(evidence.declaredMissing === undefined || evidence.declaredMissing.length === 0
          ? {}
          : { declaredMissing: evidence.declaredMissing }),
        ...(evidence.looked === undefined || evidence.looked.length === 0
          ? {}
          : { looked: evidence.looked }),
      })
    },
  )
}

/** Does this value carry evidence at all, or is it a bare array? */
export function hasEvidence(value: readonly ArchViolation[]): value is CollectResult {
  return nativeCalled('hasEvidence', '@nielspeter/eess', nativePassed([value]), () => {
    // `in` narrows without an assertion — ADR-005.
    return 'examined' in value && typeof value.examined === 'number'
  })
}

/**
 * The one merge — ADR-014 §7. Fail-closed, and each rule below is a rule a
 * hand-rolled sum got wrong somewhere (bug 0205's class: four emitters
 * restating one rule and disagreeing).
 *
 * - **`examined` sums.** Zero members sums to zero — an absent denominator is
 *   not a large one.
 * - **`declaredEmpty` requires EVERY zero-contributing member to declare.** A
 *   `some()` here lets one declared part vouch for a hand-counted zero beside
 *   it, which is the whole failure this merge exists to prevent. A `notRun`
 *   member is absent and is not asked, as long as one member ran.
 * - **`sourceEmpty` on any member outranks every declaration.** ADR-010 §3's
 *   precedence: a declaration asserts a fact about a loaded corpus, and over
 *   an empty source it asserts nothing.
 * - **A member with no evidence poisons the merge**, rather than being counted
 *   as zero. A dead member must not be able to hide inside a healthy sum, so
 *   the result carries no evidence either and the emitter says so.
 * - **`declaredMissing` is every member's**, one after another: what a rule declares is said of it
 *   whatever the others are. So is **`looked`**.
 */
export function mergeCollectResults(parts: readonly (readonly ArchViolation[])[]): CollectResult {
  return nativeCalled('mergeCollectResults', '@nielspeter/eess', nativePassed([parts]), () => {
    // The native kernel's evidence gate (finding 5209): each part as the receipt it is (`null`
    // evidence: a bare array), answered with the emitter's findings it appends and the evidence.
    const gated = kernelCall('mergeCollectResults', [
      parts.map((p) => ({ violations: p, evidence: hasEvidence(p) ? evidenceOf(p) : null })),
    ])
    return gatedReceipt(parts.flat(), gated)
  })
}

/** A receipt's evidence, as the kernel reads it. */
function evidenceOf(r: CollectResult): Evidence {
  return {
    examined: r.examined,
    ...(r.sourceEmpty === true ? { sourceEmpty: true } : {}),
    ...(r.declaredEmpty === true ? { declaredEmpty: true } : {}),
    ...(r.notRun === true ? { notRun: true } : {}),
    ...(r.deadGlob === undefined ? {} : { deadGlob: r.deadGlob }),
    ...(r.undecided === undefined ? {} : { undecided: r.undecided }),
    ...(r.declaredMissing === undefined ? {} : { declaredMissing: r.declaredMissing }),
    ...(r.looked === undefined ? {} : { looked: r.looked }),
  }
}

/** The receipt of `given` and what the kernel's gate appended, with the evidence it answered. */
function gatedReceipt(given: readonly ArchViolation[], gated: unknown): CollectResult {
  const answer = isRecord(gated) ? gated : {}
  const appended = Array.isArray(answer['appended'])
    ? answer['appended'].filter(isRecord).map((v) => violationOf(v))
    : []
  const e = isRecord(answer['evidence']) ? answer['evidence'] : {}
  return collectResult([...given, ...appended], {
    examined: typeof e['examined'] === 'number' ? e['examined'] : 0,
    ...(e['sourceEmpty'] === true ? { sourceEmpty: true } : {}),
    ...(e['declaredEmpty'] === true ? { declaredEmpty: true } : {}),
    ...(e['notRun'] === true ? { notRun: true } : {}),
    ...(typeof e['deadGlob'] === 'string' ? { deadGlob: e['deadGlob'] } : {}),
    ...(typeof e['undecided'] === 'number' ? { undecided: e['undecided'] } : {}),
    declaredMissing: declaredMissingOf(e['declaredMissing']),
    looked: lookedOf(e['looked']),
  })
}
