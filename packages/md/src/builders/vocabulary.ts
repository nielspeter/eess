import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { nativeSteps } from '@nielspeter/eess/internal'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay
import type { Corpus } from '../corpus.js'
import type { MdDocument } from '../model/document.js'
import type { FieldForm, FieldOptions } from '../model/fields.js'
import { nativeTrim, vocabularyTerms } from '../native-functions.js'

/**
 * Controlled-vocabulary primitive (plan 0069 Phase 4): derive a term set from
 * the corpus, then assert that named references in prose resolve against it.
 *
 * Both halves are consumer parameters — where the terms come from
 * (`fromFolders` / `fromHeadings` / explicit `terms`) and what a reference
 * looks like (the `label` pattern). Nothing domain-shaped lives here.
 */
export interface VocabularyOptions {
  /**
   * Glob over directory paths (repo-relative, POSIX); each matched
   * directory's basename becomes a term — e.g. folders-as-canonical-names.
   */
  readonly fromFolders?: string
  /** Glob over documents; every heading whose depth matches becomes a term. */
  readonly fromHeadings?: { readonly files: string; readonly depth?: number }
  /** Explicit terms, unioned with the derived ones. */
  readonly terms?: readonly string[]
  /** Normalization applied to terms AND references before comparing. Default: trim. */
  readonly normalize?: (value: string) => string
}

export interface Vocabulary {
  /** The normalized term set. */
  readonly terms: ReadonlySet<string>
  /** The normalization in force (shared with `resolveAgainst`). */
  readonly normalize: (value: string) => string
}

/** The default normalization, `trim`, as the engine applies it. */
const defaultNormalize = (value: string): string => nativeTrim(value)

/** Derive a controlled vocabulary from the corpus: its terms are the engine's (finding 5209). */
export function vocabulary(corpus: Corpus, options: VocabularyOptions): Vocabulary {
  return {
    terms: vocabularyTerms(corpus, options),
    normalize: options.normalize ?? defaultNormalize,
  }
}

/** A labeled named reference found in prose — e.g. `Bounded Context: Billing`. */
export interface MdTerm {
  /** The referenced value (markdown emphasis stripped, trimmed). */
  readonly value: string
  /** The line's text after the label match, before cleanup. */
  readonly raw: string
  readonly doc: MdDocument
  readonly line: number
  /** The label as written, without its colon or emphasis (plan 0468). */
  readonly label: string
  /** The form it was read in; `'pattern'` for a `terms()` element (plan 0468). */
  readonly form: FieldForm | 'pattern'
}

export interface TermsOptions {
  /** Pattern locating a labeled reference on a line — e.g. `/Bounded Context:/`. */
  readonly label: RegExp
  /**
   * Extract the referenced value from the text following the label match.
   * Default: strip markdown emphasis characters and trim.
   */
  readonly value?: (rest: string) => string
}

/** A vocabulary, or a pattern the whole value must match (plan 0468). */
export type Allowed = Vocabulary | RegExp

/** What a `TermRuleBuilder` reads: a `terms()` pattern, or a `fields()` label in named forms. */
type Source =
  | { readonly kind: 'pattern'; readonly options: TermsOptions }
  | { readonly kind: 'fields'; readonly options: FieldOptions }

/** Rule builder over labeled named references in the corpus's prose. */
export class TermRuleBuilder extends CorpusRuleBuilder<MdTerm> {
  constructor(corpus: Corpus, source: Source) {
    super(corpus)
    recordBuilder(this, source.kind === 'fields' ? 'fields' : 'terms', [corpus, source.options]) // ADR-025 clause 2: a builder records its plan as it is made
    if (source.kind === 'fields') refusedAtCall(undefined, 'fields', [corpus, source.options])
  }

  /** Filter to references in documents whose path matches the glob. */
  resideInFile(_glob: string): this {
    return this.copy()
  }

  /**
   * Assert every value is allowed: a term of the vocabulary, or a whole-value match of the pattern.
   * A field's finding names its label and line, never the set.
   */
  resolveAgainst(_allowed: Vocabulary | RegExp): this {
    return this.copy()
  }

  /**
   * Assert no two values share `key`'s value (plan 0459's addendum), each occurrence a finding at its
   * own line naming the others. Exact match: normalise in `key` (`066` and `0066` differ unless it
   * does). A value this rule cannot read is reported on its own, never grouped.
   */
  beUniqueBy(_key: (t: MdTerm) => string, _what: string): this {
    return this.copy()
  }
}
nativeSteps(TermRuleBuilder)

/** Entry point: build rules over labeled named references (`Label: Value` lines). */
export function terms(corpus: Corpus, options: TermsOptions): TermRuleBuilder {
  return new TermRuleBuilder(corpus, { kind: 'pattern', options })
}

/**
 * Entry point: rules over a labelled value, read in the forms the caller names (plan 0468):
 * `fields(c, { label: 'Status', forms: ['bold', 'heading'] }).should().resolveAgainst(states)`.
 * A label the rule's selection writes with markup it does not read is reported; plain prose is not.
 */
export function fields(corpus: Corpus, options: FieldOptions): TermRuleBuilder {
  return new TermRuleBuilder(corpus, { kind: 'fields', options })
}
