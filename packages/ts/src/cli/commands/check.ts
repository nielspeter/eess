import path from 'node:path'
import { detectFormat } from '@nielspeter/eess'
import { withBaseline } from '../../helpers/baseline.js'
import { diffAware } from '../../helpers/diff-aware.js'
import type { OutputFormat } from '@nielspeter/eess'
import { withCallerAggregating, violationsWritten, noteWritten } from '../../core/execute-rule.js'
import { nativeRuleFiles, standIn } from '@nielspeter/eess/internal'
import { resetEdgeCoverage } from '@nielspeter/eess/internal'
import { resetCommentSuppression } from '@nielspeter/eess/internal'
import { loadRuleFiles } from '../load-rules.js'
import { inRuleFile, inRunOf } from '../../native-readers.js'
import { handedRuleFiles } from '../handed-rule-files.js'

interface CheckArgs {
  ruleFiles: string[]
  baseline?: string
  changed: boolean
  base: string
  format: OutputFormat | 'auto'
  /** Use cache-busting imports for watch mode re-runs. */
  fresh?: boolean
  /** Apply deterministic fixes instead of only reporting (plan 0066). */
  fix?: boolean
  /** With `fix`, write to disk; otherwise dry-run (preview). */
  apply?: boolean
}

/**
 * Run architecture rules from the specified rule files.
 *
 * Unified pipeline (plan 0060): collect `.violations()` across every builder
 * (each stamped with its severity), apply baseline/diff, report ONCE, and set
 * the exit code from the error-severity count. Warns are reported but do not
 * fail. A rule file that throws `ArchRuleError` on import (a bare self-executing
 * preset call) is handled by a best-effort catch — error-severity only.
 */
export async function runCheck(args: CheckArgs): Promise<number> {
  // Per run: the tally is module state (the `diff-disclosure` pattern), and a
  // second `runCheck` in one process — the CLI's watch loop, or a test — must
  // not inherit the first run's rules.
  resetEdgeCoverage()
  resetCommentSuppression()
  const started = Date.now()
  const format: OutputFormat = args.format === 'auto' ? detectFormat() : args.format

  // `--fix` short-circuits the reporting pipeline: it renders what it changed
  // (or would change) instead of the findings, and its exit code is the count
  // of violations that have NO automatic fix — the real remaining failures.
  // eess's own capability (plan 0066); upstream has no equivalent and plan
  // 0165's engine copy dropped it. Restored in Phase 3.
  if (args.fix === true) {
    return await runFix(args.ruleFiles, args.apply === true, args.fresh)
  }
  // This command reports once, at the end, across every rule file. So a
  // self-executing rule file's own terminals must not also write the findings that
  // travel on their thrown error — see `withCallerAggregating`.
  //
  // A SCOPED extent, not a latch. It used to be a bare
  // a bare flag-set that nothing ever reset, which was harmless
  // while `executeCheck` was the only reader and stopped being harmless the moment
  // presets and `checkAll()` read it too: a preset called directly after a
  // `runCheck` in the same process went silent for the rest of that process.
  return withCallerAggregating(async () =>
    inRunOf(args.ruleFiles, async () => runCheckInner(args, format, started)),
  )
}

async function runCheckInner(
  args: CheckArgs,
  format: OutputFormat,
  started: number,
): Promise<number> {
  const baseline = args.baseline !== undefined ? withBaseline(args.baseline) : undefined
  const diff = args.changed ? diffAware(args.base) : undefined
  // Each rule file as this command finds it, handed to the kernel, whose end of the run gates,
  // counts, filters, reports and says what was checked (finding 5956, D2).
  const found = nativeRuleFiles()
  // Where the run began: every rule file is looked for from here, whatever one of them does (bug 0971).
  const from = process.cwd()
  for (const file of args.ruleFiles) {
    // TWO catches, at the two boundaries that can fail independently. Loading is
    // per file and can only be attributed to the file; evaluating is per builder,
    // so a single malformed rule must not take its twenty siblings in the same
    // file down with it — which one catch around the whole file would do
    // (bug 0025).
    let builders
    // Read before the module evaluates, so the delta below describes THIS file.
    const writtenBefore = violationsWritten()
    try {
      builders = await loadRuleFiles([file], { fresh: args.fresh, from })
    } catch (error: unknown) {
      // A user rule file that self-executes a throwing `.check()` at import surfaces its
      // violations rather than crashing: what it threw is handed to the kernel, which makes the
      // findings of it (`failureOrViolations`), says for a thrown terminal that the file stopped
      // there (`ruleFileTruncated`, bug 0029), and, where this run filters and the file printed
      // findings while it loaded, that the filters never reached them (`baselineNotApplied`, bug
      // 0199). Whether anything printed is measured here, as a delta over both emitters, which only
      // this host can read (finding 5988).
      found.failed(file, error, violationsWritten() > writtenBefore)
      continue
    }
    // A file that loaded cleanly and produced nothing is the alarm value the summary line exists
    // to print, so it is a finding (`ruleFileContributedNoRules`), the kernel's. Each builder is run
    // here, where the rule file is known, and its receipt handed over: the kernel gates it
    // (ADR-014, plan 0263 Phase 2) and locates a finding about the rule itself at the rule file
    // (bug 0026). A builder that throws is caught here, so a single malformed rule does not take
    // its siblings in the same file down with it (bug 0025).
    found.loaded(file)
    for (const builder of builders) {
      try {
        // Each rule is judged standing where the run began: the file's load, or the rule before, may have moved.
        standIn(from)
        found.receipt(inRuleFile(path.resolve(from, file), () => builder.violations()))
      } catch (error: unknown) {
        found.threw(error)
      }
    }
  }

  // The end of the run is the kernel's (finding 5956, D2): one option, one finding (plan 0074,
  // keyed by rule file), the baseline, the diff and its notice (plan 0071: the whole run's
  // suppression, `summary.reason` in JSON), the report once, the edge coverage and exclusion
  // comments' notices as footnotes (bug 0015), and on the terminal the summary line, whose mark,
  // count and exit code are three renderings of one fact, the error-severity findings left (bug
  // 0174's denominator). Its value is that count: warns are reported but never fail.
  // The run ends where it began: its report, and in watch mode the next run.
  standIn(from)
  const finished = found.finish(
    format,
    started,
    { baseline, diff },
    { baseline: args.baseline, changed: args.changed },
  )
  noteWritten(finished.written)
  return finished.count
}

/**
 * Apply deterministic fixes (plan 0066). Dry-run unless `write`. Returns the
 * count of violations that have no automatic fix.
 *
 * The remaining-count IS the exit code, deliberately: a run that fixed
 * everything it could and still leaves real findings must not exit 0 just
 * because it did some work. `applyFixes` skips overlapping edits rather than
 * guessing, and says how many it skipped — a silently-dropped edit would leave
 * the file half-repaired with a green run to match.
 *
 * **Clamped at 255, defensively.** `process.exitCode = 256` exits **0**
 * (measured), so a count assigned straight to `process.exitCode` wraps. That
 * cannot happen through today's wiring — `handleCheck` normalises this to `1`
 * (`packages/ts/src/cli/index.ts`) and neither `runCheck` nor `runFix` is
 * exported — so the clamp is defence for a future direct caller, not a hole
 * being closed. An earlier version of this note claimed the fail-open was live
 * at this door; two reviewers measured that it is not, and a comment that
 * manufactures a fail-open is the mirror image of the sin this repo exists to
 * catch.
 *
 * **Loads per rule file, like `runBaseline`** — plan 0263 Phase 2, third pass.
 * It used to take a flat `RuleBuilderLike[]` that `runCheck` had already
 * flattened, so the emitter finding printed as `  :0  …` with no path: bug
 * 0026's seam, reopened at the one door the phase claimed had closed it. Six
 * reviewers measured it independently. The file is in hand here for the same
 * reason it is in `runCheck`, and for the same purpose.
 */
async function runFix(ruleFiles: string[], write: boolean, fresh?: boolean): Promise<number> {
  // **The gate runs here too** (plan 0263 Phase 2): it calls `violations()` on every builder, so it
  // reaches the same verdict `runCheck` does. Each rule file as this command finds it is handed to
  // the kernel (finding 5988), which gates each builder where its rule file is known, refuses the
  // fixes of a builder whose receipt certifies nothing, of a rule file that could not be evaluated
  // and of one that contributed no rules, says so before writing anything, applies (or measures)
  // the rest, and lists what has no automatic fix.
  return (await handedRuleFiles(ruleFiles, { fresh })).fix(write)
}
