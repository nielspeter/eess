import type { FieldForm, FieldOptions } from './fields.js'
import type { Undecided } from '@nielspeter/eess'

/**
 * One document's labelled value as `haveField` decides it (plan 0624). The causes replace the value
 * (ADR-021): only the `value` arm carries one, so a reader cannot take a value from a document whose
 * value cannot be read.
 */
export type FieldReading =
  | {
      readonly kind: 'value'
      /** The split values of the one occurrence `haveField` resolves. */
      readonly values: readonly string[]
      readonly line: number
      /** The label as written: the label, or the alias that matched. */
      readonly label: string
      readonly form: FieldForm
      /**
       * Findings beside a decided value: prose that disagrees, a label in a form not read. The value
       * does not depend on them (ADR-021 clause 4), so do not forward them as a predicate's
       * `undecided()`: that would make a decided document undecided.
       */
      readonly notes: readonly Undecided[]
    }
  | {
      readonly kind: 'absent'
      /**
       * `haveField`'s message: the labels the document does carry, or the section it lacks. No line:
       * the whole document is the cause.
       */
      readonly message: string
    }
  | { readonly kind: 'unreadable'; readonly causes: readonly Undecided[] }

/** The options `resolveFieldValue` takes: a field's, without `haveField`'s `oneOf`. */
export type FieldReadingOptions = FieldOptions & { readonly oneOf?: never }
