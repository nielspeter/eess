/**
 * The rule builder over a feature set's scenarios. A rule is judged by eess-gherkin-native from the
 * steps the kernel's recorder writes down as the builder is made (ADR-025 clauses 2 and 4): each
 * method here only hands back the next builder.
 */
import { RuleBuilder } from '@nielspeter/eess'
import {
  nativeSteps,
  nativeDialectBuilders,
  type NativeElementInfo as ElementInfo,
  type NativeSelection as Selection,
} from '@nielspeter/eess/internal'
import type { FeatureSet } from './load.js'
import type { GherkinScenario } from './model.js'
import { nativeDescribe, nativeSelect, recordBuilder, registerScenarioRules } from './native.js'

/** Rule builder over a feature set's scenarios. */
export class ScenarioRuleBuilder extends RuleBuilder<GherkinScenario, FeatureSet> {
  constructor(set: FeatureSet) {
    super(set)
    recordBuilder(this, set) // ADR-025 clause 2: a builder records its plan as it is made
  }

  protected getElements(): GherkinScenario[] {
    return this.project.scenarios()
  }

  /** Filter to scenarios carrying the tag (without `@`). */
  haveTag(_tag: string): this {
    return this.copy()
  }

  /** Filter to scenarios whose feature file path matches the glob. */
  resideInFeatureFile(_glob: string): this {
    return this.copy()
  }

  /** Assert titles are unique within each feature file (citation-resolvable). */
  haveUniqueTitles(): this {
    return this.copy()
  }
}
nativeSteps(ScenarioRuleBuilder)

/** Entry point: build rules over the set's scenarios. */
export function scenarios(set: FeatureSet): ScenarioRuleBuilder {
  return new ScenarioRuleBuilder(set)
}

// ADR-025 clause 4: every rule of this builder is judged by eess-gherkin-native, and `.select()`
// is answered there (defined on the class and not configurable, so the recorder leaves it alone).
registerScenarioRules((b) => b instanceof ScenarioRuleBuilder)
nativeDialectBuilders('@nielspeter/eess-gherkin', ScenarioRuleBuilder) // finding 4633: never judged by the kernel as a stranger
Object.defineProperty(ScenarioRuleBuilder.prototype, 'select', {
  configurable: false,
  enumerable: false,
  writable: false,
  value: function select(
    this: ScenarioRuleBuilder,
    opts: { label: string; identify: (element: GherkinScenario) => ElementInfo },
  ): Selection<GherkinScenario> {
    return nativeSelect(this, opts)
  },
})
// `describeRule()` is the engine's, read off the recorded plan (finding 6053).
Object.defineProperty(ScenarioRuleBuilder.prototype, 'describeRule', {
  configurable: false,
  enumerable: false,
  writable: false,
  value: function describeRule(this: ScenarioRuleBuilder) {
    return nativeDescribe(this)
  },
})
