import type { UnreadCause } from './phrasing.js'
import type { MdDocument } from './document.js'
import type { LinkTarget } from './resolve-link.js'

/**
 * Mentions (plan 0539): every match of the caller's pattern in a document's phrasing runs. eess-md
 * fixes no pattern, lane or key (ADR-022): the pattern is the caller's, and its named captures ride
 * on each element. The match runs over a run's joined text, so a mention split by emphasis or by a
 * soft break (a `\n` in the text) is one match, when the caller's pattern allows the break.
 */

/** A match of the caller's pattern in one document's tree, as `collectMentions` reads it. */
export interface MdMentionMatch {
  /** 1-based line of the match's first character. */
  readonly line: number
  /** The matched text, as joined from the run (a soft break is a `\n`). */
  readonly text: string
  /** The pattern's named captures; a group that did not take part is absent. */
  readonly groups: Readonly<Record<string, string>>
  /** Any part of the match sits in inline code. */
  readonly inCode: boolean
  /** The link holding the match's last character, if any. */
  readonly link?: { readonly url: string }
  /**
   * Under `keepBackticks` (plan 0647): the names of the pattern's groups whose whole capture lies
   * inside one inline-code span, between its backticks. Absent without the opt-in, so a reading that
   * did not ask cannot be mistaken for one in which no group is code.
   */
  readonly codeGroups?: readonly string[]
}

/** How a document's text is read for mentions (plan 0647). */
export interface MentionReading {
  /**
   * Run the pattern over the text with inline code's backticks kept, as `MdMentionLink.text` reads
   * a link's text, and say which groups lie wholly inside one code span (`codeGroups`).
   */
  readonly keepBackticks?: boolean
}

/** Where a mention sits in its document's source, as 0-based offsets, end exclusive (plan 0550). */
export interface MdMentionSpan {
  readonly start: number
  readonly end: number
}

/** The link a mention sits in, and where it points (plan 0549). */
export interface MdMentionLink {
  readonly url: string
  /**
   * The link's whole text, joined as a heading's is, so it compares with a title: inline code keeps
   * its backticks, an image adds nothing, the ends are trimmed. Not `links()`'s `MdLinkRef.text`,
   * which drops the backticks.
   */
  readonly text: string
  /** Where the link resolves, as `links()` resolves it (`resolveLink`), with the rule's resolve options. */
  readonly target: LinkTarget
  /**
   * Where the mention starts in `text`, in characters. Absent in three cases: the mention begins
   * before the link (`plan [0070](…)`); it sits in the link's title; or the link holds inline HTML
   * or a hard line break, whose text this walk and `text` join differently, so no place in `text`
   * is known. Absent never means a place: read it as "not known to start in `text`".
   */
  readonly offset?: number
}

/** A match of the caller's pattern in a document's text, with the link it sits in. */
export interface MdMentionRef extends Omit<MdMentionMatch, 'link'> {
  /** The link holding the match's last character, if any. */
  readonly link?: MdMentionLink
  /**
   * The match's place in the source, present only when the source there is the matched text: no
   * escape, entity, emphasis, inline code edge or line break inside it. A fix can only write here.
   */
  readonly span?: MdMentionSpan
}

/** A mention: a match of the caller's pattern in a document's text, with its document. */
export type MdMention = MdMentionRef & { readonly doc: MdDocument }

/** A match in text a reader sees but no run holds, with the reason it is not read. */
export interface UnreadMentionRef {
  readonly line: number
  readonly text: string
  readonly groups: Readonly<Record<string, string>>
  readonly cause: UnreadCause
}

/** A match in text no rule can read, with its document. */
export type MdUnreadMention = UnreadMentionRef & { readonly doc: MdDocument }
