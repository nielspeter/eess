/**
 * Options for `linkResolves` — how a link URL is matched against the repo tree.
 * Defined beside `resolveLink` (`model/resolve-link.ts`), the one resolver both
 * share (plan 0404); re-exported here so existing imports keep working.
 */
export type { LinkResolveOptions } from '../model/resolve-link.js'
/** The rule id of a fragment `resolve()` cannot judge (bug 0575), reported whatever filters apply. */
export const FRAGMENT_NOT_JUDGED = 'md/fragment-not-judged'
