import type { Root } from 'mdast'

/**
 * A heading in a markdown document.
 */
export interface MdSection {
  /** Heading text, e.g. "Enforcement" */
  readonly name: string
  /** Heading level (1 = `#`, 2 = `##`, …) */
  readonly depth: number
  /** 1-based line where the heading starts */
  readonly line: number
}

/**
 * A GFM table in a markdown document.
 */
export interface MdTable {
  /** Header cell texts, trimmed */
  readonly header: readonly string[]
  /** Body rows, each an array of trimmed cell texts */
  readonly rows: readonly (readonly string[])[]
  /**
   * 1-based source line of each body row, parallel to `rows` (real mdast
   * positions, not derived — the file:line a diagnostic points at must be
   * exact). `rowLines[i]` is the line of `rows[i]`.
   */
  readonly rowLines: readonly number[]
  /** 1-based line where the table starts */
  readonly line: number
  /** Names of the enclosing headings, outermost first (nearest section is last) */
  readonly sectionPath: readonly string[]
}

/** A fenced code block in a markdown document. */
export interface MdCodeBlock {
  /** The info-string language, e.g. `mermaid`, `typescript`, or `null`. */
  readonly lang: string | null
  /** The block's contents. */
  readonly value: string
  /** 1-based line where the fence starts. */
  readonly line: number
}

/**
 * One markdown document in the corpus — the element type of `docs()`.
 *
 * The underlying mdast `Root` is exposed for advanced use, but the dialect's
 * own abstractions (`sections`, `tables`, and — in later phases — links and
 * pointers) are the intended surface.
 */
export interface MdDocument {
  /** Absolute file path */
  readonly file: string
  /** Repo-relative path (POSIX separators), e.g. `docs/adr/0001-x.md` */
  readonly relPath: string
  /** In a frozen folder — historical record; links still checked, pointers not examined (bug 0253) */
  readonly frozen: boolean
  /** Raw source text */
  readonly text: string
  readonly sections: readonly MdSection[]
  readonly tables: readonly MdTable[]
  /**
   * Code blocks (e.g. embedded `mermaid` diagrams) at any depth, in document order — including one
   * in a list item or a blockquote, whose `value` has the container's markers removed.
   */
  readonly codeBlocks: readonly MdCodeBlock[]
  /**
   * mdast root (internal / advanced): read-only. Deep-frozen, so a write throws `TypeError` in strict
   * code, and it may be the same object as another document's of the same text, so key per-document
   * state by the document, never by its `root` (bug 0657).
   */
  readonly root: Root
}
