import type { ArchViolation } from './violation.js'
import { isRecord } from './type-guards.js'
import {
  called as nativeCalled,
  heldData,
  kernelCall,
  kernelKept,
  passed as nativePassed,
} from './native-seam.js'

/**
 * A diff filter that restricts violation reporting to files
 * changed since a base branch.
 *
 * IMPORTANT: Rules evaluate the FULL project (needed for cross-file
 * rules like cycles and layer ordering). Only the REPORTING is filtered
 * to changed files. This ensures correctness — a new file that creates
 * a cycle is detected even though the cycle involves unchanged files.
 *
 * What it holds is what the native kernel read from git; the kernel filters (finding 5209).
 */
export class DiffFilter {
  private readonly changedFiles: Set<string> | null

  /**
   * The branch this filter diffed against, for the suppression notice plan
   * 0071 added. Defaulted rather than required: the constructor is public API
   * (`src/index.ts` exports `DiffFilter`), so an existing
   * `new DiffFilter(files)` must keep compiling.
   */
  readonly baseBranch: string

  constructor(changedFiles: Set<string> | null, baseBranch: string = 'the base branch') {
    this.changedFiles = changedFiles
    this.baseBranch = baseBranch
  }

  /**
   * Filter violations to only those in changed files (a configuration finding, or one any of whose
   * related files changed, is kept). If changedFiles is null (git error), returns all violations
   * unfiltered.
   */
  filterToChanged(violations: ArchViolation[]): ArchViolation[] {
    const kept = kernelCall('DiffFilter.filterToChanged', [
      heldData(this, () => diffHeld(this)),
      violations,
    ])
    // `null`: git could not say what changed, and the list is handed back as it came.
    return kept === null ? violations : kernelKept(violations, kept)
  }

  /** Number of changed files detected, or -1 if diff unavailable */
  get size(): number {
    return this.changedFiles === null ? -1 : this.changedFiles.size
  }
}

/** What a `DiffFilter` holds, as the native kernel reads it back (its own state, read by name). */
export function diffHeld(d: DiffFilter): Record<string, unknown> {
  const changed = d['changedFiles']
  return { changed: changed === null ? null : [...changed], baseBranch: d.baseBranch }
}

/**
 * Create a diff filter from git, comparing HEAD against a base branch: the native kernel runs
 * `git diff --name-only <base>...HEAD` in the working directory and resolves each path (finding
 * 5209). Not a git repository, or no such branch: every violation is reported, and it says why.
 *
 * @param baseBranch - The base branch to diff against (default: 'main')
 * @returns A DiffFilter for use with check(\{ diff \})
 *
 * @example
 * // Only report violations in files changed since main
 * classes(p).should().notContain(call('eval')).check(\{ diff: diffAware('main') \})
 */
export function diffAware(baseBranch?: string): DiffFilter {
  const given = nativePassed([baseBranch])
  if (baseBranch === undefined) baseBranch = 'main'
  return nativeCalled('diffAware', '@nielspeter/eess', given, () => {
    const read = kernelCall('diffAware', [baseBranch])
    const held = isRecord(read) ? read : {}
    const changed = held['changed']
    return new DiffFilter(Array.isArray(changed) ? new Set(changed.map(String)) : null, baseBranch)
  })
}
