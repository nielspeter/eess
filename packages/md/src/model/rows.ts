import type { MdDocument, MdTable } from './document.js'

/**
 * A single body row of a GFM table, as a first-class element.
 *
 * This is the element type of the `rows()` entry point and the context passed
 * to `haveTableRowsSatisfying`'s row validator — one type, two consumers. A row
 * carries its located-column accessor (`get`), its real source line, and back
 * references to the document and table it came from.
 */
export interface MdRow {
  /** The row's cells, trimmed. */
  readonly cells: readonly string[]
  /** Cell text for a located column role (`''` if the role's column wasn't found). */
  readonly get: (role: string) => string
  /** 0-based data-row index within its table (header excluded). */
  readonly rowIndex: number
  /** 1-based source line of this row — the exact file:line for diagnostics. */
  readonly line: number
  /** The document this row belongs to. */
  readonly doc: MdDocument
  /** The table this row belongs to. */
  readonly table: MdTable
}

/** How role names map to header-column patterns. Every role must be present. */
export type ColumnSpec = Readonly<Record<string, RegExp>>

/** Options shared by `rows()` and `haveTableRowsSatisfying`. */
export interface RowMatchOptions {
  /** Restrict to tables under a heading matching this. */
  readonly section?: string | RegExp
  /**
   * role → header pattern. A table participates only if its header matches
   * every pattern; the row's `get(role)` then reads the located cell.
   */
  readonly columns: ColumnSpec
}

/**
 * How many matching tables to draw rows from:
 * - `all` (default) — every matching table contributes rows. A correspondence
 *   source (`rows()`) must not silently ignore a second matching table.
 * - `first` — only the first matching table, preserving the historical
 *   `haveTableRowsSatisfying` semantics.
 */
export type RowMatchMode = 'all' | 'first'
