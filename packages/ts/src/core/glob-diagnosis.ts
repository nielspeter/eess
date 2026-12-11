import type { GlobSite } from '@nielspeter/eess'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsText } from '../native-call.js'

/**
 * Why a glob matches nothing.
 *
 * Two of these name a cause, and only because the fix is a transformation that
 * can be *verified*: removing `./`, and adding the `**\/` anchor. A third,
 * `file-not-folder`, is verifiable in the other direction — the glob matches a
 * file and no directory, and the predicate reads directories. Everything else
 * falls into `no-match`, which lists likely causes without asserting one.
 *
 * That restraint is deliberate and was learned the hard way. Earlier revisions
 * asserted a specific cause — "the directory does not exist", "append `/**`" —
 * and each was false on a reachable input: a glob targeting a file, a
 * directory whose name ends in `]`, a path that plainly existed. Under ADR-008
 * a confidently wrong cause is worse than an honest list, because the agent
 * acts on it.
 */
export type GlobFault = 'dot-segment' | 'unanchored' | 'file-not-folder' | 'no-match'

/**
 * The faults decidable from the glob string alone, with no project to compare
 * against.
 *
 * Split out because two callers need exactly this and nothing more: the
 * `assignedFrom()` message, which groups entries by cause before any universe
 * is available, and `diagnoseGlob` below. One source of truth for the syntax
 * rules, so the two can never drift into disagreeing about what `./src/**` is.
 */
export function syntacticFault(
  glob: string,
  kind: GlobSite['kind'],
  base?: GlobSite['base'],
): 'dot-segment' | 'unanchored' | undefined {
  const given = nativePassed([glob, kind, base])
  if (base === undefined) base = 'absolute'
  return nativeCalled('syntacticFault', '@nielspeter/eess-ts', given, () => {
    const fault = nativeTsText('syntacticFault', [glob, kind, base])
    return fault === 'dot-segment' || fault === 'unanchored' ? fault : undefined
  })
}
