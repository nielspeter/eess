import path from 'node:path'
import type { DiagnosableRule } from '../../core/diagnose.js'
import { nativeGlue } from '../../core/native-hooks.js'
import { isArchRuleError } from '@nielspeter/eess'
import { loadRuleFiles } from '../load-rules.js'
import { inRuleFile, inRunOf } from '../../native-readers.js'
import { nativeCommandEnded, standIn } from '@nielspeter/eess/internal'
import { orphanExclusions } from '../../core/orphan-exclusions.js'

interface DoctorArgs {
  ruleFiles: string[]
  format: 'terminal' | 'json'
}

/**
 * Report what each rule cannot enforce, without evaluating their conditions.
 *
 * It DOES materialize each rule's selection, as of plan 0096: "this rule examined
 * nothing" is a fact about the selection, and the preview for 0098's floor has to
 * read the same computation the floor will. The docstring used to say "without
 * running any of them" and that stopped being true.
 *
 * **Supported and scoped** since plan 0077, which settled the keep-or-retire
 * question 0069 left open. It diagnoses rule files the CLI can **load** — the
 * `arch.rules.ts` shape `init` scaffolds, which `getting-started.md` calls the
 * default path. Rules hosted in a vitest or jest file cannot be imported outside
 * their runner; `diagnose()` is the answer there and reports the same findings.
 *
 * **Why the command earns its slot:** a **dead glob**. A rule whose selector can
 * never match certifies nothing, and `check` never calls `diagnose()` — measured,
 * `check` exits 0 with no output on such a rule while this reports it and exits
 * 1. Until 0069's R3b turns that into a check-time failure, this and `diagnose()`
 * are the only surfaces that see it.
 *
 * Not a build gate (0069): `check` is the gate.
 */
export async function runDoctor(args: DoctorArgs): Promise<number> {
  // Per file, not one flat array: the loop is the only place that knows which file a rule came
  // from (bug 0026). A rule file that self-executes a throwing `.check()` at import, or that cannot
  // be loaded at all, is a load failure reported by identity, never a crash that abandons the
  // remaining files nor a clean bill of health (plan 0070 round 2). What is said of each, the
  // orphan exclusions after every file (bug 0044), the report in either format and the exit code
  // are the kernel's (finding 5988), and so is whether a rule file that could not be loaded imports
  // a test runner (`importsTestRunner`, read of the file at its path, finding 6004).
  const files: Record<string, unknown>[] = []
  const rules: DiagnosableRule[] = []
  await inRunOf(args.ruleFiles, async () => {
    // Where the run began: every rule file is looked for from here, whatever one of them does (bug 0971).
    const from = process.cwd()
    for (const file of args.ruleFiles) {
      let count = 0
      try {
        const loaded = await loadRuleFiles([file], { from })
        // One at a time: a rule file may export more rules than a call takes arguments (bug 0667).
        for (const rule of loaded) rules.push(rule)
        count = loaded.length
        standIn(from)
        // `diagnose()`, and what meets each glob that the rules forbid an import by.
        const { findings, targets } = inRuleFile(path.resolve(from, file), () =>
          nativeGlue('diagnose()').diagnosis(loaded),
        )
        files.push({ file, rules: count, findings, targets })
      } catch (error: unknown) {
        const atImport = isArchRuleError(error)
        const message = error instanceof Error ? error.message : String(error)
        files.push({ file, rules: count, threw: { atImport, message } })
      }
    }
  })
  // The scope is passed, so the advice can say what it checked: a directive naming a rule of a
  // rule file not given here is not called an orphan without saying so.
  const orphans =
    args.ruleFiles.length === 0
      ? []
      : orphanExclusions(rules, { ruleFilesChecked: args.ruleFiles.length })
  const request = { run: 'eess-ts-doctor', files, orphans, format: args.format }
  return nativeCommandEnded('eess-ts doctor', request)
}
