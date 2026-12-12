import { type ArchViolation, type PresetBaseOptions } from '@nielspeter/eess'
// The seam's recorder (ADR-025 clause 2, finding 5495): the preset records its own call where it is
// defined, as the kernel's exported functions record theirs, however it is imported. The kernel's
// `enginePreset` records it and finishes the engine's receipt: one body for eess-md's two presets
// the engine judges whole (finding 5894).
import { nativeEnginePreset, nativePassed } from '@nielspeter/eess/internal'
// ADR-022: a preset is built from the md root's public blocks, as an adopter's rule is.
import type { Corpus } from '../index.js'

/**
 * Options for `adrEnforcement` — an OPINIONATED preset implementing the EESS
 * enforcement-tier model (a `## Enforcement` table with tier + mechanism +
 * status). Teams whose ADRs differ compose their own gate from the generic
 * primitives (`haveSection`, `haveTable`, `haveTableRowsSatisfying`, `resolve`).
 */
export interface AdrEnforcementOptions extends PresetBaseOptions {
  /** Glob selecting ADR files. Default `docs/adr/**`. */
  readonly dir?: string
  /** Heading of the enforcement section. Default `/^enforcement$/i`. */
  readonly section?: string | RegExp
  /** Header patterns locating the tier/mechanism/status columns. */
  readonly columns?: { tier: RegExp; mechanism: RegExp; status: RegExp }
  /** Valid tier numbers. Default `[1,2,3,4,5]`. */
  readonly tiers?: readonly number[]
  /**
   * Verify that the file paths a Mechanism cell cites exist. Default `true`.
   *
   * A cited `it('…')` **title** is not resolved here. Whether it names a real test is
   * `eess-crossvalidate`'s `adrCitationsResolve`, which reads the test AST: a markdown
   * dialect reading test files as text matched `it('r')` against any test beginning with
   * `r`, and could not tell a commented-out test from a live one (bug 0111). Run that
   * check too if your ADRs cite test titles.
   */
  readonly verifyCitations?: boolean
}

/**
 * OPINIONATED preset: gate a repo's ADRs on the EESS enforcement-tier model.
 * Gates on *declaration* — an ADR fails for a missing `## Enforcement` table, a
 * clause with no valid tier, or (when `verifyCitations`) a cited file path that
 * doesn't exist; a soft-tier clause declared as such passes.
 *
 * Emits per-rule ids so `overrides` can downgrade/disable individual checks.
 *
 * The citation check resolves one form, a backticked file path: a name with a `/`, one that
 * starts with a dot, or one whose extension is a file's; a dotted identifier (`it.skip`,
 * `process.env`) is not one (bug 0447). A cited `it('…')`
 * title is `eess-crossvalidate`'s `adrCitationsResolve` to resolve, against the
 * test AST (bug 0111). A Mechanism cell that cites something else (a rule id in
 * your own architecture tool, a CI job) is not resolved here, and this preset
 * takes no plugin for it: what counts as a live id is your fact, not the
 * corpus's. Compose that check from `rows()` + `correspondence()` against the
 * set you hold — the worked recipe is "Citing something that is not a file or
 * a test" on the `eess-md` docs page.
 */
export function adrEnforcement(corpus: Corpus, options?: AdrEnforcementOptions): ArchViolation[] {
  const given = nativePassed([corpus, options])
  if (options === undefined) options = {}
  // Judged whole by eess-md's engine (finding 5209): its rules, their merged receipt and what they
  // write are the engine's, for the call recorded here (finding 5495).
  void corpus
  return nativeEnginePreset('adrEnforcement', '@nielspeter/eess-md/rules/adr', given, options)
}
