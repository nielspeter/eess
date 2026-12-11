import type { MdDocument } from './document.js'

/** A `path.ext:line[-end]` code pointer occurrence within a document. */
interface MdPointerRef {
  /** The cited path, e.g. `server/routers/admin.ts` or `[id].vue`. */
  readonly path: string
  /** First referenced code line. */
  readonly startLine: number
  /** Last referenced code line (== startLine when no range). */
  readonly endLine: number
  /** Verbatim pointer text, e.g. `admin.ts:493-495`. */
  readonly raw: string
  /** 1-based line in the source document where the pointer appears. */
  readonly line: number
  /** Char offset span of the `path` portion within the document source (for autofix, plan 0066). */
  readonly pathStart: number
  readonly pathEnd: number
}

/** A pointer with its owning document attached — the element the builders and conditions operate on. */
export interface MdPointer extends MdPointerRef {
  readonly doc: MdDocument
}
