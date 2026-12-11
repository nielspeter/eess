import type { MdDocument } from './document.js'

/**
 * What a box mark declares: open (it blocks a close), done, or unjudged (bug 0525): a box no close
 * rule judges, neither open nor done, that a rule can still select by its mark or its state.
 */
export type BoxMarkState = 'open' | 'done' | 'unjudged'

/** How a caller reads box marks beyond GFM's (plan 0454). */
export interface TaskItemOptions {
  /**
   * Box marks beyond GFM's `[ ]` and `[x]`, each declared open (it blocks a close), done, or
   * unjudged (no close rule judges it).
   */
  readonly marks?: Readonly<Record<string, BoxMarkState>>
}

/** A box in a document: GFM's `- [ ]`/`- [x]`, a declared mark, or one that is not read. */
export interface MdTaskItemRef {
  /** `true` only when `state` is `'done'`. Kept for compatibility; derived from `state` in one place. */
  readonly checked: boolean
  /** The mark as written: `' '`, `'x'`, `'X'`, or the extra mark. */
  readonly mark: string
  /**
   * GFM's `[ ]` is open and `[x]` done; an extra mark has its declared state. `'undeclared'` is a
   * mark no one declared; `'malformed'` is a near-GFM box (`[ x ]`, `[x]done`, an empty `- [ ]`).
   */
  readonly state: BoxMarkState | 'undeclared' | 'malformed'
  /**
   * The item's own text after the box: every paragraph of the item and every sub-item that is not
   * itself a box, with whitespace collapsed across lines (bug 0507). A nested box is its own box,
   * so its text is not here; fenced code and HTML are not prose and are not read.
   */
  readonly text: string
  /** 1-based line of the box in the source document. */
  readonly line: number
}

/** A box read as open, done or unjudged, with its document: what a `taskItems()` rule sees. */
export type ReadBox = Omit<MdTaskItemRef, 'state'> & {
  readonly state: BoxMarkState
  readonly doc: MdDocument
}
