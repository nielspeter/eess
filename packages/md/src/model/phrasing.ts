/**
 * Phrasing runs (plan 0539): the inline text of each paragraph, heading and table cell, as segments
 * that keep where each piece of text sits. A run's segments joined are its text, so a pattern can be
 * matched across emphasis and soft breaks; each segment says whether it is inline code and which link
 * holds it. `links()` keeps its own block walk (`links.ts`), which needs block ancestry and URL spans,
 * not runs.
 *
 * Not walked: fenced and indented code, front matter, and a block that is only HTML comments (bogus
 * ones included, `isOnlyComment`), which a reader never sees. What a reader sees but this walk cannot place in a run is
 * returned as unread text with its cause, never skipped: a raw HTML block, the text of a link written
 * in inline HTML, a reference-style link's text, a link definition's title, and an image's alt text
 * and title. A link's own title is read, as linked.
 */

/** Why a piece of text a reader sees is not in any run. */
export type UnreadCause =
  | 'html-block'
  | 'html-link'
  | 'reference-link'
  | 'definition-title'
  | 'image-alt'
  | 'image-title'
