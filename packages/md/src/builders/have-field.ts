import type { Predicate } from '@nielspeter/eess'
import type { MdDocument } from '../model/document.js'
import type { FieldOptions } from '../model/fields.js'
import { refusedAtCall } from '../native-record.js'
import { recordedPredicate } from '../recorded.js'
import type { Allowed } from './vocabulary.js'

/** What `haveField` asks of a document (plan 0469). */
export interface HaveFieldOptions extends FieldOptions {
  /** The allowed values, after the caller's `value`: what `resolveAgainst` takes. */
  readonly oneOf?: Allowed
}

/**
 * `haveField` as a predicate: documents whose value exists and is allowed (plan 0469). A document
 * whose value cannot be read is undecided (ADR-021). Its region is checked at the call, by the
 * engine, as eess-md checks it.
 */
export function predicateHaveField(spec: HaveFieldOptions): Predicate<MdDocument> {
  refusedAtCall(undefined, 'predicateHaveField', [spec])
  return recordedPredicate('predicateHaveField', true)
}
