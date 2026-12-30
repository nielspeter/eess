import { notJudgedByTheEngine, notPlanned } from '../core/native-hooks.js'
import type { CollectResult } from '../core/terminal-builder.js'
import type { ExpectMissingOptions } from '../core/expect-missing.js'
import type { SourceFile } from 'ts-morph'
import type { ArchProject } from '../core/project.js'
import type { PairCondition } from '../core/pair-condition.js'
import type { Layer, LayerPair } from '../models/cross-layer.js'
import type { GlobNode } from '@nielspeter/eess'
import { nativeCalled, nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import { TerminalBuilder } from '../core/terminal-builder.js'
import { shallowClone } from '@nielspeter/eess/internal'

/**
 * Builder for cross-layer consistency rules.
 *
 * Unlike RuleBuilder<T>, this operates on pairs of elements from different layers.
 * The chain is: `.layer()` -> `.mapping()` -> `.forEachPair()` -> `.should()` -> `.check()`
 *
 * @example
 * crossLayer(project)
 *   .layer('routes', '**\/src/routes/**')
 *   .layer('schemas', '**\/src/schemas/**')
 *   .mapping((a, b) => a.getBaseName().replace('Route', '') === b.getBaseName().replace('Schema', ''))
 *   .forEachPair()
 *   .should(haveMatchingCounterpart())
 *   .check()
 */
export class CrossLayerBuilder {
  private _layerDefs: Array<{ name: string; pattern: string }> = []

  constructor(private readonly project: ArchProject) {}

  /**
   * Define a layer by name and glob pattern.
   * At least two layers must be defined before calling `.mapping()`.
   */
  layer(name: string, pattern: string): this {
    const next = this.copy()
    next._layerDefs.push({ name, pattern })
    return next
  }

  /**
   * An independent copy, carrying the layer definitions (bug 0016).
   *
   * This class does not extend {@link TerminalBuilder} — it produces a rule
   * rather than being one — so it does not inherit that class's `copy()`. It
   * still needs copy-on-write for the same reason: a held `crossLayer(p)`
   * accumulated a layer per `.layer()` call across every rule derived from it,
   * and `mapping()` pairs *consecutive* layers, so an extra layer silently
   * changes which pairs a later rule compares.
   */
  private copy(): this {
    const clone = shallowClone(this)
    clone._layerDefs = [...this._layerDefs]
    return clone
  }

  /**
   * Provide a mapping function that determines which elements form pairs.
   * The function receives one element from each layer and returns `true` if they should be paired.
   *
   * Requires at least 2 layers to have been defined.
   */
  mapping(fn: (a: SourceFile, b: SourceFile) => boolean): MappedCrossLayerBuilder {
    if (this._layerDefs.length < 2) {
      throw new RangeError('CrossLayerBuilder requires at least 2 layers before calling .mapping()')
    }

    // The layers and their pairs are the engine's: the glue's `mapping()` resolves them when the
    // rule is judged, asking `fn` of each pair (finding 5320); eess-ts's own resolution is not run.
    void fn
    return notJudgedByTheEngine('CrossLayerBuilder.mapping()')
  }
}
nativeSteps(CrossLayerBuilder)

/**
 * Intermediate builder after `.mapping()` has been called.
 * The layers are resolved and pairs computed.
 */
// A fluent-chain intermediate: nothing imports it by name, but it is the declared
// return type of an exported method, and `arch-rules.test.ts` ·
// `it('builders must be exported')` requires every class under `src/builders/` to be
// exported — "unexported builders are unreachable". The two rules genuinely disagree
// here; this resolves toward the explicit, reasoned one. The directive sits LAST because
// a single-line waiver covers exactly the next line.
// eess-exclude eess/no-unused-exports: fluent-chain intermediate, exported per the rule above
export class MappedCrossLayerBuilder {
  constructor(
    private readonly layers: Layer[],
    private readonly pairs: LayerPair[],
    private readonly project?: ArchProject,
  ) {}

  /**
   * Iterate over each matched pair. Returns a builder for attaching conditions.
   */
  forEachPair(): PairConditionBuilder {
    return new PairConditionBuilder(this.layers, this.pairs, this.project)
  }
}
nativeSteps(MappedCrossLayerBuilder)

/**
 * Builder after `.forEachPair()` — attach a pair condition via `.should()`.
 */
// A fluent-chain intermediate: nothing imports it by name, but it is the declared
// return type of an exported method, and `arch-rules.test.ts` ·
// `it('builders must be exported')` requires every class under `src/builders/` to be
// exported — "unexported builders are unreachable". The two rules genuinely disagree
// here; this resolves toward the explicit, reasoned one. The directive sits LAST because
// a single-line waiver covers exactly the next line.
// eess-exclude eess/no-unused-exports: fluent-chain intermediate, exported per the rule above
export class PairConditionBuilder {
  constructor(
    private readonly layers: Layer[],
    private readonly pairs: LayerPair[],
    private readonly project?: ArchProject,
  ) {}

  /**
   * Attach a pair condition to evaluate against matched pairs.
   */
  should(condition: PairCondition): PairFinalBuilder {
    return new PairFinalBuilder(this.layers, this.pairs, condition, this.project)
  }
}
nativeSteps(PairConditionBuilder)

/**
 * Terminal builder — call `.check()`, `.warn()`, or `.because()`.
 */
// A fluent-chain intermediate: nothing imports it by name, but it is the declared
// return type of an exported method, and `arch-rules.test.ts` ·
// `it('builders must be exported')` requires every class under `src/builders/` to be
// exported — "unexported builders are unreachable". The two rules genuinely disagree
// here; this resolves toward the explicit, reasoned one. The directive sits LAST because
// a single-line waiver covers exactly the next line.
// eess-exclude eess/no-unused-exports: fluent-chain intermediate, exported per the rule above
export class PairFinalBuilder extends TerminalBuilder {
  /**
   * @param project - Optional so the constructor stays source-compatible; the
   *   chain always supplies it. Without it `doctor` cannot check this rule's
   *   layer globs and has to report that it could not, which is honest but
   *   useless — and used to be silent.
   */
  constructor(
    private readonly layers: Layer[],
    private readonly pairs: LayerPair[],
    private readonly condition: PairCondition,
    private readonly project?: ArchProject,
  ) {
    super()
  }

  /**
   * Declare that a layer holds no file: not yet, or no longer. Each argument is the name of a `.layer()`. A pair with
   * that layer compares nothing; the other pairs are compared.
   *
   * The declaration itself fails the rule, and nothing lowers that: where the rule has no such layer, where the layer
   * has a file, and where a name one slip away from its folder is there, unless `not` names it.
   */
  expectMissing(text: string, options: ExpectMissingOptions): this
  expectMissing(...texts: string[]): this
  /** Declares missing what the rule names: one text or more, or one with `{ not }`. */
  expectMissing(...declared: [string, ExpectMissingOptions] | string[]): this {
    // The engine reads the step off the plan, and says what is wrong with it.
    void declared
    return this.copy()
  }

  /** The project this rule was built against. See `RuleBuilder.getProject`. */
  getProject(): ArchProject | undefined {
    return this.project
  }

  /**
   * The layer globs, one tree each.
   *
   * Per layer rather than one `any` node, for the same reason as
   * `assignedFrom`: a dead glob means that layer is empty, and every pair
   * involving it is silently unchecked. Folding them together would report a
   * fault only when EVERY layer was empty.
   */
  override globs(): readonly GlobNode[] {
    return notPlanned('PairFinalBuilder.globs()')
  }

  /**
   * Does the condition this rule was built with diagnose its own empty layers?
   *
   * **Asked of the condition, not asserted about all of them** (plan 0081). This
   * returned a bare `true` while the docstring here claimed "all three produce a
   * finding naming the layer" — and at v0.45.0 that was false, because
   * `haveMatchingCounterpart` missed a dead FINAL layer. The blanket declaration
   * suppressed the gate for precisely the case its declared owner did not handle,
   * so the reader got silence instead of a generic message
   * ([ts-archunit bug 0040](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0040-a-crosslayer-rule-reports-nothing-when-its-layer-resolves-nothing.md)).
   *
   * A prose claim about three implementations goes stale when a fourth arrives.
   * A tag read off the condition cannot: an untagged condition is covered by the
   * gate, which is the recoverable direction.
   *
   * The gate is worth standing down for when the tag IS present: it short-circuits
   * before the condition runs, and the condition's finding names the dead layer
   * and points at the `.layer()` call to edit — a remedy corrected three times
   * before it was right (bug 0042).
   */
  protected override ownsDiscoveryDiagnosis(): boolean {
    return notJudgedByTheEngine('PairFinalBuilder.ownsDiscoveryDiagnosis()')
  }

  /**
   * Pairs this rule examined — plan 0098. `condition.evaluate` receives exactly
   * this array, so the count cannot drift from what was checked.
   */

  /**
   * This family counts layer pairs — the pairs of layers it compares.
   *
   * Plan 0099: `CollectResult.examined` is unit-typed per family (ADR-009 part
   * 1), and the zero-examined message prints the noun. Inheriting the base
   * `'subjects'` is a category error in a sentence whose whole job is naming what
   * was and was not looked at.
   */
  protected override examinedUnitNoun(): string {
    return notJudgedByTheEngine('PairFinalBuilder.examinedUnitNoun()')
  }

  /**
   * How many units this rule actually examined — ADR-010's evidence that a pass
   * was constructed rather than defaulted.
   *
   * The materialized elements of the layer selection.
   */
  examinedUnits(): number {
    return notPlanned('PairFinalBuilder.examinedUnits()')
  }

  protected collectViolations(): CollectResult {
    return notJudgedByTheEngine('PairFinalBuilder.collectViolations()')
  }
}
nativeSteps(PairFinalBuilder)

/**
 * Entry point: create a cross-layer consistency rule builder.
 *
 * @param p - The loaded ArchProject
 * @returns A CrossLayerBuilder — call `.layer()` at least twice, then `.mapping()`
 *
 * @example
 * crossLayer(project)
 *   .layer('routes', '**\/src/routes/**')
 *   .layer('schemas', '**\/src/schemas/**')
 *   .mapping((a, b) => a.getBaseName().replace('-route', '') === b.getBaseName().replace('-schema', ''))
 *   .forEachPair()
 *   .should(haveMatchingCounterpart())
 *   .check()
 */
/**
 * Which to use: `crossProject()` for a pairing that is key equality —
 * `key(a) === key(b)` with each key derived from its own side. That covers most
 * rules, including `haveConsistentExports` (a key function may return an array, so
 * one file expands into one key per symbol).
 *
 * `crossLayer()` for the rest: a `.mapping(fn)` that is not key equality — prefix
 * matching, directory nesting, "imports its schema" — and `satisfyPairCondition`,
 * whose callback builds its own violation (including `measured`/`metricUnit` for the
 * baseline ratchet) and has no `crossProject` equivalent. It also pairs 3+ layers in
 * one rule, where `crossProject` takes N−1 separate rules.
 *
 * Moving a rule from one to the other is a rewrite, not a rename (the pairing moves
 * between `.mapping(fn)` and the key):
 * https://github.com/nielspeter/eess/blob/main/docs/cross-project.md#migrating-from-crosslayer
 */
export function crossLayer(p: ArchProject): CrossLayerBuilder {
  return nativeCalled('crossLayer', '@nielspeter/eess-ts', nativePassed([p]), () => {
    return new CrossLayerBuilder(p)
  })
}
