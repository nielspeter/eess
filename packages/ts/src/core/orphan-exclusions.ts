/**
 * Exclusion comments that name a rule nobody declares —
 * [ts-archunit bug 0044](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0044-an-inline-exclusion-comment-has-no-feedback-channel.md).
 *
 * An entry of `.excluding()` that matches zero violations is a finding of its rule. An
 * inline `// eess-exclude` comment that names no rule at all has no equivalent, and **cannot get one on the
 * enforcement path**: comments are parsed only in files that already produced a
 * violation (`execute-rule.ts`'s `result.length > 0` gate), so a directive naming
 * a rule id that no longer exists is never even read. Rename a rule and every
 * comment naming the old id goes inert — silently, permanently.
 *
 * That is the failure v0.37.0's suppression disclosure does **not** cover. That
 * reports what a comment *did* silence; this reports a comment that silences
 * nothing.
 *
 * ## Why a diagnostic and not a finding
 *
 * [ADR-009](../../../../adr/009-agent-first-failure-surfaces.md) rule 1's migration
 * corollary: *"a warning is something you hope is read; a command is something
 * someone ran."* This cannot be a check-time finding without parsing every file
 * in scope on every run — the cost the `result.length > 0` gate exists to avoid —
 * so it goes where `doctor` already looks.
 *
 * ## It must see EVERY rule, and that is a real footgun
 *
 * The declared-id set is the union across all rule files. `doctor` diagnoses one
 * file at a time (`cli/commands/doctor.ts`), and a directive naming a rule
 * declared in a *different* file would be reported as an orphan if this were
 * called per file. So it is deliberately **not** part of `diagnose()`: it takes
 * every rule at once, and calling it with a subset produces false orphans.
 *
 * Same shape as `checkAll` versus a per-rule `.check()`, which this project
 * already documents: some facts are only true at the run boundary.
 *
 * ## What it does not catch — narrowed 2026-09-05
 *
 * This used to say it did not catch *"a directive whose rule id is correct but
 * whose placement is wrong — the other half of bug 0044"*, and that option 1
 * would cost a parse per file per rule. **Bug 0255 built it**, cheaper than that
 * estimate: `applyFilters` already parses the violating files, so tracking which
 * comments actually suppressed something is free, and one that suppressed
 * nothing is reported on stderr from the enforcement path. That covers the
 * misplaced-but-correct-id case, and the id-less case besides.
 *
 * What is left to this module is the case the enforcement path structurally
 * cannot see: a directive in a file that produced **no** violation. Comments are
 * only read where something already failed — the gate that keeps the cost
 * bounded — so a directive naming a renamed or deleted rule id sits in a clean
 * file forever, unread. That is what `doctor` is for, and it is why this reads
 * the whole project rather than one rule's violating files.
 */
import { nativeGlue } from './native-hooks.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal' // prettier-ignore: one line, so eess's line numbers stay
import type { DiagnosableRule } from './diagnose.js'

/**
 * How much of the project the caller actually looked at.
 *
 * `orphanExclusions` compares directives against the ids of the rules it is
 * handed. If that is a **subset** of the project's rules, a directive naming a
 * rule declared elsewhere looks orphaned — so a caller that knows it saw only
 * part of the project says so, and the advice carries the caveat.
 */
interface OrphanExclusionOptions {
  /** Rule files inspected, when the caller counted them. */
  readonly ruleFilesChecked?: number
  /** Rule files the caller believes exist, when it knows. */
  readonly ruleFilesTotal?: number
  /**
   * Called once per source file, with whether that file was parsed.
   *
   * Exists so a test can assert the cheap reject still applies. Deleting that
   * `continue` changes **cost and not behaviour**, so every functional test stays
   * green — which is how a 3.0x regression could ship unnoticed, and how two
   * separate attempts to measure it could both land on the wrong arm.
   */
  readonly onFileScanned?: (parsed: boolean) => void
}

/** One exclusion comment naming a rule id nothing declares. */
export interface OrphanExclusion {
  /** The rule id the comment names. */
  readonly ruleId: string
  /** The source file holding the comment. */
  readonly file: string
  /** The comment's line. */
  readonly line: number
  /** The sanctioned fix. */
  readonly advice: string
}

/**
 * Every exclusion comment in the project naming a rule id no rule declares.
 *
 * @param rules - **All** rules, across every rule file. A subset yields false
 *   orphans; see the module docstring.
 */
export function orphanExclusions(
  rules: readonly DiagnosableRule[],
  options?: OrphanExclusionOptions,
): OrphanExclusion[] {
  return nativeCalled(
    'orphanExclusions',
    '@nielspeter/eess-ts',
    nativePassed([rules, options]),
    () => {
      // Finding 4675: the engine reads the projects' comments (`native-diagnose.ts`).
      return nativeGlue('orphanExclusions()').orphanExclusions(rules, options)
    },
  )
}
