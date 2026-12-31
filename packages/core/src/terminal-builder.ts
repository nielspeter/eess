import type { SelectorFault } from './vacuity-findings.js'
import { steps as nativeSteps } from './native-seam.js'
import { nativeEvidenced } from './native-seam.js' // prettier-ignore: one line, so eess's own line numbers stay as they were
import { type CollectResult, collectResult } from './collect-result.js'
import type { CheckOptions } from './check-options.js'
import type { RuleMetadata } from './rule-metadata.js'
import type { RuleDescription } from './rule-description.js'
import { ruleDescriptionFrom } from './rule-description.js'
import type { SilentExclusion } from './silent-exclusion.js'
import { recordExclusions } from './silent-exclusion.js'
import { executeCheck, executeWarn, applyFilters } from './execute-rule.js'
import type { ExecuteRuleContext } from './execute-rule.js'
import { shallowClone } from './shallow-clone.js'

/**
 * A rule's verdict, carrying evidence of examination alongside the findings —
 * ADR-010. `examined` is the count of units the family's own examining seam
 * actually iterated (never a count of matches, never upstream discovery like
 * files loaded) — each concrete `collectViolations()` names its own unit.
 *
 * `sourceEmpty` — ADR-010 part 3's precedence rule: "an empty project
 * outranks every token." Set `true` when `examined === 0` because the
 * family's own upstream source (files loaded, a diagram parsed, an SDL
 * string) produced nothing at all — BEFORE any predicate/selection
 * narrowed it — as distinct from a predicate narrowing a non-empty source
 * down to zero. This is a stronger claim than a bare zero-examined dead
 * selector: `.expectEmpty()` cannot rescue it, because there is no
 * selection to widen — the instrument itself never loaded anything to
 * examine. Omit (or `false`) when the distinction doesn't apply (the
 * family has no separate source/selection stages) or the zero came from
 * narrowing, not upstream emptiness.
 */
export type { CollectResult } from './collect-result.js'

/**
 * Abstract base class for eess's own builders that share the terminal method
 * pattern (because, rule, excluding, check, warn, severity) but have different
 * element collection and evaluation models: the dialects' builders,
 * `correspondence()` and `RuleBuilder`.
 *
 * **Not an extension contract (ADR-025 clause 9).** It is exported because the
 * dialects build on it. A builder written outside eess that subclasses it is
 * not supported, and its protected members and abstract methods may change in
 * any release without a breaking changeset.
 */
export abstract class TerminalBuilder {
  protected _reason?: string
  protected _metadata?: RuleMetadata
  protected _exclusions: (string | RegExp)[] = []
  protected _silentIndices: Set<number> = new Set()
  /** The entries in `silent()` with no reason, which declare nothing (ADR-028). Held only where there are any. */
  declare protected _unstatedIndices?: Set<number>
  /**
   * Bug 0233: `.expectAllExcluded()`, the exclusions may suppress every violation. Declared, not
   * initialised: a builder that never declares it holds no such property, as before the method.
   */
  declare protected _expectAllExcluded?: boolean
  /** ADR-010 part 3 — `.expectEmpty()`/`.expectNonEmpty()`. `undefined` = no declaration. */
  protected _expectEmpty?: boolean

  /**
   * Declare that this rule's examined set is expected to be empty. A pass is
   * legitimate only while the declaration stays true — the day a unit is
   * examined, this rule reddens (ADR-010 part 3's expiry property). The
   * complement of `expectNonEmpty()`; declaring both is nonsensical and the
   * later call wins (last-write, matching `.rule()`'s own semantics).
   */
  expectEmpty(): this {
    const next = this.copy()
    next._expectEmpty = true
    return next
  }

  /**
   * Declare that this rule's examined set must be non-empty — the opposite
   * assertion, for a selection the author has positive knowledge should never
   * legitimately be empty. Over zero examined units it reddens, naming the
   * declaration, and it **overrides `assertsCardinality()`'s exemption**.
   *
   * **On a `.notExist()` rule this can never pass** (bug 0466). The examined
   * set is the selection after `.that()`: a selected element fails
   * `.notExist()`, and an empty selection fails this declaration. It is not a
   * typo guard for a ratchet. To catch a glob typo that empties a
   * `.notExist()` rule's population, add a positive rule beside it over that
   * population: a positive rule over zero examined units is already a finding
   * (ADR-010).
   *
   * It is a meaningful claim on other cardinality-marked checks, such as
   * `correspondence()`'s, where "the join examined nothing" is the failure the
   * author wants named.
   */
  expectNonEmpty(): this {
    const next = this.copy()
    next._expectEmpty = false
    return next
  }

  /**
   * Declare that this rule's exclusions may suppress every violation it finds
   * (bug 0233). Without it, a rule whose `.excluding()` leaves none of the violations it
   * produced fails with an unsuppressable configuration finding: a pass that
   * shows nothing it found is also the shape a catch-all exclusion
   * (`.excluding(/.+/)`) takes, and that one passes whatever the code does.
   * Declare it on an allow-list rule whose every current finding is an accepted
   * exception; a finding no exclusion matches still fails the rule. `silent()`
   * does not stand in for it.
   */
  expectAllExcluded(): this {
    const next = this.copy()
    next._expectAllExcluded = true
    return next
  }

  /**
   * Attach a human-readable rationale to the rule.
   * Included in violation messages when `.check()` throws.
   */
  because(reason: string): this {
    const next = this.copy()
    next._reason = reason
    return next
  }

  /**
   * Attach rich metadata to the rule.
   * Provides educational context in violation output: why, how to fix, docs link.
   *
   * If `metadata.because` is set, it also sets the reason (same as `.because()`).
   */
  rule(metadata: RuleMetadata): this {
    const next = this.copy()
    next._metadata = metadata
    if (metadata.because) {
      next._reason = metadata.because
    }
    return next
  }

  /**
   * Exclude specific elements from violation reporting.
   *
   * Matched violations are silently suppressed. Use for permanent,
   * intentional exceptions — not for temporary violations (use baseline for those).
   *
   * Matches against the violation's `element` field.
   * Supports exact strings and regex patterns.
   *
   * An entry that matches no violation of the rule is an error, which nothing suppresses: left in
   * the list, it excuses the next violation it matches. One that may match nothing says so, with
   * the reason: `silent(pattern, reason)`.
   */
  excluding(...patterns: (string | RegExp | SilentExclusion)[]): this {
    const next = this.copy()
    const unstated = recordExclusions(patterns, next._exclusions, next._silentIndices)
    if (unstated.length > 0) {
      next._unstatedIndices = new Set([...(next._unstatedIndices ?? []), ...unstated])
    }
    return next
  }

  /**
   * Return a structured description of this rule without executing it.
   * Used by the `explain` CLI subcommand.
   */
  describeRule(): RuleDescription {
    return ruleDescriptionFrom({
      metadata: this._metadata,
      reason: this._reason,
      rule: this._metadata?.id ?? 'unnamed',
    })
  }

  /**
   * What every terminal method hands the filter pipeline.
   *
   * The same four fields were written out at each of `violations`, `check` and
   * `warn` — `no-copy-paste` reported the three at 100% with `applyFilters ->
   * executeCheck` as the only varying axis. `eess-ts`'s `TerminalBuilder`
   * already had exactly this method; the kernel never adopted it.
   *
   * Not just tidier: three terminal methods that build the filter context
   * separately can drift, and a field present on `.check()` but missing on
   * `.violations()` means a rule fails in CI and passes when a preset
   * aggregates it — the same finding, two answers.
   */
  private filterContext(): ExecuteRuleContext {
    return {
      reason: this._reason,
      metadata: this._metadata,
      exclusions: this._exclusions,
      silentIndices: this._silentIndices,
      unstatedIndices: this._unstatedIndices,
      expectAllExcluded: this._expectAllExcluded === true,
      expectEmpty: this._expectEmpty === true,
      // Bug 0258 round 2: an id-less rule still has a sentence, and every
      // builder already implements `describeRule()`. Deferred, because this
      // runs on every terminal call and is read only when an id-less rule meets
      // an exclusion comment it cannot honour.
      describe: () => this.describeRule().rule,
    }
  }

  /**
   * Execute the rule and return violations after exclusion filtering.
   * Does not throw — use for programmatic access (presets, aggregation).
   */
  violations(): CollectResult {
    const evidenced = this.evidencedViolations()
    // `applyFilters` returns a bare array (and the SAME reference when no
    // exclusion applies), so the evidence is re-stamped onto a fresh one here —
    // stamping onto its return would mutate whatever a family memoized.
    return collectResult(applyFilters(evidenced, this.filterContext()), {
      examined: evidenced.examined,
      sourceEmpty: evidenced.sourceEmpty,
      declaredEmpty: evidenced.declaredEmpty,
      deadGlob: evidenced.deadGlob,
      undecided: evidenced.undecided,
      declaredMissing: evidenced.declaredMissing,
      looked: evidenced.looked,
    })
  }

  /**
   * Execute the rule and throw `ArchRuleError` if any violations are found.
   * This is the primary terminal method — use in test assertions.
   *
   * @param options - Optional baseline, diff filtering, and output format
   */
  check(options?: CheckOptions): void {
    executeCheck(this.evidencedViolations(), this.filterContext(), options)
  }

  /**
   * Execute the rule and log violations to stderr. Does not throw.
   * Use for rules that should warn but not fail CI.
   *
   * @param options - Optional baseline, diff filtering, and output format
   */
  warn(options?: CheckOptions): void {
    executeWarn(this.evidencedViolations(), this.filterContext(), options)
  }

  /**
   * ADR-010 — the evidence gate. Calls `collectViolations()` once and turns
   * its `{ violations, examined, sourceEmpty }` verdict into the
   * `ArchViolation[]` every terminal method still emits, applying the
   * declared-empty precedence:
   *
   * - `examined === 0`, `sourceEmpty === true`: ADR-010 part 3's precedence
   *   rule — "an empty project outranks every token." The family's own
   *   upstream source (files loaded, a diagram parsed) produced nothing at
   *   all, before any predicate ran. Neither `.expectEmpty()` nor
   *   `assertsCardinality()` can rescue this: there is no selection to
   *   widen, and a `.notExist()`-shaped condition "passing" against an
   *   instrument that never loaded anything is not evidence of anything.
   *   Always an unsuppressable configuration finding.
   * - `examined === 0`, `.expectNonEmpty()` declared: the caller has positive
   *   knowledge this corpus should never be empty — this OVERRIDES
   *   `assertsCardinality()`'s exemption (a `.notExist()` rule that would
   *   otherwise pass silently on zero subjects reddens instead, since silent
   *   emptiness is exactly what the declaration rules out). Fails, naming the
   *   unmet declaration.
   * - `examined === 0`, no `.expectEmpty()` declared: the rule's own
   *   instrument is broken (a dead selector, an unreachable seam) — this is
   *   a configuration finding, unsuppressable (`bypassFilters`), not a silent
   *   pass. This is the guarantee ADR-009/010 exist for.
   * - `examined === 0`, `.expectEmpty()` declared: satisfied. Passes.
   * - `examined === 0`, `assertsCardinality()` true (and no `.expectNonEmpty()`
   *   override above): the rule's own conditions are satisfied BY emptiness
   *   (e.g. `.notExist()`) — a different exemption from `.expectEmpty()`,
   *   because it is a property of what the condition asserts, not a caller's
   *   declaration about the corpus. Passes, with no finding at all (not even
   *   a silent one — the condition already reported truthfully that it found
   *   nothing wrong).
   * - `examined > 0`, `.expectEmpty()` declared: the declaration has expired
   *   — a unit was examined despite the author's "this stays empty" claim.
   *   Fails, appending an expiry finding to whatever `collectViolations()`
   *   found (never replacing it — the underlying findings are still real).
   * - `examined > 0`, no declaration or `.expectNonEmpty()` (the ordinary
   *   case — `.expectNonEmpty()` has nothing left to assert once subjects
   *   exist): the rule's own violations stand as computed.
   */
  private evidencedViolations(): CollectResult {
    // ADR-025 clause 4: the native engine judges the rule; its evidenced receipt.
    return nativeEvidenced(this)
  }

  /**
   * Execute the rule with the given severity.
   * `.severity('error')` is equivalent to `.check()`.
   * `.severity('warn')` is equivalent to `.warn()`.
   */
  severity(level: 'error' | 'warn'): void {
    if (level === 'error') {
      this.check()
    } else {
      this.warn()
    }
  }

  /**
   * An independent copy of this builder.
   *
   * **A held selection is immutable** (a bug class ported alongside the
   * kernel — plan 0088 Phase 4, matching `ts-archunit`'s own documented
   * "bug 0016"). Before this, every chain method mutated `this` in place:
   *
   * ```ts
   * const repos = classes(p).that().extend('BaseRepository')
   * repos.that().haveNameEndingWith('Legacy').should().notExist().check()
   * repos.should().beExported().check()   // silently narrowed to Legacy too
   * ```
   *
   * A held selection reused for a second rule silently inherited the first
   * rule's narrowing, exclusions, and rule id — found live in this repo's own
   * test suite once the ADR-010 evidence gate stopped treating "examined
   * zero units because a stale narrowing ate the selection" as an ordinary,
   * silent pass. `because`/`rule`/`excluding`/`expectEmpty`/`expectNonEmpty`
   * on `TerminalBuilder`, and `that`/`addPredicate`/`addCondition` on
   * `RuleBuilder`, all return a copy rather than mutating `this`.
   *
   * Subclasses with additional fields beyond `TerminalBuilder`'s own MUST
   * override this (see `RuleBuilder.copy()`) and call `super.copy()` first.
   */
  protected copy(): this {
    const clone = shallowClone(this)
    clone.adoptFilterState(this)
    clone._metadata = this._metadata ? { ...this._metadata } : undefined
    return clone
  }

  /**
   * Give this builder independent copies of another's filter state.
   *
   * `copy()` shallow-copies every field via `Object.assign`, so without this
   * a copy would share its source's `_exclusions` array and `_silentIndices`
   * set by reference — `.excluding()` on one would silently mutate the
   * other, the exact hazard `copy()` exists to close, one field deeper.
   */
  protected adoptFilterState(source: TerminalBuilder): void {
    this._exclusions = [...source._exclusions]
    this._silentIndices = new Set(source._silentIndices)
  }

  /**
   * Subclasses implement this to collect and evaluate violations, and to
   * report how many units they examined (ADR-010) — counted at the family's
   * own examining seam, in whatever unit that family names as its own
   * (post-predicate subjects for `RuleBuilder`, bodies compared for
   * `SmellBuilder`, the key sets of both sides for `correspondence()`).
   * Called lazily during `.check()` / `.warn()`.
   */
  protected abstract collectViolations(): CollectResult

  /**
   * Is this rule's own assertion satisfied by an empty examined set, as a
   * matter of what it asserts (`.notExist()`-shaped), not a caller's
   * `.expectEmpty()` declaration? Default `false` — most families have no
   * such condition and stay covered by the ordinary zero-examined gate.
   * `RuleBuilder` overrides this to check its own `_conditions` against the
   * kernel's `assertsCardinality()` registry (ADR-010, `cardinality.ts`).
   */
  protected assertsCardinality(): boolean {
    return false
  }

  /**
   * For a cardinality rule that examined zero: the selector fault that makes
   * "zero" not the assertion holding, or `undefined`. Bug 0355's ruling: a fault
   * decidable from the glob text (bug 0362), or a path the instrument holds
   * files under that the rule never saw. NEVER "the glob matches nothing": that
   * is also what a holding ratchet looks like. Default: no diagnosis (bug 0460).
   */
  protected cardinalitySelectorFault(): SelectorFault | undefined {
    return undefined
  }
}
nativeSteps(TerminalBuilder)
