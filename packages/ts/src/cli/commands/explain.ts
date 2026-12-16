import { isDescribable, nativeCommandEnded } from '@nielspeter/eess/internal'
import { loadRuleFiles } from '../load-rules.js'
import { inRunOf } from '../../native-readers.js'

interface ExplainArgs {
  ruleFiles: string[]
  markdown?: boolean
  /** Explain output format: 'json' (default), 'markdown', or 'agent'. */
  format?: string
}

/**
 * Dump all active rules as structured JSON or markdown.
 */
export async function runExplain(args: ExplainArgs): Promise<void> {
  // `check` and `doctor` both wrap this load; a rule file that fails to load here used to leave
  // Node's own `ERR_MODULE_NOT_FOUND` stack on stderr with no mention of which file or why (bug
  // 0223). It fails closed either way; the reader is told what happened.
  let builders
  try {
    builders = await inRunOf(args.ruleFiles, async () => loadRuleFiles(args.ruleFiles))
  } catch (error: unknown) {
    const thrown = error instanceof Error ? error.message : String(error)
    const request = { run: 'eess-ts-explain', files: args.ruleFiles, thrown }
    process.exitCode = nativeCommandEnded('eess-ts explain', request)
    return
  }
  // Each describable builder's own words; the grouping, the formats and what is written are the
  // kernel's (finding 5988).
  const descriptions = builders.filter((b) => isDescribable(b)).map((b) => b.describeRule())
  const format =
    args.format === 'agent'
      ? 'agent'
      : args.markdown === true || args.format === 'markdown'
        ? 'markdown'
        : 'json'
  nativeCommandEnded('eess-ts explain', { run: 'eess-ts-explain', descriptions, format })
}
