import { describe, expect, it } from 'vitest'
import { DECLARE_INSTEAD, UNSUPPRESSABLE } from '@nielspeter/eess/internal'

/**
 * The mechanisms that refuse the finding. What each refuses is the engine's, pinned by its recorded
 * cases; the probes that asked eess-ts's own filters were retired with them (finding 5918).
 */
const refuses: readonly string[] = [
  '.excluding()',
  '.warn()',
  ".asSeverity('warn')",
  '// eess-exclude',
  'baseline',
  'diff-aware',
]

describe('the unsuppressability sentence is true and complete', () => {
  it('every mechanism that refuses is named — this is the direction that failed', () => {
    // Under-claim. The inline comment refused and went unnamed for two releases.
    for (const name of refuses) {
      expect(
        UNSUPPRESSABLE.includes(name),
        `${name} refuses the finding but the sentence does not name it`,
      ).toBe(true)
    }
  })

  it('the declaration advice is NOT carried by every finding', () => {
    // It lived in UNSUPPRESSABLE, which every configuration finding carries — so
    // it was stapled to findings a declaration cannot settle. Measured: on the
    // assertion-gate finding and on a dead selector glob, adding .expectEmpty()
    // changes nothing, because both are decided before any declaration is
    // consulted. The reader declares, re-runs, gets the identical failure with
    // the identical advice — ADR-009 rule 2's loop, introduced by the sentence
    // written to close one. On the dead-glob kind it is worse than a no-op:
    // there overrides:'off' IS the working exit and declaring is not.
    expect(UNSUPPRESSABLE).not.toContain('declare that instead')
    expect(DECLARE_INSTEAD).toContain('declare that instead')
  })
})
