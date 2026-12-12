import { RuleBuilder } from '@nielspeter/eess'
import { nativeSteps, nativeDecline } from '@nielspeter/eess/internal'
import type { Corpus } from '../corpus.js'

/**
 * What every rule builder over a `corpus()` shares (plan 0456): a corpus that
 * loaded no document is an empty source, which outranks every declaration
 * (ADR-010 §3); an absence rule over a broken selector is a finding (bug 0460);
 * a positive rule emptied by an `inDocuments` scope names it (plan 0457); the
 * section-name scan over every section name its predicates and conditions read
 * (plan 0496); and `notExist()`, each element reported where `locate` puts it.
 */
export abstract class CorpusRuleBuilder<T> extends RuleBuilder<T, Corpus> {
  /** A rule's elements are the engine's (ADR-025 clause 4): never read in JavaScript. */
  protected getElements(): T[] {
    return nativeDecline(
      'eess-md',
      `${this.constructor.name}`,
      'rule-kind-not-ported',
      `${this.constructor.name}'s elements are read by eess-md's engine from the rule's plan, never in JavaScript`,
    )
  }

  /** The selection must be empty: each selected element is a finding, at its own line. */
  notExist(): this {
    return this.copy()
  }
}
nativeSteps(CorpusRuleBuilder)
