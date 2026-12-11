import { recordedPredicate } from '../recorded.js'
import type { Predicate } from '@nielspeter/eess'
import type { MdDocument } from '../model/document.js'
import type { MdSectionElement } from '../model/sections.js'

type HasDoc = { readonly doc: MdDocument }

/**
 * Lift a document predicate onto any element that carries its document:
 * `taskItems(c).that().satisfy(inDocuments(areLive()))`. A document the predicate cannot judge
 * (ADR-021) leaves its elements undecided, reported by the rule, never dropped.
 *
 * Compose inside the scope (`inDocuments(or(p, q))`), not around it: a positive rule names a scope
 * that matched no document only when the scope is one of its own predicates.
 */
export function inDocuments<T extends HasDoc>(_p: Predicate<MdDocument>): Predicate<T> {
  return recordedPredicate('inDocuments', 'undecided' in _p)
}

type OnALine = { readonly doc: MdDocument; readonly line: number }

/**
 * Plan 0503 — lift a section predicate onto any element that sits on a line of its document
 * (boxes, links, pointers, rows, terms, fields): `taskItems(c).that().satisfy(inSections(
 * sectionsNamed('Acceptance criteria')))`. An element is in a section when the section contains its
 * line, from the heading line to its last line; "under" is any enclosing section, so a box under
 * `### Detail` inside `## Acceptance` is under both. Membership is strong Kleene over the enclosing
 * sections (ADR-021): selected when `p` holds for one, undecided when it holds for none and cannot
 * judge one, otherwise not selected.
 *
 * The section names `p` reads are recorded for the section-name scan when `p` is one of md's
 * section predicates itself; one wrapped in the kernel's `not()`, `and()` or `or()` is not seen,
 * since those keep no reference to their inputs (bug 0512). On a positive rule a scope that selects
 * no section is named; on `notExist()` it is green, as an absence rule over nothing is: guard it.
 */
export function inSections<T extends OnALine>(_p: Predicate<MdSectionElement>): Predicate<T> {
  return recordedPredicate('inSections', 'undecided' in _p)
}
