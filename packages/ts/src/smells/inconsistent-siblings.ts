import { notJudgedByTheEngine, notPlanned } from '../core/native-hooks.js'
import { nativeSteps } from '@nielspeter/eess/internal'
import type { RuleDescription } from '@nielspeter/eess'
import type { SourceFile } from 'ts-morph'
import { SmellBuilder } from './smell-builder.js'
import type { ExpressionMatcher } from '../helpers/matchers.js'
import type { ArchViolation } from '@nielspeter/eess'
import type { ArchProject } from '../core/project.js'

/** The corpus split for one pattern — the single type both surfaces share. */
type Assessment = {
  matching: number
  total: number
  canFireSoon: boolean
  folders: { folder: string; matching: SourceFile[]; nonMatching: SourceFile[] }[]
}

export class InconsistentSiblingsBuilder extends SmellBuilder {
  private _pattern?: ExpressionMatcher

  constructor(project: ArchProject) {
    super(project)
  }

  /** The pattern that most siblings should follow. */
  forPattern(matcher: ExpressionMatcher): this {
    const next = this.copy()
    next._pattern = matcher
    return next
  }

  /**
   * Sibling files in folders large enough to be compared — plan 0096, and the
   * ONE method both readers call.
   *
   * The `>= 2` threshold lives HERE rather than in `detect()`'s loop, which is
   * what makes this a shared derivation instead of two that agree by luck.
   * Filtering before the caller's sort is safe: `groupFilesByFolder()` returns
   * insertion order and `detect()` sorts by folder name, a total order, so
   * removing entries cannot reorder the survivors.
   */
  private selected(): [string, SourceFile[]][] {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.selected()')
  }

  /**
   * Units this detector examined — plan 0096: sibling files in folders large
   * enough to be compared.
   *
   * Counted in units ITERATED, never in pattern matches: a tripwire that
   * examines every sibling and matches none has non-empty evidence, which is the
   * 0.34.0 carve-out this must not break.
   */
  examinedUnits(): number {
    return notPlanned('InconsistentSiblingsBuilder.examinedUnits()')
  }

  /**
   * Pure recomputation of the corpus split — never accumulated on `this`. It is
   * the SINGLE source the finding's message, the gate, and the diagnostic preview
   * all read, so the preview and the finding cannot diverge, and calling it twice
   * cannot double-count (each call recomputes). Mirrors `examinedUnits()`: one
   * derivation, not an instance field.
   *
   * `canFireSoon` is true when any folder is at or within ONE edit of a majority —
   * such a folder can fire, so it is not inert even though it does not fire today.
   *
   * The GUARD lives here, not at the emit site. A preview read through this
   * accessor can then never report on a rule that can fire: a healthy control
   * (majority present, `editsToMajority <= 1`) gets `canFireSoon = true`, and the
   * hook below returns the empty string for it. The check-time emit and the
   * diagnostic preview share this one predicate by construction.
   */
  private inertAssessment(_pattern: ExpressionMatcher): Assessment {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.inertAssessment()')
  }

  /**
   * Whether this rule states an assertion at all — the assertion gate's question.
   *
   * True once a condition has been added.
   *
   * Overrides the `TerminalBuilder` default (`true`), whose JSDoc carries the
   * contract and the reason this is public rather than protected.
   */
  override assertsSomething(): boolean {
    return notPlanned('InconsistentSiblingsBuilder.assertsSomething()')
  }

  /**
   * Named by id or by what the detector checks — the inherited version says
   * 'unnamed'. Uses `describe()` rather than a call-site locator for the same
   * reason as `SliceRuleBuilder`: `explain --format agent` reads this field.
   */
  /**
   * This detector counts sibling FILES, not function bodies — plan 0099.
   *
   * It inherited `SmellBuilder`'s noun while `examinedUnits()` sums
   * `files.length`, so the message read "examined 0 function bodies" for a
   * file-counting detector: the category error this plan exists to remove, in the
   * family sitting directly under the override.
   */
  protected override examinedUnitNoun(): string {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.examinedUnitNoun()')
  }

  /**
   * A structural description of this rule without executing it — what `explain`
   * prints and what the ADR/citation gates read.
   */
  override describeRule(): RuleDescription {
    return notPlanned('InconsistentSiblingsBuilder.describeRule()')
  }

  /**
   * The remedy for this builder's assertion-less state, as one string.
   *
   * One channel, so `diagnose()`'s advice and the finding's own message cannot
   * disagree. Overrides `TerminalBuilder`'s generic text with wording specific to
   * what this builder is missing.
   */
  override assertionAdvice(): string {
    return notPlanned('InconsistentSiblingsBuilder.assertionAdvice()')
  }

  protected detect(): ArchViolation[] {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.detect()')
  }

  /**
   * The `DiagnosableRule` hook — public, no-arg, exactly the shape the
   * interface requires. Recomputes `inertAssessment()` fresh, so `diagnose()`
   * on a builder that never ran `check()` still gets truthful numbers.
   */
  inertAdvice(): string {
    return notPlanned('InconsistentSiblingsBuilder.inertAdvice()')
  }

  /**
   * THE single derivation for both surfaces, and the guard. Returns the empty
   * string unless the rule is genuinely inert (`matching > 0 && !canFireSoon &&
   * !declaresEmpty()`), so a healthy control (majority present, within one edit
   * of one, or declared empty) gets `''` and diagnose() reports nothing for it.
   * Both `inertAdvice()` above and `detect()`'s emit call this with an
   * `Assessment` — the SAME guard and the SAME message either way, so the
   * preview and the finding cannot diverge.
   *
   * `!this.declaresEmpty()` lives HERE, not only in `inertEmitEnabled()` (review:
   * architect) — a declared-empty rule reports its expiry, not the inert finding,
   * on BOTH surfaces, so `diagnose()`'s preview and `check()`'s eventual failure
   * name the same cause for the same rule state. Before this fix the two clauses
   * were split across two functions and only the emit path read the declaration,
   * so a rule carrying `.expectEmpty()` could preview one cause via `diagnose()`
   * and fail with a different one via `check()` — the exact drift this shared-
   * derivation design exists to make impossible "by construction".
   */
  private inertAdviceFor(_a: Assessment): string {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.inertAdviceFor()')
  }

  /**
   * The pure version gate — nothing else. The `_expectEmpty` precedence
   * (`!this.declaresEmpty()`) moved into `inertAdviceFor()` above, so it applies
   * identically to `diagnose()`'s preview and to this emit path; this function's
   * only job is "has the N+1 release happened yet."
   *
   * `INERT_FINDING_EMIT` is deliberately a bare, non-exported module `const` —
   * not an env var, constructor option, or per-project override. The
   * `bypassFilters: true` / unsuppressable design above depends on there being
   * no configuration surface a future contributor could "helpfully" expose,
   * which would undermine it silently.
   *
   * `protected`, not `private` — a test-only subclass overrides this to exercise
   * the emit path (`inertViolation()`, `inertElement()`, the `detect()` branch
   * that pushes them) before the N+1 flip ships, so that path is not shipped
   * with zero test coverage merely because the real gate is off today (review:
   * testing). See `tests/smells/inconsistent-siblings.test.ts`'s
   * `EmittingSiblings` subclass.
   */
  protected inertEmitEnabled(): boolean {
    return notJudgedByTheEngine('InconsistentSiblingsBuilder.inertEmitEnabled()')
  }

  protected describe(): string {
    const pattern = this._pattern?.description ?? 'unknown pattern'
    return `Sibling files should consistently use ${pattern}`
  }
}
nativeSteps(InconsistentSiblingsBuilder)
