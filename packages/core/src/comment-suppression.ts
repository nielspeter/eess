/**
 * What inline exclusion comments suppressed, said out loud.
 *
 * Every other filter in the pipeline discloses itself: an entry of `.excluding()`
 * that matches nothing is a finding of its rule (ADR-028), diff-aware has
 * `suppressionNotice`, the baseline has `unmatchedBaselineFinding`. The inline
 * comment filter dropped violations and returned no count — and after
 * [ts-archunit bug 0041](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0041-an-exclusion-comment-is-a-no-op-for-most-conditions.md)
 * made comments work for every condition family, it became the **widest** filter
 * in the pipeline and the only silent one.
 *
 * `diff-disclosure.ts` states the principle this module inherits: *a run with
 * every finding suppressed is indistinguishable from a clean run.* That is the
 * false green ADR-008 exists to prevent, and it is worse here than for
 * `--changed`, because a comment is written once and then read by nobody. The
 * flag at least appears in the CI invocation.
 *
 * ## Identities, not a total (ADR-009 rule 4)
 *
 * The notice names **which rule in which file**, not just how many. A count is a
 * snapshot: it moves when anything moves and tells the reader nothing about what
 * to look at. `arch/no-cycles in src/legacy/gateway.ts` is an identity — it
 * survives a renumbering and it is greppable.
 *
 * Capped, and the cap is disclosed rather than silent: a suite with hundreds of
 * exemptions should not print hundreds of lines on every green run, but
 * "and 47 more" is a very different statement from printing 3 and implying that
 * is all of them.
 *
 * ## Why module state
 *
 * `applyFilters` runs once per rule and has no view of the run. This is the same
 * shape `edge-coverage.ts` uses for the same reason: accumulate per rule, reset
 * at the run boundary, render once. The two aggregating surfaces — CLI `check`
 * and `checkAll` — both already call a reset and read a notice, so this hooks
 * into a pattern that exists rather than inventing one.
 *
 * The per-rule terminals (`.check()` / `.warn()` on a single rule) have no run
 * boundary, so they do not render it. Same honest limitation `diff-disclosure`
 * documents and for the same reason: a per-rule count presented as a run total
 * would be wrong, and 79 lines on a 79-rule suite is not disclosure.
 */

/** One suppression, by identity. */
import { nativeRunState } from './native-seam.js'

// The run's suppressions are the native kernel's (ADR-025 clause 1, finding 4285): its filters
// record them, its JSON report and its notice read them. These functions are the realm's way in.

/** Forget this run's suppressions (a test, or a command that starts a run). */
export function resetCommentSuppression(): void {
  nativeRunState({ reset: 'comment-suppression' })
}
