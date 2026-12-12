import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import { recordBuilder } from '../native-record.js' // one line: eess's line numbers stay
import type { Corpus } from '../corpus.js'
import type { MdLink } from '../model/links.js'
import { ONE_READING_LINK } from '../model/one-reading-link.js'
import { UNREAD_LINK } from '../model/unread-link.js'
import type { LinkResolveOptions } from '../conditions/resolve.js'

export type { LinkResolveOptions } from '../conditions/resolve.js'

/** A link element: a link occurrence plus its containing document. */
export type { MdLink } from '../model/links.js'

/** An HTML link this rule cannot read: one finding per site per rule, unsuppressable (plan 0580, R4). */
export { ONE_READING_LINK, UNREAD_LINK }

/**
 * Rule builder over the corpus's markdown links.
 */
export class LinkRuleBuilder extends CorpusRuleBuilder<MdLink> {
  constructor(corpus: Corpus) {
    super(corpus)
    recordBuilder(this, 'links', nativePassed([corpus]))
  } // ADR-025 clause 2: a builder records its plan as it is made

  /** Filter to links that point within the repo (no scheme). */
  areInternal(): this {
    return this.copy()
  }

  /** Filter to links with an external scheme (http, mailto, protocol-relative). */
  areExternal(): this {
    return this.copy()
  }

  /**
   * Filter to links declared under `label` (plan 0405), in any of the ledger's
   * forms (`**Label:**`, `**Label**:`, `__Label__:`, `Label:`), matched exactly
   * and case-sensitively. A link is under the label when it sits in the block the
   * label opens, in that block's nested lists, or — for a label alone on its line
   * — in the lists directly after it. The nearest label decides: walking out from
   * the link, the first block that is the label, or opens with a wrapped label of
   * its own, settles it; a plain line that is not the label settles nothing.
   *
   * The rule also reports, over the whole corpus, what it cannot read: a wrapped
   * label that misses the declared one only by case or spacing, a different
   * wrapped label inside the declaration, the label where no block starts, and a
   * wrapped declaration with nothing under it. That check
   * runs through this method only: a selection taken with `.select()` carries no
   * findings, so it carries no such check either.
   */
  areLabelled(_label: string): this {
    return this.copy()
  }

  /**
   * Filter to links under a heading matching `name` — a string exactly, or a
   * `RegExp` — at any depth beneath it, matched the way `haveSection()` matches
   * (plan 0405). A heading that misses a string `name` only by case or spacing
   * is reported, as for `areLabelled()`; the scan is the one every corpus
   * builder shares (plan 0496).
   */
  areInSection(_name: string | RegExp): this {
    return this.copy()
  }

  /**
   * Condition: internal links resolve to an existing repo file. Static-site
   * corpora with extensionless links pass `tryExtensions`/`tryIndex`, e.g.
   * `resolve({ tryExtensions: ['.md'], tryIndex: 'index.md' })`.
   */
  resolve(_options?: LinkResolveOptions): this {
    return this.copy()
  }

  /**
   * Filter to links whose target is not a frozen document (plan 0406) — a frozen
   * record is history and cannot be edited to answer. Pass the options you pass
   * `beLinkedBack()`, so the two resolve a link the same way. Every other target
   * is kept, and examined.
   */
  haveLiveTargets(_options?: LinkResolveOptions): this {
    return this.copy()
  }

  /**
   * Condition: each link's target links back to the link's document (plan 0406).
   * Any link back answers; several are one answer, and an incidental mention
   * counts. A target that cannot answer — frozen, outside the corpus, missing, a
   * directory, the record itself, an external URL — is one finding naming its
   * cause, with its remedy as the suggestion. Takes the options `resolve()`
   * takes, so a corpus with extensionless links resolves both ends the same way.
   */
  beLinkedBack(_options?: LinkResolveOptions): this {
    return this.copy()
  }
}
nativeSteps(LinkRuleBuilder)

/**
 * Entry point: build rules over the corpus's links: Markdown inline and reference-style links, and an
 * `href` on an `<a>` or `<area>` in raw HTML (plan 0580). An HTML link that cannot be read is reported
 * as `md/unread-link`, unsuppressable, wherever the rule's predicates reach it.
 */
export function links(corpus: Corpus): LinkRuleBuilder {
  return new LinkRuleBuilder(corpus)
}
