import type { ArchViolation } from '@nielspeter/eess'
import { violationsEmittedCount } from '@nielspeter/eess/internal'
import type { CheckOptions } from '@nielspeter/eess'
import type { RuleMetadata } from '@nielspeter/eess'
import { ArchRuleError } from '@nielspeter/eess'
import { nativeGlue, registerNativeRun, notJudgedByTheEngine } from './native-hooks.js' // prettier-ignore: one line (finding 4285)

/**
 * Context for executing a rule's terminal methods.
 * Shared across all builder types (RuleBuilder, SliceRuleBuilder,
 * SchemaRuleBuilder, ResolverRuleBuilder, PairFinalBuilder, SmellBuilder).
 */
interface ExecuteRuleContext {
  reason?: string
  /**
   * This rule's own sentence, deferred (bug 0258).
   *
   * A thunk rather than a string because `filterContext()` runs on every
   * terminal call and this is only read when an id-less rule turns out to have
   * an exclusion comment it cannot honour.
   */
  describe?: () => string
  metadata?: RuleMetadata
  exclusions?: (string | RegExp)[]
  silentIndices?: Set<number>
  unstatedIndices?: Set<number> | undefined
}

/**
 * Whether a caller aggregates and reports every finding itself.
 *
 * The CLI does: it collects across all rule files and calls `writeReport` once, so a
 * per-rule terminal that also writes produces the finding twice — measured on the real
 * CLI as two `Architecture Violation [1 of 1]` blocks with identical content while
 * `--format json` said 1 (bug 0029).
 *
 * **Only the findings the aggregator can actually recover may be suppressed**, which
 * means only the ones that travel on the thrown `ArchRuleError`. A `.warn()` whose
 * violations are ordinary does not throw, and the CLI never calls `.violations()` on a
 * self-executing rule file — so those exist nowhere else and must always be written or
 * they are lost outright.
 *
 * Default false, because the in-test path has no aggregator: nothing catches the error
 * and re-renders it, so `ArchRuleError.message` — a one-line summary by design — would
 * be all a reader gets, losing the finding's message, its remedy and the sentence
 * saying it cannot be suppressed.
 */
let callerAggregatesReports = false
let violationsWrittenHere = 0
export function noteWritten(n: number): void {
  violationsWrittenHere += n
} // prettier-ignore: what the native terminal wrote (finding 4285)

/**
 * Run `fn` with report aggregation on, restoring the previous value afterwards.
 *
 * **A dynamic extent, not a latch.** This replaced an exported
 * `setCallerAggregatesReports(on)` that the CLI called once and nothing ever set
 * back. Aggregation is a property of a RUN, and while `executeCheck` was the only
 * reader the difference was invisible — the CLI wanted suppression for its whole
 * life. It stopped being invisible the moment `deliver()` and `checkAll()` read it
 * too (bug 0203): measured, a preset called directly in a process that had already
 * run `runCheck` once emitted **6 violation blocks before and 0 after**. It still
 * threw, so nothing went falsely green — but the report, the `Why:` and the `Fix:`
 * were gone, with no signal that anything had been swallowed.
 *
 * Not an option on `CheckOptions`: a self-executing rule file writes `.check()`
 * with no arguments and a preset is called by the RULE FILE, not by the CLI, so
 * there is no per-call site the CLI could set. This is a property of who is
 * driving the run.
 *
 * Restores rather than clears, so nesting cannot switch a still-running outer
 * aggregation off.
 */
export async function withCallerAggregating<T>(fn: () => Promise<T>): Promise<T> {
  const previous = callerAggregatesReports
  callerAggregatesReports = true
  try {
    return await fn()
  } finally {
    callerAggregatesReports = previous
  }
}

/**
 * How many violations have actually been WRITTEN by either emitter, ever.
 *
 * Read as a delta across one rule file's evaluation, this answers the only
 * question the CLI's "your output was not filtered" notice may assert: *did
 * anything emit while that module was loading?*
 *
 * **This replaced an inverted signal, and the inversion was a measured defect.**
 * The first version counted the writes `executeCheck` SUPPRESSED and concluded
 * "then nothing leaked" from the absence of a suppression. That is a double
 * negative, and a rule file that suppresses one terminal while leaking through
 * another satisfies it while leaking — measured: a `report: 'warn'` preset plus a
 * silenced `.check()` in one file leaked 7 violation blocks and the notice stayed
 * silent. A silence built from a stale signal is worse than the false claim it was
 * introduced to fix, because the run says nothing at all.
 *
 * **Three emitters are counted, not two, and an earlier version of this docblock
 * got the list wrong.** It said `writeReport` was "used by `executeCheck`,
 * `executeWarn` and `check-all.ts`" — `executeWarn` does not call it. It writes
 * through `writeStderr` / `process.stdout.write` directly, with its own
 * json/github/terminal branching, so it moved neither counter and the leak
 * detector could not see it. Measured: a live `.warn()` beside a throwing
 * `.check()` under `--baseline` leaked its advisory findings in silence.
 *
 * The three: this module's `writeReport` (`executeCheck`, `check-all.ts`), this
 * module's `executeWarn` advisory write, and the kernel's `reportViolations`
 * (`finishPreset`). Missing any one reproduces the blind spot on that path — which
 * is exactly what happened, twice.
 *
 * That every emitter must be counted, and that nothing enforces it, is
 * [bug 0205](../../../../work/bugs/0205-four-emitters-restate-the-suppression-rule-and-disagree.md).
 */
/**
 * Is a caller aggregating reports for this run?
 *
 * Exposed so the two OTHER ts-side emitters can honour the same contract
 * `executeCheck` does: `presets/shared.ts`'s `deliver()` and `core/check-all.ts`.
 * Both used to emit unconditionally, so a preset or a `checkAll()` at module scope
 * printed its findings before the aggregating caller saw them — and the caller then
 * reported the same violations again off the throw. Bug 0203.
 */
export function callerAggregates(): boolean {
  return callerAggregatesReports
}

export function violationsWritten(): number {
  return violationsWrittenHere + violationsEmittedCount()
}

/**
 * Execute the terminal "check" action: apply options, format, throw on violations.
 */
export function executeCheck(
  violations: ArchViolation[],
  ctx: ExecuteRuleContext,
  _options?: CheckOptions,
): void {
  // ADR-025 clause 1 (finding 4285): the engine's terminal decided and wrote; this throws where it
  // always has. A list no engine terminal answered is refused by name: nothing filters it here.
  const stamped =
    nativeGlue('executeCheck()').replayed(violations) ?? notJudgedByTheEngine('executeCheck()')
  if (stamped.length > 0) throw new ArchRuleError(stamped, ctx.reason)
}

/**
 * Execute the terminal "warn" action: apply options, format, log to stderr.
 *
 * Advisory for ordinary violations, which are logged exactly as before and
 * never throw. **A `bypassFilters` configuration finding throws**, carrying
 * only those findings.
 *
 * `.warn()` says "this rule's violations are advisory". A finding that the
 * rule enforces nothing is not a violation of the rule — it reports that the
 * rule cannot fire — and there is nothing advisory about that. Leaving the
 * hole open would make `.warn()` the documented escape hatch for exactly the
 * class of finding this release exists to surface, on exactly the
 * gradual-adoption audience the docs point at it.
 *
 * The payload matters as much as the throw: an error carrying 200 warn-level
 * violations plus one meta-finding would make "these findings are true" false
 * for 200 of 201 entries. `.violations()` remains the non-throwing
 * programmatic surface.
 */
export function executeWarn(
  violations: ArchViolation[],
  ctx: ExecuteRuleContext,
  _options?: CheckOptions,
): void {
  // ADR-025 clause 1 (finding 4285): the engine's terminal decided and wrote; this throws the
  // configuration findings it carries, as it always has.
  const stamped =
    nativeGlue('executeWarn()').replayed(violations) ?? notJudgedByTheEngine('executeWarn()')
  const configFindings = stamped.filter((v) => v.bypassFilters === true)
  if (configFindings.length > 0) throw new ArchRuleError(configFindings, ctx.reason)
}

// The native terminal reads these through `native-hooks.ts`, so `native-collect.ts` imports no module that imports it.
registerNativeRun({ callerAggregates, noteWritten })
