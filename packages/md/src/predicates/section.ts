import { recordedPredicate } from '../recorded.js'
import { refusedAtCall } from '../native-record.js'
import { type Predicate } from '@nielspeter/eess'
import { type MdSectionElement } from '../model/sections.js'

/**
 * Plan 0496: the predicates over sections. Each that reads a section name records it in the
 * section-name registry, so the rule that holds it scans for a heading it cannot read. `areInSection`
 * is not here: it is `areInSectionPredicate` (`declared-block.ts`), one factory for links and
 * sections.
 */

/** The heading text matches `name`: a string exactly, or a `RegExp`, as `haveSection` matches. */
export function sectionsNamed(_name: string | RegExp): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsNamed')
}

/**
 * Sections under a heading matching `name`, at any depth above them: the root form of
 * `sections().that().areInSection()`, one factory with `links().areInSection()`.
 */
export function sectionsInSection(_name: string | RegExp): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsInSection')
}

/** The heading level is `depth` (1 to 6; anything else is refused). */
export function sectionsAtDepth(_depth: number): Predicate<MdSectionElement> {
  refusedAtCall(undefined, 'sectionsAtDepth', [_depth])
  return recordedPredicate('sectionsAtDepth')
}

/** Options for a subsection: the depth it must sit at, when it matters. */
export interface SubsectionOptions {
  /** The subsection's heading level (1 to 6). Without it, any depth below the section counts. */
  readonly depth?: number
}

/** Sections that contain a section of `name` (at `depth`, when given). */
export function sectionsWithSubsection(
  _name: string | RegExp,
  _options: SubsectionOptions = {},
): Predicate<MdSectionElement> {
  refusedAtCall(undefined, 'sectionsWithSubsection', [_name, _options])
  return recordedPredicate('sectionsWithSubsection')
}

/** Options for a code block a section holds: the language its tag must name, compared as ADR-019 says. */
export interface SectionCodeBlockOptions {
  readonly lang?: string
}

/**
 * Sections that hold something after their heading, subsections included: a block other than a
 * heading, a thematic break or an HTML comment. The predicate behind `sections().haveContent()`, for
 * `inSections()` and `satisfy()` (plan 0636).
 *
 * A section's lines include its subsections', so a document's title section holds whatever any
 * section in the document holds: inside `inSections`, narrow with `sectionsAtDepth()`, or
 * `not(inSections(…))` passes every element of a document that holds it once, anywhere.
 */
export function sectionsWithContent(): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsWithContent')
}

/**
 * Sections that hold a code block, tagged `lang` when given, in any letter case (ADR-019). The
 * predicate behind `sections().haveCodeBlock()` (plan 0636).
 *
 * A section's lines include its subsections', so a document's title section holds whatever any
 * section in the document holds: inside `inSections`, narrow with `sectionsAtDepth()`, or
 * `not(inSections(…))` passes every element of a document that holds it once, anywhere.
 */
export function sectionsWithCodeBlock(
  _options: SectionCodeBlockOptions = {},
): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsWithCodeBlock')
}

/**
 * Sections that hold a list item, at any depth. The predicate behind `sections().haveListItem()`
 * (plan 0636).
 *
 * A section's lines include its subsections', so a document's title section holds whatever any
 * section in the document holds: inside `inSections`, narrow with `sectionsAtDepth()`, or
 * `not(inSections(…))` passes every element of a document that holds it once, anywhere.
 */
export function sectionsWithListItem(): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsWithListItem')
}

/**
 * Sections that hold a link, as `links()` reads one: inline, reference-style, or an `href` in raw
 * HTML. A section whose only links are HTML links eess-md cannot read is undecided (ADR-021): a rule
 * reports each such site at its own line, and never selects or drops the section silently. Its
 * `test()` called directly on such a section throws an `ArchConfigError`: apply it through a rule,
 * or forward its `undecided()` with its `test()`. The predicate behind `sections().haveLink()` (plan
 * 0636).
 *
 * A section's lines include its subsections', so a document's title section holds whatever any
 * section in the document holds: inside `inSections`, narrow with `sectionsAtDepth()`, or
 * `not(inSections(…))` passes every element of a document that holds it once, anywhere.
 */
export function sectionsWithLink(): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsWithLink')
}

/**
 * Sections that hold a code pointer (`path.ext:line`), as `pointers()` reads one, in a subsection
 * too. Whether it is live is a second rule, `pointers(c)…resolve()`. The predicate behind
 * `sections().haveCodePointer()` (plan 0636).
 *
 * A section's lines include its subsections', so a document's title section holds whatever any
 * section in the document holds: inside `inSections`, narrow with `sectionsAtDepth()`, or
 * `not(inSections(…))` passes every element of a document that holds it once, anywhere.
 */
export function sectionsWithCodePointer(): Predicate<MdSectionElement> {
  return recordedPredicate('sectionsWithCodePointer')
}
