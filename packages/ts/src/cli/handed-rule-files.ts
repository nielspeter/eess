import path from 'node:path'
import { nativeRuleFiles, standIn } from '@nielspeter/eess/internal'
import { loadRuleFiles } from './load-rules.js'
import { inRuleFile, inRunOf } from '../native-readers.js'

/**
 * Each rule file as a command that reports once finds it, handed to the kernel's end of the run
 * (`nativeRuleFiles`, finding 5988): loaded one at a time, so a rule file whose import throws is a
 * finding of its own and the other files still run (bug 0025); each builder run where its rule file
 * is known, a builder that throws caught on its own. `check --fix` and `baseline` end what this
 * answers; `check` keeps its own loop, which also measures what a rule file printed while it loaded.
 */
export async function handedRuleFiles(
  ruleFiles: string[],
  options?: { fresh?: boolean },
): Promise<ReturnType<typeof nativeRuleFiles>> {
  return inRunOf(ruleFiles, async () => {
    const found = nativeRuleFiles()
    // Where the run began: every rule file is looked for from here, whatever one of them does (bug 0971).
    const from = process.cwd()
    for (const file of ruleFiles) {
      let builders
      try {
        builders = await loadRuleFiles([file], { ...options, from })
      } catch (error: unknown) {
        found.failed(file, error, false)
        continue
      }
      found.loaded(file)
      for (const builder of builders) {
        try {
          standIn(from)
          found.receipt(inRuleFile(path.resolve(from, file), () => builder.violations()))
        } catch (error: unknown) {
          found.threw(error)
        }
      }
    }
    standIn(from)
    return found
  })
}
