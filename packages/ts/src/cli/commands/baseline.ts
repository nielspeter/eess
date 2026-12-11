import { handedRuleFiles } from '../handed-rule-files.js'

interface BaselineArgs {
  ruleFiles: string[]
  output: string
}

/**
 * Generate a baseline file from current rule violations.
 *
 * Loads per rule file and gates each builder, then hands what survives to
 * `generateBaseline`. It used to say "wraps existing APIs: collectViolations +
 * generateBaseline" and no longer calls `collectViolations` — that helper is
 * still exported and still ungated, which is a stated residual, not this
 * command's route.
 */
export async function runBaseline(args: BaselineArgs): Promise<number> {
  // Per rule file, as `runCheck` loads them (bug 0025): a rule file whose import throws, or a
  // builder whose `violations()` throws, is a finding of its own, and the other files' rules are
  // still baselined. Each rule file as this command finds it is handed to the kernel (finding
  // 5988), which gates each builder where its rule file is known (plan 0263 Phase 2: a baseline is
  // a persisted verdict, never minted from a builder that certified nothing), counts a rule file
  // that loaded no rules (`ruleFileContributedNoRules`), writes the baseline of what can be
  // accepted, says its delta first (plan 0071), lists what could NOT be baselined with its rule
  // file, and answers 1 when anything was refused, as `doctor` does (an agent reads `exit 0` as
  // "nothing to do"). What writing the file threw is thrown, as `generateBaseline` threw it.
  return (await handedRuleFiles(args.ruleFiles)).baseline(args.output)
}
