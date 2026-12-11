import type { ReportMode, OutputFormat } from '@nielspeter/eess'
import type { CollectResult } from '@nielspeter/eess'

/**
 * What a preset can be asked to do with its rules.
 *
 * Deliberately a DIALECT type rather than a widening of the kernel's
 * `ReportMode`: `'builders'` is not a reporting mode at all — it suppresses the
 * run — and the kernel's `finishPreset` must never receive it. Keeping it here
 * means the kernel's three emission modes stay exactly three.
 */
export type PresetDelivery = ReportMode | 'builders'
import {
  finishPreset,
  ArchRuleError,
  validateOverrides,
  mergeCollectResults,
} from '@nielspeter/eess'
import { callerAggregates } from '../core/execute-rule.js'
import { nativeDecline, nativePresetFinding, readReportMode } from '@nielspeter/eess/internal'
import type { Predicate } from '@nielspeter/eess'
import type { Located } from '../predicates/identity.js'
import { resideInFile, resideInFolder } from '../predicates/identity.js'
import { or } from '../core/combinators.js'
import { recordedAs } from '../core/recorded.js'
import type { RuleMetadata } from '@nielspeter/eess'
import type { RuleBuilderLike } from '@nielspeter/eess'

export type RuleSeverity = 'error' | 'warn' | 'off'

/**
 * A builder a preset can configure and hand back: `.rule()` / `.asSeverity()`
 * chain (return `this`), `.violations()` runs it. Satisfied by both the
 * `RuleBuilder` and `TerminalBuilder` hierarchies.
 */
interface PresetRule {
  rule(m: RuleMetadata): this
  asSeverity(level: 'error' | 'warn'): this
  /** Plan 0089's carrier — hoisted to `TerminalBuilder` by plan 0097, so every preset rule has it. */
  expectEmpty(): this
  violations(): CollectResult
}

/**
 * Resolve a preset rule's effective severity and return it as a configured,
 * UN-executed builder for the caller to spread into a rule array. `'off'` →
 * empty array (spread-friendly). The returning-form replacement for the old
 * self-executing `dispatchRule`.
 *
 * Takes the rule's full metadata, not just its id. It used to take an id and
 * attach `{ id }` alone, which meant every rule in `strictBoundaries`,
 * `layeredArchitecture` and `dataLayerIsolation` — 37 of them in
 * `strictBoundaries` alone — failed with no `because` and no `suggestion`.
 * ADR-009 rule 2 requires every failure to carry its sanctioned fix, and a
 * preset is the one place a user cannot supply it themselves: they did not
 * write the rule.
 */
export function collectRule(
  builder: PresetRule,
  meta: RuleMetadata & { id: string },
  defaultSeverity: RuleSeverity,
  config: PresetBaseOptions | undefined,
  constructed?: string[],
): RuleBuilderLike[] {
  const effective = config?.overrides?.[meta.id] ?? defaultSeverity
  if (effective === 'off') return []
  // Record what was actually BUILT. `RuleBuilderLike` exposes no metadata, and
  // the known-id list cannot answer this: these presets construct rules
  // conditionally, so "known" and "constructed" differ by exactly the ids a
  // declaration must not silently bind to.
  constructed?.push(meta.id)
  const stamped = { ...meta, declarationSpelling: presetDeclarationSpelling(meta.id) }
  return [declareEmptyIfListed(builder.rule(stamped).asSeverity(effective), meta.id, config)]
}

/**
 * Apply plan 0089's declaration carrier to one constructed rule.
 *
 * Exported because the presets build rules three different ways — through
 * `collectRule`, through a local `push` helper, and through an inline loop — and
 * a carrier that reached only one of them would be the shape ADR-009's Context
 * table is about: a mechanism that covers the families someone remembered.
 */
export function declareEmptyIfListed<T extends PresetRule>(
  builder: T,
  id: string,
  config: PresetBaseOptions | undefined,
): T {
  return config?.expectEmpty?.includes(id) === true ? builder.expectEmpty() : builder
}

/**
 * The spelling a PRESET user must type to declare this rule empty — plan 0099.
 *
 * This is the single site that knows both facts the remedy needs: the rule's id,
 * and that the caller is a preset which accepts `expectEmpty`. Core knows only
 * the id, and used to guess from its `preset/` prefix — a naming convention, not
 * a capability, and false for a hand-written rule or a third-party preset that
 * never accepted the option.
 *
 * Applied to every preset rule, not only declared ones: the advice is printed on
 * a rule that examined nothing, which is exactly the rule that has NOT been
 * declared yet.
 */
export function presetDeclarationSpelling(id: string): string {
  return `expectEmpty: ['${id}'] in this preset's options`
}

/**
 * A configuration finding this preset made: the receipt of the violations whose `ruleId`s are
 * `ruleIds`, in order. Whether it exists is decided here, by the preset's own conditions; its text
 * is the engine's (finding 6013): the receipt of the same kind in the engine's expansion of this
 * call, read when the finding is first read. The kernel's preset hook compares the kinds this call
 * made with the expansion's at that first read, and a difference declines the call by name, before
 * anything is emitted; so does a call that is not data, which has no expansion.
 *
 * `examined: 0` and honest: these are CONFIGURATION findings, not rules that examined units. The
 * receipt carries a violation, so the emitter's evidence gate passes it through untouched (ADR-014
 * §4 — a value already carrying a finding is red, and the emitter adds nothing to it).
 */
export function configurationFinding(ruleIds: readonly string[]): RuleBuilderLike[] {
  return [
    nativePresetFinding(ruleIds.join('\n')) ?? {
      violations: () =>
        nativeDecline(
          'eess-ts',
          ruleIds[0] ?? 'preset',
          'rule-kind-not-ported',
          "a preset's configuration finding made outside a call of the preset the engine expands, " +
            'so no expansion holds its text',
        ),
    },
  ]
}

/**
 * Guard a preset's *discovery* step (ADR-008 / plan 0067): if a glob discovered
 * no subjects, return a failing rule carrying a config-level meta-finding rather
 * than silently generating no rules — the false green a boundaries/layers preset
 * must never produce. The finding bypasses diff/baseline so it survives the
 * standard CI mode; its glob, remedy and text are the engine's.
 */
export function assertDiscovered(discovered: readonly unknown[], id: string): RuleBuilderLike[] {
  return discovered.length > 0 ? [] : configurationFinding([id])
}

/**
 * Options every preset accepts.
 *
 * `TRuleId` is that preset's own rule ids as a literal union, so a misspelled
 * override key is a **compile error** rather than a silent no-op
 * ([bug 0157](../../../../work/bugs/fixed/0157-a-typo-in-a-preset-override-key-is-a-silent-false-green.md)).
 * Measured before this: `'…/no-silent-cach': 'error'` left the rule at `warn`
 * and the build green — the escalation the author asked for simply did not
 * happen, and the only trace was a line on stderr.
 *
 * Catching it in the editor is strictly better than catching it at run time:
 * zero CI cycles, and it fires while the author is still looking at the key.
 * The runtime finding exists as well, for the paths a type cannot reach — a
 * JavaScript consumer, a dynamically-built overrides object, a config read from
 * disk.
 *
 * Defaults to `string`, so anything outside this package that extends
 * `PresetBaseOptions` keeps compiling.
 */
/**
 * An unknown override key, as a failing configuration finding —
 * [bug 0157](../../../../work/bugs/fixed/0157-a-typo-in-a-preset-override-key-is-a-silent-false-green.md).
 *
 * `validateOverrides` writes a line to stderr and returns `void`. That is not a
 * signal: measured, `'…/no-silent-cach': 'error'` left the rule at `warn`, the
 * build passed, and the printed warning never reached the exit code. A rule the
 * author asked to escalate silently did not. `PresetBaseOptions` types the key as
 * a literal union, so most typos never reach here; this covers what a type
 * cannot: JavaScript consumers, a dynamically-built overrides object, and
 * `agent-guardrails`' template-literal ids. One violation per unknown key, in
 * `Object.keys` order.
 */
export function overrideFindings(
  overrides: Partial<Record<string, RuleSeverity>> | undefined,
  knownIds: readonly string[],
): RuleBuilderLike[] {
  if (!overrides) return []
  const known = new Set(knownIds)
  const unknown = Object.keys(overrides).filter((key) => !known.has(key))
  if (unknown.length === 0) return []
  return configurationFinding(unknown.map((key) => `preset/override/${key}`))
}

/**
 * Findings for `expectEmpty` ids that bind to no constructed rule — plan 0089.
 *
 * The sibling of {@link overrideFindings}, and it fails for a sharper reason:
 * an unknown `expectEmpty` id turns an **expiring assertion into nothing**.
 * The unbound id is reported against the **constructed** set, not the declared
 * one, so a rule switched `'off'` and still named here reports too — which is
 * correct: `'off'` deleted the rule, so the declaration about it is dead. One
 * violation per unbound id, de-duplicated.
 */
export function declaredEmptyFindings(
  expectEmpty: readonly string[] | undefined,
  constructedIds: readonly string[],
): RuleBuilderLike[] {
  if (!expectEmpty || expectEmpty.length === 0) return []
  const built = new Set(constructedIds)
  const unbound = [...new Set(expectEmpty)].filter((id) => !built.has(id))
  if (unbound.length === 0) return []
  return configurationFinding(unbound.map((id) => `preset/expect-empty/${id}`))
}

/**
 * Guard a preset's *construction* step (plan 0100): every rule this preset can
 * build sits behind its own optional flag, and the required field is only the
 * selector — so satisfying the type completely can still enable nothing.
 *
 * `attempted` is the id list the caller's OPTIONS asked for, computed BEFORE
 * `overrides` is consulted:
 *
 * - `attempted.length === 0` — no rule was ever enabled. A mistake: fire.
 * - `attempted.length > 0` and nothing was constructed — every enabled rule
 *   was explicitly turned off, a permanent, legitimate decision. Silent.
 *
 * Fires only when `otherFindings` — every other config-finding builder this
 * preset already produced — is also empty, so a preset with a more specific
 * cause reports that cause once, not this one stacked on top of it.
 */
export function assertEnabled(
  attempted: readonly string[],
  otherFindings: readonly RuleBuilderLike[],
  id: string,
): RuleBuilderLike[] {
  return attempted.length > 0 || otherFindings.length > 0 ? [] : configurationFinding([id])
}

export interface PresetBaseOptions<TRuleId extends string = string> {
  overrides?: Partial<Record<TRuleId, RuleSeverity>>

  /**
   * Delivery mode — [ADR-008](../../../../adr/008-caller-owns-reporting.md).
   *
   * How the preset delivers its result. **Omitting it runs the rules and
   * throws** — ADR-008's documented default, and what published `eess-ts` has
   * always done:
   *
   * - omitted / `'throw'` → run, emit once, then throw if anything failed;
   * - `'return'` → run every rule and return the violations, emitting nothing;
   * - `'warn'` → run and emit, throwing only a configuration finding (`bypassFilters`), as `.warn()` does;
   * - `'builders'` → build the rules and run **nothing**, returning them for the
   *   caller to run (pair with `checkAll()`).
   *
   * `'builders'` is spelled out on purpose. Plan 0165 Phase 3 restored `report`
   * "additive, by overload" and, as a side effect of the overload order, made
   * the builder form what you got by saying *nothing* — so the documented
   * onboarding path (a bare `layeredArchitecture(p, {…})` inside an `it()`)
   * became a test that passed unconditionally on any codebase. Every other mode
   * had a name; only this one was reachable by omission. Naming it restores the
   * default the ADR states and keeps the capability (PR #72 review).
   */
  report?: PresetDelivery
  /** Output format for the emitting modes. Ignored when `report` is omitted. */
  format?: OutputFormat
  /** Rationale threaded into emitted output. Ignored when `report` is omitted. */
  reason?: string

  /**
   * Rules of this preset whose empty state is **declared** — plan 0089.
   *
   * A preset user holds no builder, so they cannot reach `.expectEmpty()`. Once
   * plan 0099's floor fails a check that examined nothing, their only other
   * remedy is `overrides: { id: 'off' }` — which is permanent, never expires,
   * and deletes the rule rather than declaring a fact about it. That is
   * [ADR-009](../../../../adr/009-agent-first-failure-surfaces.md) rule 1's
   * trained-suppression dynamic, produced by our own gate; ADR-010 part 3 makes
   * a carrier binding for exactly this reason.
   *
   * Typed on the preset's own id union, like `overrides`, so a rename is a
   * compile error rather than a silent no-op. **An id here that binds to no
   * constructed rule is a failing configuration finding**, never a warning — see
   * {@link declaredEmptyFindings}.
   *
   * ## One id can name several constructed rules
   *
   * `boundaries` and `layered` construct some ids many times — `no-cross-boundary`
   * once per boundary, `restricted-packages` once per package, `test-isolation`
   * once per boundary pair. Declaring such an id applies the assertion to **every**
   * instance, so it holds only while all of them examine nothing, and the day one
   * fills you get a false-declaration finding for that instance. The rule's real
   * violations are still reported alongside it — `RuleBuilder.evaluate` used to
   * discard them, which is how a genuine `imports "lodash"` finding went missing
   * behind a declaration.
   *
   * `readonly` so a caller's `as const` list is accepted.
   */
  expectEmpty?: readonly TRuleId[]
}

/**
 * Match a user-supplied glob against the file path **or** its parent directory.
 *
 * Preset options name a location — `repositories`, `shared`, a layer glob — and
 * both spellings are natural: `'**\/repositories/**'` and
 * `'**\/repositories/repo.ts'`. `resideInFolder` reads only the parent
 * directory, so a preset that used it directly silently enforced **nothing**
 * for a file glob: measured, `dataLayerIsolation({ repositories:
 * '**\/repositories/bad-repo.ts' })` generated its two rules and reported 0
 * violations on a fixture named `bad-repo` (bug 0018).
 *
 * The fix is to make the natural spelling work rather than to fail on it — the
 * principle bug 0014 settled on, and 0067-C reached independently. `or()` is
 * the right combinator for the glob model too: the declaration is dead only
 * when **both** readings are, which is what `doctor` will report on it.
 *
 * Internal to presets on purpose. A user writing their own rule chooses
 * `resideInFile` or `resideInFolder` knowing which they mean; a preset option
 * has to accept whichever its caller wrote.
 */
export function atPath<T extends Located>(glob: string, option?: string): Predicate<T> {
  const combined = or(resideInFile<T>(glob), resideInFolder<T>(glob))
  // The option name, when the caller knows it, so a configuration finding names
  // `shared: "…"` rather than the two calls `or()` expanded into (plan 0074).
  if (option === undefined) return combined
  // The copy is the `or()` token with its label: recorded as the call that made it, `atPath(glob,
  // option)`, as the engine's own expansion of a preset names it, so the engine judges it and reads
  // the label off it (finding 5510). Unrecorded, the copy was a hand-written predicate, called back
  // on every element of the rule.
  return recordedAs(
    { ...combined, originLabel: `${option}: "${glob}"` },
    'atPath',
    '@nielspeter/eess-ts/presets',
    [glob, option],
  )
}

/**
 * The mode eess-ts's presets take beyond the kernel's three. Read through the kernel's one reader
 * (bug 0508), so a refusal lists all four and no second list of modes is kept here.
 */
const PRESET_ONLY_MODES: readonly ['builders'] = ['builders']

/**
 * A preset's return value, honouring `report` when the caller named one.
 *
 * One definition, called by all five presets — the pre-copy code had this logic
 * inline in each and they had already drifted over what `'print'` did.
 */
export function deliver(
  builders: RuleBuilderLike[],
  options: { report?: PresetDelivery; format?: OutputFormat; reason?: string } | undefined,
): RuleBuilderLike[] | CollectResult {
  // Read once, before any comparison: an unknown mode is refused naming all four (bug 0508).
  const mode: PresetDelivery = readReportMode(options?.report, PRESET_ONLY_MODES)
  // Only an EXPLICIT 'builders' returns without running. Omission falls through
  // to `finishPreset`, whose own default is 'throw' — so a preset called with no
  // options enforces, which is what ADR-008 states and what the docs teach.
  if (mode === 'builders') return builders
  // `flatMap` would drop every receipt's evidence on the floor — the exact site
  // plan 0235's Phase 3 names. The kernel merge is fail-closed and is the only
  // place the `examined` sum and the sourceEmpty/declaredEmpty precedence are
  // stated once (bug 0205's class is four emitters restating that rule and
  // disagreeing).
  //
  // A preset that constructed NO builders merges zero members: `examined: 0`,
  // no declaration, no violations — and the emitter's gate then produces
  // `emitter/pass-without-evidence`. That is the all-off case (bug 0261)
  // falling out of the contract rather than needing a guard of its own, which
  // is what ADR-014 §3's 2026-09-05 amendment settled: a declaration is one a
  // caller made, never one eess infers from a config.
  const violations = mergeCollectResults(builders.map((b) => b.violations()))

  // **Bug 0203 — enforce, but let an aggregating caller do the reporting.**
  //
  // `finishPreset` emits and then throws. Under `eess-ts check` that printed the
  // findings before the CLI saw them, and the CLI then reported the same
  // violations again off the throw: one violation, two blocks, two contradicting
  // counters, with no flags involved. Measured on a rule file carried over from
  // `@nielspeter/ts-archunit` — 13 blocks, 6 exact duplicates.
  //
  // The throw is kept, so behaviour is unchanged for everyone: the caller still
  // learns the run failed, and the violations ride the error exactly as
  // `executeCheck`'s do. Only the emission moves.
  //
  // ONLY for the default 'throw' mode. `'warn'` and `'return'` are explicit
  // choices about emission that a caller made on purpose, and `'warn'`'s
  // violations do NOT ride a throw — suppressing them here would lose them.
  if (mode === 'throw' && callerAggregates()) {
    // **The gate runs here too — bug 0206.** This branch used to return before
    // `finishPreset` was ever called, so everything the finisher adds was
    // invisible to an aggregating caller: an all-off preset threw nothing and
    // reported nothing under `eess-ts check`, while the same preset on the
    // default path reported correctly. Two doors, two verdicts, and only one of
    // them tested — which is exactly what 0206 is about.
    //
    // `report: 'return'` because the aggregating caller owns emission (bug
    // 0203); only the EMISSION moves, never the verdict. The receipt then rides
    // the throw with the finding already in it, which is 0206's picked
    // direction.
    const gated = finishPreset(violations, { report: 'return' })
    if (gated.length > 0) throw new ArchRuleError(gated, options?.reason)
    return gated
  }

  return finishPreset(violations, {
    report: mode,
    format: options?.format,
    reason: options?.reason,
  })
}

// The kernel's — this package carried a byte-identical copy differing only in
// two signature widths, which the kernel adopted. Re-exported (from the ROOT,
// not `/internal`, so ADR-011 clause 2 is satisfied) because `recommended` and
// `agent-guardrails` import it from here.
export { validateOverrides }
