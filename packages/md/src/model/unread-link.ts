/**
 * An HTML link eess-md cannot read (plan 0580), as its readers report it: `links()` on the subject
 * side (R4), and `sections().should().haveLink()` and `beLinkedBack()` where one stands in their
 * evidence (R6), each as `md/unread-link` with one text and one remedy per cause. After
 * `.that().haveLink()` the site is the kernel's undecided finding, under the rule's own id (ADR-021):
 * its message carries the same reason and remedy. In `model/`, below the conditions and the builders.
 */
export const UNREAD_LINK = 'md/unread-link'
