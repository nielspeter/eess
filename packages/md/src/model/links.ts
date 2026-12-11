import type { MdDocument } from './document.js'

/** A link reference definition, `[label]: url`, as a reference-style link reads it (bug 0558). */
export interface MdLinkDefinition {
  /**
   * The definition's label as the source writes it, escapes and entities kept (`[a\\*b]`), so a
   * finding names text the author can find; mdast's `label` where the source cannot be read.
   */
  readonly label: string
  /** 1-based line of the definition. */
  readonly line: number
}

/** A markdown link occurrence within a document (before doc back-reference). */
interface MdLinkRef {
  /** Raw URL as written, e.g. `./other.md#section` or `https://example.com`. */
  readonly url: string
  /** Link text. */
  readonly text: string
  /** 1-based line in the source document. */
  readonly line: number
  /** True for `scheme:` / protocol-relative URLs (http, https, mailto, //…). */
  readonly external: boolean
  /**
   * Char offset span of the URL within the document source, for autofix
   * (plan 0066). Present only when the URL is locatable in the raw source
   * (plain paths; percent-encoded/entity URLs may be absent) — a fix is emitted
   * only when the exact span is known.
   */
  readonly urlStart?: number
  readonly urlEnd?: number
  /** The innermost block that holds this link (plan 0405); absent in a heading or a table cell. */
  readonly block?: MdLinkBlock
  /**
   * Every block enclosing this link, outermost first, ending with `block` — the
   * paragraphs and list items it sits in, and a label alone on its paragraph for
   * the lists directly after it (plan 0405). Mirrors `sectionPath`.
   */
  readonly blockPath?: readonly MdLinkBlock[]
  /**
   * The sections that contain this link, outermost first, as `MdTable.sectionPath` records them:
   * read from the section index (bug 0502), so a heading in a list item or blockquote, which does
   * not start a section, is never in it. Set by `linksOf`.
   */
  readonly sectionPath?: readonly string[]
  /**
   * For a reference-style link, `[text][label]`, `[label][]` or `[label]` (bug 0558): the definition
   * that holds its URL. `url`, `urlStart` and `urlEnd` are the definition's, and `line` is the
   * reference's own.
   */
  readonly definition?: MdLinkDefinition
}

/**
 * A block that can hold a link (plan 0405): a paragraph or a list item.
 *
 * `line` is the block's first source line; `text` is that line from the block's
 * content column, so a list marker (`-`, `1.`), a task box (`[ ]`) and a
 * blockquote `>` are not part of it.
 */
export interface MdLinkBlock {
  readonly line: number
  readonly text: string
}

/** A link with its owning document attached — the element the builders and conditions operate on. */
export interface MdLink extends MdLinkRef {
  readonly doc: MdDocument
}
