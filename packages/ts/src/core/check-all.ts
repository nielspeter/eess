import type { RuleBuilderLike } from '@nielspeter/eess'
import type { CheckOptions } from '@nielspeter/eess'
import { ArchRuleError, mergeCollectResults } from '@nielspeter/eess'
import {
  nativeCalled,
  nativePassed,
  nativeKernelCall,
  nativeViolationOf,
  nativeCheckAllFinished,
  isRecord,
} from '@nielspeter/eess/internal'
import { callerAggregates, noteWritten } from './execute-rule.js'
import { resetEdgeCoverage } from '@nielspeter/eess/internal'
import { resetCommentSuppression } from '@nielspeter/eess/internal'

/**
 * Run an array of rules (e.g. a spread preset) and throw one aggregated
 * `ArchRuleError` if any **error-severity** violation is found. Warn-severity
 * violations are reported but never throw — the same severity contract as the
 * CLI `check`. This is the test-file terminal for the returning form:
 *
 * ```ts
 * checkAll(layeredArchitecture(p, opts))
 * checkAll([...recommended(p), ...layeredArchitecture(p, opts)])
 * ```
 *
 * Each builder's `.violations()` already carries its stamped severity
 * (via `.asSeverity()`), so aggregation and severity are preserved across the
 * whole array — one readable error listing every error-severity violation.
 */
export function checkAll(rules: RuleBuilderLike[], options?: CheckOptions): void {
  return nativeCalled('checkAll', '@nielspeter/eess-ts', nativePassed([rules, options]), () => {
    // Per run, like `runCheck` — a second `checkAll` in one vitest file must
    // not inherit the first's rules.
    resetEdgeCoverage()
    resetCommentSuppression()
    // **The receipt survives the aggregation** — plan 0263 Phase 2, and the reason
    // ADR-014's row for this door stayed `pending` after plan 0235 shipped the
    // contract. This line used to be `rules.flatMap((rule) => rule.violations())`,
    // and a `flatMap` over receipts yields a bare array: every `examined` on the
    // floor, and the evidence gate never reached. Measured before the change,
    // `checkAll([{ violations: () => [] }])` returned silently — a rule file
    // exporting an evidence-free builder passed through this door without a word,
    // which is bug 0206's shape at a different seam.
    //
    // `mergeCollectResults` is the kernel's one merge (ADR-014 §7) and is
    // fail-closed **per member**, so one evidence-free builder among twenty is
    // named rather than absorbed by the others' counts.
    // **The empty array answers for itself, because the kernel's message cannot.**
    // `mergeCollectResults([])` is zero examined and undeclared, so the gate below
    // fires `emitter/pass-without-evidence` — correct. But that finding's remedy
    // names `expectEmpty: true` in a preset's report options and `.expectEmpty()`
    // on a builder, and at THIS door there is no preset and no builder to call it
    // on: `CheckOptions` carries `baseline`, `diff` and `format` only. A finding
    // whose every stated remedy is unreachable is ADR-009 rule 2's failure, and
    // `emitter-findings.ts` records that this exact message was once rewritten for
    // exactly that reason. Four reviewers caught it being recreated here.
    //
    // So this door states the remedy a `checkAll` caller can actually act on. The
    // finding stays unsuppressable and error-severity like its sibling; only the
    // text is this door's.
    if (rules.length === 0) {
      // The finding, its text and its remedy are the kernel's (finding 5956).
      const made: unknown = nativeKernelCall('checkAllEmptyViolation', [])
      if (!isRecord(made))
        throw new TypeError('eess-native answered checkAllEmptyViolation() with no finding')
      throw new ArchRuleError([nativeViolationOf(made)])
    }

    const receipt = mergeCollectResults(rules.map((rule) => rule.violations()))
    // ADR-008: this function owns its reporting, so the gate runs under `report: 'return'` and hands
    // the findings back instead of emitting them. An emitter finding carries `bypassFilters`, so it
    // survives both the baseline and the diff filter, and it is error-severity, so it rides the throw
    // at the bottom. One option, one finding (plan 0074): a preset fans a single bad option out
    // across every generated rule, and only an aggregation point can see that. `checkAll` filters
    // once for the whole array, so like the CLI it can state the real number the diff suppressed
    // (plan 0071).
    //
    // Bug 0203: what rides the throw (the ERROR-severity subset) is left to a caller that
    // aggregates; warn-severity findings ride nothing, so they are always written (ADR-008's
    // amendment). In a test file nobody aggregates, and everything is written.
    //
    // The gate, the filters, the report and its notices are the kernel's end of a run, one body with
    // the command line's (finding 5956, D2).
    const { errors, written } = nativeCheckAllFinished(receipt, options, callerAggregates())
    noteWritten(written)
    if (errors.length > 0) {
      throw new ArchRuleError(errors)
    }
  })
}
