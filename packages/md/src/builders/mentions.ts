import type { Corpus } from '../corpus.js'
import { nativeSteps, nativePassed } from '@nielspeter/eess/internal'
import type { MdMention, MdUnreadMention } from '../model/mentions.js'
import type { LinkResolveOptions } from '../model/resolve-link.js'
import type { BeLinkedOptions } from '../conditions/be-linked.js'
import { CorpusRuleBuilder } from './corpus-rule-builder.js'
import { recordBuilder, refusedAtCall } from '../native-record.js' // one line: eess's line numbers stay

export type { MdMention, MdUnreadMention }

/** What a `mentions()` rule matches: the caller's pattern. No default exists (ADR-022). */
export interface MentionOptions {
  readonly pattern: RegExp
  /**
   * How a mention's `link.target` resolves (plan 0549): the options a `links().resolve()` rule takes,
   * so a corpus with extensionless links does not read every link as `missing`.
   */
  readonly resolve?: LinkResolveOptions
  /**
   * Run the pattern over the text with inline code's backticks kept, as `MdMentionLink.text` reads a
   * link's text, and give each mention `codeGroups`: the pattern's named groups that lie wholly
   * inside one inline-code span (plan 0647). Off by default, so every existing rule reads as before.
   */
  readonly keepBackticks?: boolean
}

/** A mention in text this rule cannot read: one finding per mention, unsuppressable. */
export const UNREAD_MENTION = 'md/unread-mention'

/**
 * Rule builder over mentions (plan 0539): every match of the caller's pattern in a document's
 * paragraphs, headings and table cells, inline code included. A match in text this rule cannot read
 * is never an element: it is reported, unless the rule's predicates decide it out without its link.
 */
export class MentionRuleBuilder extends CorpusRuleBuilder<MdMention> {
  constructor(corpus: Corpus, options: MentionOptions) {
    super(corpus)
    recordBuilder(this, 'mentions', nativePassed([corpus, options])) // ADR-025 clause 2: a builder records its plan as it is made
    refusedAtCall(undefined, 'mentions', [corpus, options])
  }

  /** Filter to mentions in documents whose repo-relative path matches the file glob. */
  resideInFile(_glob: string): this {
    return this.copy()
  }

  /** Filter to mentions in documents whose repo-relative path matches the folder glob. */
  resideInFolder(_glob: string): this {
    return this.copy()
  }

  /**
   * Every selected mention sits in a link. Presence only: the link's target is not judged. With
   * `fix`, a plain mention exactly one record holds carries a fix linking it there (plan 0550).
   */
  beLinked<R>(_options: BeLinkedOptions<R> = {}): this {
    refusedAtCall(this, 'beLinked', [_options])
    return this.copy()
  }

  /**
   * Every selected mention names code that appears in the file it cites (plan 0648): the pattern's
   * `name` group, as a whole token, in the file its `path` group resolves to, in code or in text. It
   * claims the file holds the name, not that a cited line does. Needs the mentions read with
   * `keepBackticks`, and `name` and `path` each inside one code span; refused when the rule is
   * built otherwise. A mention it cannot judge is a finding that fails `.warn()`.
   */
  appearInTheCitedFile(): this {
    refusedAtCall(this, 'appearInTheCitedFile', [])
    return this.copy()
  }
}
nativeSteps(MentionRuleBuilder)

/**
 * Entry point: rules over every match of `pattern` in the corpus's text (plan 0539):
 * `mentions(c, { pattern: /\b(?<kind>bug|plan)\s+(?<n>\d{3})\b/gi }).should().beLinked().check()`.
 */
export function mentions(corpus: Corpus, options: MentionOptions): MentionRuleBuilder {
  return new MentionRuleBuilder(corpus, options)
}
