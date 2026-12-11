import { recordedCondition } from '../recorded.js'
import type { Condition } from '@nielspeter/eess'
import type { MdDocument } from '../model/document.js'
import { type MdRow, type ColumnSpec } from '../model/rows.js'

export interface HaveTableRowsOptions {
  /** Restrict to a table under this heading. */
  readonly section?: string | RegExp
  /** role → header pattern. The table must have all of these columns; the row
   * validator reads cells via `ctx.get(role)`. */
  readonly columns: ColumnSpec
  /** Return violation messages for a data row (empty = row is fine). */
  readonly row: (ctx: MdRow) => string[]
}

/**
 * Generic table-row validator — the primitive `adrEnforcement` composes. For
 * each document, finds the first table (optionally within a section) whose
 * header matches every column pattern, and runs the `row` callback per data
 * row. Table presence itself is `haveTable`'s job; this validates the rows of a
 * matching table. Row extraction is shared with the `rows()` entry point via
 * `matchTableRows` (here in `first` mode, preserving the historical
 * single-table behavior); the reported line stays the table's start line.
 */
export function haveTableRowsSatisfying(_opts: HaveTableRowsOptions): Condition<MdDocument> {
  return recordedCondition('haveTableRowsSatisfying')
}
