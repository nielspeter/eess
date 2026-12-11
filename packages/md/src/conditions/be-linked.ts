import { type Selection } from '@nielspeter/eess'
import type { MdMention } from '../model/mentions.js'

/** A `beLinked()` fix's configuration finding (plan 0550): nothing would be fixed, and nothing hides it. */
export const MENTION_FIX_CONFIG = 'md/mention-fix-config'

/**
 * How `beLinked()` fixes a plain mention (plan 0550): link it to the one record that holds its key.
 * Every part is the caller's (ADR-022): the records, from every source the corpus names, and how a
 * mention and a record are keyed.
 */
export interface MentionFix<R> {
  /** Every record a mention could name, from every source, as one selection. */
  readonly records: Selection<R>
  /** The key a mention names (`undefined` for none) and the key a record is. Keep digits as written. */
  readonly key: {
    readonly mention: (m: MdMention) => string | undefined
    readonly record: (r: R) => string
  }
  /** Where a record lives: a repository path, written relative to the mention, or an absolute URL. */
  readonly target: (r: R) => string
  /**
   * How this corpus names another project, read in the text around a mention: a match refuses the
   * fix. Required: a corpus that names no other project passes a pattern that matches nothing, `/(?!)/`.
   */
  readonly foreign: RegExp
}

/** `beLinked()`'s options. */
export interface BeLinkedOptions<R> {
  /** A fix for a plain mention, when exactly one record holds its key (plan 0550). */
  readonly fix?: MentionFix<R>
}
