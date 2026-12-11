import { finishPreset, type PresetReportOptions, type CollectResult } from '@nielspeter/eess'
import { nativeReceipt, nativeTestCitation, nativeSites, nativeCounts } from './native/glue.js' // one line: eess's line numbers stay
import { type ArchProject } from '@nielspeter/eess-ts'
import type { FeatureSet, GherkinScenario } from '@nielspeter/eess-gherkin'

// Kernel re-exports (plan 0089 — standalone sufficiency): see mermaid-ts.ts.
export { finishPreset, collectResult } from '@nielspeter/eess'
// The receipt type is this module's public return type, so a standalone
// consumer must be able to name it without a second kernel install (plan 0089).
export type { CollectResult } from '@nielspeter/eess'
export type { ArchViolation, PresetReportOptions } from '@nielspeter/eess'

/**
 * Custom citation extractor — receives one `it('…')` title and returns the
 * scenario it cites, or `undefined` if the title is not a citation. Shared by
 * every gherkin-ts export that reads citations (plan 0145; previously three
 * copies of the same inline signature).
 */
export type TestCitationExtractor = (itTitle: string) => ExtractedTestCitation | undefined

export interface ScenarioTestsResolveOptions extends PresetReportOptions {
  /**
   * Custom citation extractor for transition periods. Default: the frozen
   * convention adapted to a single string — `` it('<path>.feature › <Scenario
   * title>') `` (plan 0080).
   */
  readonly extract?: TestCitationExtractor
}

export interface ScenariosCoveredOptions extends PresetReportOptions {
  /** Custom citation extractor — same contract as {@link ScenarioTestsResolveOptions.extract}. */
  readonly extract?: TestCitationExtractor
  /**
   * Require coverage only for scenarios matching this predicate — the opt-in
   * scope. Default: every scenario. Use it to exclude un-implemented flows,
   * e.g. `(s) => !s.tags.includes('wip')`.
   */
  readonly include?: (scenario: GherkinScenario) => boolean
}

export interface ExtractedTestCitation {
  /** The cited feature path, as written (may be a unique suffix). */
  readonly path: string
  /** The cited scenario title. */
  readonly title: string
}

/** Where one `it('…')` citation lives — exported (plan 0145) so a consumer
 * can report a citation's own location, not just that one exists. */
export interface TestCitationSite {
  readonly title: string
  readonly file: string
  readonly line: number
}

// The gherkin↔ts citation convention (plan 0080): a test names the scenario it
// proves in its `it()` title — a feature path (unique `/`-boundary suffix, like
// md↔gherkin) then the scenario title, separated by `›` or `·`.

/** The default `it()`-title convention: `<path>.feature › <title>`. */
function defaultExtract(itTitle: string): ExtractedTestCitation | undefined {
  return nativeTestCitation(itTitle)
}

/**
 * Cross-validate that every scenario citation in the *test* AST resolves against
 * the loaded feature set — the mirror image of `scenarioCitationsResolve`, whose
 * left side is the markdown corpus; here it is the project's `it('…')` titles.
 * This is the code↔spec half plan 0069 deferred ("this one is spec↔spec only").
 *
 * A citation is an `it()` whose title matches the convention `<path>.feature ›
 * <Scenario title>` (overridable via `extract`). Three failure modes are gated:
 * the cited feature file doesn't exist in the set, the path is ambiguous
 * (matches several files), or the cited scenario title doesn't exist in that
 * file. A test whose title is not a citation is ignored.
 *
 * Resolves a citation; it does NOT claim the test exercises the scenario's
 * steps — that is Tier 2, still open (plan 0079).
 */
export function scenarioTestsResolve(
  project: ArchProject,
  set: FeatureSet,
  options: ScenarioTestsResolveOptions = {},
): CollectResult {
  return finishPreset(
    nativeReceipt('scenarioTestsResolve', [project, set, options], [defaultExtract]),
    options,
  )
}

/**
 * Every test citation, keyed by the scenario it cites (`relPath title`) —
 * exported (plan 0145) so a consumer can report where a citation lives, not
 * just that one exists. Ambiguous citations (matching more than one feature
 * file) are excluded, same as the prior `citedScenarioKeys`'s behavior. If
 * two tests cite the same scenario, the map keeps one of them (which one is
 * unspecified) — enough to point an author at *a* citing test, which is all
 * any consumer here needs.
 */
export function citedScenarioSites(
  project: ArchProject,
  set: FeatureSet,
  extract: TestCitationExtractor,
): Map<string, TestCitationSite> {
  return new Map(nativeSites([project, set, extract], [defaultExtract]))
}

/**
 * Cross-validate that every in-scope scenario is cited by at least one test —
 * the coverage (right→left) direction, the complement of `scenarioTestsResolve`.
 * A scenario shipped with no citing test fails; `include` narrows the scope so
 * `@wip` / un-implemented flows do not force a red build.
 *
 * Assumes scenario titles are unique within a file — coverage keys on
 * `relPath + title`, so two identically-titled scenarios share one key and
 * citing one marks its twin covered. Pair with eess-gherkin's `haveUniqueTitles`
 * to close that gap.
 *
 * Coverage means "a test cites this scenario", not "a test exercises its steps"
 * (Tier 2, still open — plan 0079).
 */
export function scenariosCovered(
  project: ArchProject,
  set: FeatureSet,
  options: ScenariosCoveredOptions = {},
): CollectResult {
  return finishPreset(
    nativeReceipt('scenariosCovered', [project, set, options], [defaultExtract]),
    options,
  )
}

export interface ScenarioExemptionsCurrentOptions extends PresetReportOptions {
  /**
   * Which scenarios are currently exempt from the coverage requirement.
   * Required — no default, unlike `scenariosCovered`'s `include`: the two
   * options must never be able to silently disagree about the same tag.
   * Found in proposal 005's third review round — if both defaulted to
   * `@wip`, a `@wip` scenario would be simultaneously required to be cited
   * (`scenariosCovered`, default `include`) and required to be uncited
   * (this export, a hypothetical default `isExempt`), unconditionally.
   * There is no default under which the pair is not self-contradictory, so
   * there is no default at all — the caller states the tag explicitly,
   * e.g. `(s) => s.tags.includes('wip')`, paired with the matching
   * `scenariosCovered({ include: (s) => !s.tags.includes('wip') })`.
   */
  readonly isExempt: (scenario: GherkinScenario) => boolean
  /** Custom citation extractor — same contract as the siblings' `extract`. */
  readonly extract?: TestCitationExtractor
}

/**
 * Cross-validate that no scenario currently exempted (via `isExempt`) already
 * has a real citing test — the complement of `scenariosCovered`: that gate
 * proves a non-exempt scenario IS cited; this one proves an exempt scenario
 * is NOT YET cited. An exemption that outlives its reason is a silent hole
 * in the coverage gate it was meant to narrow (proposal 005).
 *
 * A citation from a `.skip`-modified test still counts as "cites it," same
 * as `scenariosCovered`'s own treatment (`itTitles` binds a citation; it
 * does not require the test to run) — consistency across the three
 * gherkin-ts gates is worth more than a bespoke carve-out here. A caller
 * who wants a skipped-placeholder citation to NOT trigger staleness narrows
 * `isExempt` to exclude it (or tags it `@wip @tracked` and narrows on that).
 */
export function scenarioExemptionsCurrent(
  project: ArchProject,
  set: FeatureSet,
  options: ScenarioExemptionsCurrentOptions,
): CollectResult {
  return finishPreset(
    nativeReceipt('scenarioExemptionsCurrent', [project, set, options], [defaultExtract]),
    options,
  )
}

/** Count citing tests / scenarios for a caller's non-vacuity summary line. */
export function scenarioTestStats(
  project: ArchProject,
  set: FeatureSet,
  options: ScenarioTestsResolveOptions = {},
): { citations: number; scenarios: number } {
  const n = nativeCounts(
    'scenarioTestStats',
    [project, set, options],
    [defaultExtract],
    ['citations', 'scenarios'],
  )
  return { citations: n('citations'), scenarios: n('scenarios') }
}

// Referenced by tests to keep the default convention itself under test.
export { defaultExtract }
