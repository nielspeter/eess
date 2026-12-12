import type { MdDocument, MdSection } from './document.js'
import type { Predicate } from '@nielspeter/eess'

/**
 * A section (plan 0496): a heading at the top level of a document, and the lines it governs. Named
 * `MdSectionElement`, not `MdSection`, because the released `MdSection` (an entry of
 * `MdDocument.sections`) already holds the plain name; md's other pairs give the element the plain
 * name and the model the suffix (`MdLinkRef`/`MdLink`, `MdTaskItemRef`/`MdTaskItem`).
 *
 * What a section is, is what `doc.sections` holds: an ATX or setext heading at the document's top
 * level (a setext heading's `line` is its text line). A heading inside a list item, a blockquote or
 * a footnote definition is not a section, and neither is an `<h2>` in an HTML block or a `#` line in
 * a fence. Parent and subsections are not fields: a section's subsections are the other sections it
 * `contains`.
 */
export interface MdSectionElement extends MdSection {
  readonly doc: MdDocument
  /** The headings that enclose it, outermost first, as `MdTable.sectionPath` and `MdLink.sectionPath` record them. */
  readonly sectionPath: readonly string[]
  /** The last line it governs: the line before the next heading at its depth or shallower, else the document's last line. */
  readonly endLine: number
}

/** How `haveSection` reads a section (plan 0496). */
export interface HaveSectionOptions {
  /** The heading level the section must have (1 to 6). Without it, any level counts. */
  readonly depth?: number
  /**
   * A section predicate at least one of the matching sections must satisfy (plan 0582), such as
   * `sectionsWithCodePointer()`. A section it cannot judge leaves the document undecided (ADR-021):
   * reported where the verdict depends on it, never a pass and never dropped.
   */
  readonly satisfying?: Predicate<MdSectionElement>
}
