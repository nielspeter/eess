import { nativeGlue } from './native-hooks.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal' // prettier-ignore: one line, so eess's line numbers stay
import type { ArchProject } from './project.js'
import type { GlobPosition } from '@nielspeter/eess'
import type { GlobFault } from './glob-diagnosis.js'
import type { OnDisk } from './disk-set.js'
import type { RuleBuilderLike } from '@nielspeter/eess'
import type { GlobNode } from '@nielspeter/eess'

/**
 * Anything `diagnose()` can inspect: a rule that can describe its globs.
 *
 * Structural rather than `TerminalBuilder`, so a caller can pass the same
 * `RuleBuilderLike[]` array they already hand to `checkAll` without any
 * of it being coupled to a class.
 */
export interface DiagnosableRule extends RuleBuilderLike {
  globs?: () => readonly GlobNode[]
  describeRule?: () => { rule: string; id?: string }
  /**
   * Whether this rule asserts anything about what it selected.
   *
   * A method rather than a look at `_conditions`: that field is protected, and
   * reading it would need a type assertion (ADR-005) to duck-type a private
   * name that no subclass is obliged to keep. Optional, because only the
   * predicate/condition builders can be in the condition-less state at all —
   * the rest take their condition as a constructor argument.
   */
  assertsSomething?: () => boolean
  /**
   * The remedy for this rule's assertion-less state. When present, `diagnose`
   * reports it VERBATIM as the finding's advice, so the doctor and the
   * configuration finding the gate raises at runtime carry the same string by
   * construction (plan 0070) — they were measured diverging, and two texts for
   * one state is a trust problem for an agent diffing them. Absent, the base
   * `TerminalBuilder` text is used, from the one place that owns it.
   */
  assertionAdvice?: () => string
  /** The project this rule was built against. */
  getProject?: () => ArchProject | undefined
  /**
   * How many units this rule's family examined — plan 0096.
   *
   * PUBLIC because `DiagnosableRule` is structural: a protected member cannot
   * satisfy it, which is the recorded reason `assertsSomething()` is public.
   *
   * The unit differs per family and each names its own (ADR-010 part 1), but
   * every family answers it from the SAME method its `collectViolations()` uses
   * — not a parallel derivation. A first attempt at this plan let the two
   * diverge and they disagreed within one commit.
   *
   * Calling it RUNS that materialization. `diagnose()` and `doctor` used to
   * promise they reported "without running any of them"; that sentence changed
   * with this plan, in the docs as well as here.
   */
  examinedUnits?: () => number
  /**
   * Whether this rule's emptiness was DECLARED — plan 0097, read here by 0096.
   *
   * Public for the same structural reason as `assertsSomething()`. Without it
   * the preview reports a finding on a rule the gate will accept, and tells the
   * reader to do the thing they already did.
   */
  declaresEmpty?: () => boolean

  /**
   * This rule's own zero-subjects advice — plan 0099.
   *
   * When present, reported VERBATIM, exactly as `assertionAdvice()` is and for
   * the identical reason plan 0070 recorded: the doctor and the finding the gate
   * raises must carry the same string **by construction**, because two texts for
   * one state is a trust problem for an agent diffing them.
   *
   * Measured before this seam existed: `check()` said "a declaration is an
   * assertion, not a silencer" while `doctor` still said "the declaration is not
   * itself checked yet ... A later release makes this state fail at check time" —
   * in the release that makes it fail, on the surface ts-archunit's `docs/upgrading.md` tells
   * people to run first.
   */
  zeroSubjectsAdvice?: () => string

  /**
   * How this family spells the declaration. Absent means the generic
   * `.expectEmpty()`, which is a `TypeError` on `crossProject` — see
   * `TerminalBuilder.emptyDeclarationAdvice()`.
   */
  emptyDeclarationAdvice?: () => string

  /**
   * Whether a condition on this rule declares emptiness as its PASSING state —
   * `.notExist()` and friends. Zero examined is the assertion succeeding, so the
   * evidence check must not report it. See `TerminalBuilder.assertsCardinality()`
   * for why this is separate from `declaresEmpty()`.
   */
  assertsCardinality?: () => boolean

  /**
   * This rule's own adequacy advice — plan 0102.
   *
   * Distinct from `zeroSubjectsAdvice`: that covers `examinedUnits() === 0`.
   * This covers a rule whose evidence is non-empty but which is structurally
   * unable to ever produce a finding as configured (bug 0077(A) — a
   * divergence-policing detector on a majority-less corpus). Returns the empty
   * string for any rule that is not inert, so `diagnose()` reports nothing for
   * a healthy control. Reported VERBATIM, exactly as `zeroSubjectsAdvice` is,
   * for the same plan-0070 reason: the preview and the check-time finding must
   * carry the same string by construction, not two texts for one state.
   */
  inertAdvice?: () => string

  /**
   * This rule's own deferred-warning advice — plan 0090.
   *
   * A DEFERRED warning (`.asSeverity('warn', { accepted })`) stays `warn` only
   * for violations whose subject is in `accepted`; this reports when a CURRENT
   * violation is not — the exact regression an accepted list exists to catch.
   * Returns `''` for an advisory warning, for a rule at `'error'` severity, and
   * for a deferred warning whose findings are all still accepted, matching
   * `inertAdvice`/`zeroSubjectsAdvice`'s own precedent: reported VERBATIM, so
   * `doctor`'s preview and `checkAll()`/CLI `check`'s eventual failure carry the
   * same string by construction.
   */
  deferredWarningAdvice?: () => string
}

/** One thing wrong with one rule, named specifically enough to fix. */
export interface DiagnosticFinding {
  /**
   * `'project-empty'` — the project loaded no files, so nothing can match and
   * the globs are not the fault (bug 0031); `'dead-glob'` — a glob that can
   * never match, or one that forbids an import (`notImportFrom()`,
   * `onlyHaveTypeImportsFrom()`; `position` is `'condition'`) and that nothing
   * meets: no file of the project, no import, no package, no file on disk (plan
   * 1248); `'no-condition'` — a rule
   * that asserts nothing; `'project-unknown'` — a rule whose globs could not
   * be checked because it cannot name the project it was built against.
   */
  readonly kind:
    | 'dead-glob'
    | 'no-condition'
    | 'project-unknown'
    | 'project-empty'
    /**
     * A rule that examined **zero units** while its project loaded files, and
     * for which nothing else explained the emptiness — plan 0096.
     *
     * The preview for plan 0098, which makes the same state FAIL. Distinct from
     * `'project-empty'` (the instrument loaded nothing) and from `'dead-glob'`
     * (a glob the author wrote matches nothing): this is the family's OWN
     * filters removing everything, including defaults the author never wrote.
     *
     * It lands in `diagnose()` rather than in `doctor` so that a rule file
     * importing a test runner — which `doctor` cannot load, ADR-009 rule 1's
     * corollary — still gets a preview: `expect(diagnose(rules)).toEqual([])`
     * runs inside the consumer's own suite.
     */
    | 'zero-subjects'
    /**
     * A rule whose evidence is non-empty but which is structurally unable to
     * ever produce a finding as configured — plan 0102. Distinct from
     * `'zero-subjects'`: that fires when `examinedUnits() === 0`; this fires
     * when `examinedUnits() > 0` but the family's own adequacy predicate
     * (`inertAdvice?()`) says the rule can never fail regardless. ADR-009's
     * Notes hand this class to ADR-008 explicitly: "a check can examine 500
     * subjects and still assert nothing worth knowing."
     */
    | 'inert'
    /**
     * An inline `// eess-exclude` comment naming a rule id no rule
     * declares, so it suppresses nothing — [ts-archunit bug 0044](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0044-an-inline-exclusion-comment-has-no-feedback-channel.md).
     *
     * Produced by `orphanExclusions()`, never by `diagnose()`: it needs every
     * rule at once, and `diagnose()` is called per rule file.
     */
    | 'orphan-exclusion'
    /**
     * A DEFERRED warning (`.asSeverity('warn', { accepted })`) whose current
     * findings are not all covered by `accepted` — plan 0090. The preview for
     * the escalation `.violations()`/`checkAll()`/CLI `check` already apply: one
     * of those findings will report at `error` severity the moment this rule
     * runs. Distinct from `'inert'` and `'zero-subjects'`, which are about
     * whether a rule can ever fail; this is about a rule that already fails,
     * previewed before the run that discovers it does.
     */
    | 'deferred-warning'
  /** The rule's id if it has one, else its assembled description. */
  readonly rule: string
  /** Where the glob was written: `resideInFolder("**\/src/x/**")`. */
  readonly origin?: string
  readonly glob?: string
  readonly position?: GlobPosition
  readonly fault?: GlobFault
  readonly onDisk?: OnDisk
  /** The sanctioned fix, or an honest list of causes where none is verifiable. */
  readonly advice: string
  /**
   * For `'orphan-exclusion'`, the line the comment sits on.
   */
  readonly line?: number
  /**
   * For `'orphan-exclusion'`, the **source** file holding the comment.
   *
   * Distinct from `ruleFile`, which names where a *rule* was written. An earlier
   * revision reused `ruleFile` for this and gave JSON consumers two different
   * things under one name depending on `kind`.
   */
  readonly sourceFile?: string
  /**
   * The rule file this rule was written in, when the caller knows it.
   *
   * `diagnose()` never sets this — it is handed rules, not files, and inventing
   * a path it cannot verify is the thing this library exists to stop. `doctor`
   * sets it, because its loop over rule files is the only place the mapping
   * exists (bug 0026: `docs/cli.md` claimed identities "in which rule" and that
   * was true of a dead glob's position and false of every `no-condition`
   * finding, whose only identity was a prose sentence).
   */
  readonly ruleFile?: string
}

/**
 * Report what each rule cannot enforce, without evaluating their conditions.
 *
 * It DOES materialize each rule's selection, as of plan 0096 — "this rule
 * examined nothing" is a fact about the selection. The docstring said "without
 * running any of them" and that stopped being true; it is the IDE-hover contract
 * for an exported function, so it is corrected here and not only in `docs/`.
 *
 * As of plan 0102, one family's `inertAdvice?()` goes further than selection:
 * `inconsistentSiblings` walks every sibling body's AST to answer it (the same
 * work `check()` does), so for that one family this IS evaluating the
 * condition, not just counting what would be handed to it (review: architect).
 * Still no `Condition.evaluate()` call — the boundary this docstring's
 * predecessor drew — but "without evaluating" is no longer exactly right for
 * every family, and is corrected here rather than left for the next reader to
 * discover by profiling `doctor`.
 *
 * The in-process half of `doctor`. It exists because rules written inside
 * vitest are a co-equal documented path (`docs/running-in-tests.md`), and a
 * CLI-only diagnostic would leave half the users unable to measure before R3
 * flips anything — which is the one job R2a has.
 *
 * Reports **identities, never totals**: which glob, in which rule, at which
 * position. A count is a snapshot, and under ADR-009 rule 4 a snapshot is the
 * thing that rots. Callers who want a number can take `.length`.
 */
export function diagnose(
  rules: readonly DiagnosableRule[],
  project?: ArchProject,
): DiagnosticFinding[] {
  return nativeCalled('diagnose', '@nielspeter/eess-ts', nativePassed([rules, project]), () => {
    // Finding 4675: the engine diagnoses (`native-diagnose.ts`).
    return nativeGlue('diagnose()').diagnose(rules, project)
  })
}
