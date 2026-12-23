import { detectFormat, isArchConfigError } from '@nielspeter/eess'
import type { ArchViolation, OutputFormat } from '@nielspeter/eess'
import { nativeReportingRun, standIn } from '@nielspeter/eess/internal'
import { basename } from 'node:path'
import { loadRuleFiles, type LoadOptions, type RuleBuilderLike } from '../load-rules.js'

export interface CheckArgs {
  ruleFiles: string[]
  format: OutputFormat | 'auto'
  fresh?: boolean
}

/**
 * A rule file the loader refused — bug 0269.
 *
 * Its message is the loader's own, verbatim: that text names the offending entry
 * by index and says what a builder must be, which is exactly what the reader
 * needs and is not this function's to paraphrase.
 */
function ruleFileMisconfigured(file: string, detail: string): ArchViolation {
  return {
    rule: 'rule file: misconfigured',
    ruleId: 'cli/rule-file-misconfigured',
    // BASENAME: with the full path here the terminal rendered `<path>:1 — <path>`,
    // the same string twice on one line. `eess-ts` uses the basename for the
    // same reason, recorded in its own finding module.
    element: basename(file),
    file,
    line: 1,
    message: `${basename(file)} could not be loaded, so its rules enforced nothing in this run.`,
    because:
      'a rule file that cannot be loaded enforces nothing, and a silent skip is a green gate over an absent rule',
    // The loader's own text names the offending entry by index and says what a
    // builder must be. That IS the fix, so it is the suggestion rather than a
    // paraphrase of it.
    suggestion: detail,
    bypassFilters: true,
  }
}

/**
 * A rule file that loaded and contributed no rules — bug 0269.
 *
 * `eess-ts` has `ruleFileContributedNoRules` for this; the mermaid dialect had
 * no equivalent and simply counted zero. Unsuppressable, because a file that
 * enforces nothing is a configuration fault rather than a finding about a
 * diagram.
 */
function contributedNoRules(file: string): ArchViolation {
  return {
    rule: 'rule file: contributed no rules',
    ruleId: 'cli/rule-file-contributed-no-rules',
    element: basename(file),
    file,
    line: 1,
    message: `${basename(file)} loaded but contributed no rules, so this run enforced nothing from it.`,
    because:
      'a rule file that contributes no rules cannot fail, and a gate that cannot fail is worth less than no gate',
    // `message` says what happened, `because` why it matters, `suggestion` what
    // to do — the split `eess-ts` uses and `CLAUDE.md` promises ("every violation
    // surfaces its rationale, a `Fix:` line, and a `Docs:` link where present").
    // The first cut put the whole remedy in `message` and left `suggestion`
    // unset, so the terminal printed no `Fix:` and a JSON consumer keying on
    // `suggestion` got null.
    suggestion:
      'Export the builders you meant to check: `export default [ …builders ]`, or a ' +
      'function returning that array. A single un-arrayed builder is not accepted. ' +
      'If the file is deliberately empty, delete it rather than leaving a rule file ' +
      'that enforces nothing.',
    bypassFilters: true,
  }
}

export async function runCheck(args: CheckArgs): Promise<number> {
  const started = Date.now()
  const format: OutputFormat = args.format === 'auto' ? detectFormat() : args.format

  // Where the run began: every rule file is looked for from here, whatever one of them does (bug 0971).
  const from = process.cwd()
  const loadOptions: LoadOptions = { fresh: args.fresh, from }

  // **Per rule file, and through the receipt** — bug 0269: each builder's `violations()`, the
  // receipt every builder carries, handed to the kernel's gate, never a `check()` whose throws are
  // counted. Per file rather than over one flat array, so a finding about a rule itself names the
  // rule file it came from (bug 0026). Each rule is reported as it comes, and the run counts the
  // rules that failed and the findings about a rule FILE apart, and says what was checked: the
  // kernel's run (finding 5956, D2).
  const run = nativeReportingRun(format)
  for (const file of args.ruleFiles) {
    let builders: RuleBuilderLike[]
    try {
      builders = await loadRuleFiles([file], loadOptions)
    } catch (error: unknown) {
      // A misconfigured rule file is a FINDING, not a stack trace: the loader rejects a
      // non-builder loudly, and without this catch that reached the adopter as an uncaught
      // `ArchConfigError` and abandoned every remaining rule file. `eess-ts` reports the same
      // class as `ruleFileMisconfigured`; this is its counterpart.
      if (!isArchConfigError(error)) throw error
      run.fileFinding(file, ruleFileMisconfigured(file, error.message))
      continue
    }
    // A rule file that loads cleanly and contributes nothing enforces nothing: measured before
    // this, `export default []` printed a green tick over a zero denominator.
    if (builders.length === 0) {
      run.fileFinding(file, contributedNoRules(file))
      continue
    }
    for (const builder of builders) {
      // Each rule is judged standing where the run began: the file's load, or the rule before, may have moved.
      standIn(from)
      run.rule(file, builder.violations())
    }
  }
  // The run ends where it began: in watch mode, the next run.
  standIn(from)

  // The denominator, so a fast green is provably non-vacuous, on the terminal only (JSON and
  // GitHub annotations on stdout stay machine-clean); the count of what failed.
  return run.finish(args.ruleFiles.length, started)
}
