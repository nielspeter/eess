import { recordedCondition } from '../recorded.js'
import { refusedAtCall } from '../native-record.js'
import type { Condition } from '@nielspeter/eess'
import type { MdDocument } from '../model/document.js'
import { type HaveSectionOptions } from '../model/sections.js'

export type { HaveSectionOptions } from '../model/sections.js'

/**
 * Condition: every matched document must have a heading matching `name` (at `depth`, when given).
 * A heading of the name that does not count, at another depth or inside a list item or blockquote,
 * is named in the finding. With `depth`, the name is recorded for the section-name scan (plan 0496).
 */
export function haveSection(
  _name: string | RegExp,
  _options: HaveSectionOptions = {},
): Condition<MdDocument> {
  refusedAtCall(undefined, 'haveSection', [_name, _options])
  return recordedCondition('haveSection')
}

export interface HaveTableOptions {
  /** Restrict to a table under this heading. */
  readonly section?: string | RegExp
  /** Each regex must match at least one header cell. */
  readonly columns: readonly RegExp[]
}

/** Condition: the document must contain a GFM table with the required columns. */
export function haveTable(_opts: HaveTableOptions): Condition<MdDocument> {
  return recordedCondition('haveTable')
}

/** Condition: every matched document has a title (a first heading at depth 1), matching `name` if given. */
export function haveTitle(_name?: string | RegExp): Condition<MdDocument> {
  return recordedCondition('haveTitle')
}
