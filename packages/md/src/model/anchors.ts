/**
 * How a renderer turns a document into the anchors a link's fragment can reach (bug 0136, spike
 * 0574 decision 1). The rule is the **linking** document's renderer's, since a reader stays in one
 * renderer. eess-md names one renderer, as the default: {@link githubAnchors}, github.com's. Any
 * other is the caller's to pass, through `LinkResolveOptions.anchors`.
 */
export interface AnchorRule {
  /** The renderer's name, as a finding names the rule that judged a fragment. */
  readonly name: string
  /**
   * Each heading's id, from every heading's text in document order, at any depth: list in, list
   * out, so the renderer's numbering of a repeated heading and an explicit `{#id}` live here. A
   * result of another length is a configuration error. It must give the same ids for the same
   * headings: a document's anchors are cached per rule. The text is eess-md's reading of the
   * heading: its text and inline code, without raw HTML, an image's alt or a break.
   */
  readonly ids: (headings: readonly string[]) => readonly string[]
  /** Other fragments an anchor also answers to (GitHub's `user-content-` form); none if absent. */
  readonly aliases?: (id: string) => readonly string[]
  /** Whether the renderer keeps attribute `attribute` of HTML element `element` as an anchor. */
  readonly keepsHtmlAnchor: (element: string, attribute: string) => boolean
  /**
   * The pages the host shows for a directory, by file name, tried in order (GitHub's:
   * `README.md`), against the first that exists of which a fragment on a directory link is judged
   * (bug 0575). Absent or empty: such a fragment is not judged.
   */
  readonly directoryPages?: readonly string[]
}

/**
 * What a fragment found in its target (spike 0574 decision 3): an anchor, none (with the anchors
 * nearest to it), or a percent-encoding that does not decode. The fragment is as the link writes
 * it, without its `#`.
 */
export type FragmentVerdict =
  | { readonly kind: 'found' }
  | {
      readonly kind: 'absent'
      readonly fragment: string
      /** The rule that judged it, by its `name`. */
      readonly rule: string
      /** Up to three anchors nearest to the fragment, one differing only in letter case first. */
      readonly nearest: readonly string[]
      /** An anchor that differs from the fragment only in letter case, if one does. */
      readonly caseOnly?: string
      /**
       * The HTML element and attribute (`id` or `name`) the fragment names, when the rule does not
       * count that attribute of that element as an anchor: the rule's choice, not the author's slip.
       */
      readonly uncounted?: { readonly element: string; readonly attribute: string }
    }
  | { readonly kind: 'malformed'; readonly fragment: string }
  /** A line fragment (`#L5`, `#L5-L9`, `#L5C3`) past the file's last line, or a column past its line. */
  | {
      readonly kind: 'out-of-range'
      readonly fragment: string
      /** How many lines the file has. */
      readonly lines: number
      /** The line, and the column with that line's length, that is out of range. */
      readonly line: number
      readonly column?: { readonly column: number; readonly length: number }
    }
  /** A fragment this rule cannot judge (bug 0575): ADR-021's class, an unsuppressable finding. */
  | {
      readonly kind: 'not-judged'
      readonly fragment: string
      readonly reason: NotJudgedReason
      /** The file the fragment would be read in, when it is not the link's own target (a directory's page). */
      readonly file?: string
      /** The page the rule names for a directory, for `no-directory-page`. */
      readonly page?: string
    }

/**
 * Why a fragment is not judged: its target is a file the corpus ignores; a text file that is not
 * Markdown, with a fragment that is not a line; a file that is not text, which has no lines; a
 * directory without the page the rule names for it, or a rule that names none; a file that cannot be
 * read; or the linking document itself, when the corpus did not load it.
 */
export type NotJudgedReason =
  | 'ignored'
  | 'not-markdown'
  | 'not-text'
  | 'no-directory-page'
  | 'no-page-rule'
  | 'unreadable'
  | 'not-loaded'
