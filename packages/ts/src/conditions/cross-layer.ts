import { pairsByTheCaller, recordedPairCondition } from '../core/recorded.js'
import { nativeCalled, marksOwnEmptyDiscovery, nativePassed } from '@nielspeter/eess/internal'
import type { SourceFile } from 'ts-morph'
import type { PairCondition } from '../core/pair-condition.js'
// Every condition here now declares `PairConditionContext`, because all three
// read `context.layers` (plan 0080). The bivariance property that let the two
// siblings keep `ConditionContext` is still true and still matters for external
// implementers — it is asserted in `tests/presets`-adjacent type probes rather
// than relied on here.
import type { ArchViolation } from '@nielspeter/eess'
import type { LayerPair, Layer } from '../models/cross-layer.js'

export function haveMatchingCounterpart(_explicitLayers?: Layer[]): PairCondition {
  return recordedPairCondition(
    'haveMatchingCounterpart',
    '@nielspeter/eess-ts',
    nativePassed([_explicitLayers]),
  )
}

/**
 * The matched pair must have consistent exported symbol names.
 *
 * Takes two extractor functions that pull symbol names from each side.
 * Every symbol extracted from the left file must appear in the right file.
 */
export function haveConsistentExports(
  _extractLeft: (file: SourceFile) => string[],
  _extractRight: (file: SourceFile) => string[],
): PairCondition {
  return recordedPairCondition(
    'haveConsistentExports',
    '@nielspeter/eess-ts',
    nativePassed([_extractLeft, _extractRight]),
  )
}

/**
 * Custom pair assertion — shorthand for inline PairCondition.
 *
 * The provided function is called for each pair. Return an `ArchViolation`
 * to signal failure, or `null` if the pair is consistent.
 */
export function satisfyPairCondition(
  description: string,
  fn: (pair: LayerPair) => ArchViolation | null,
): PairCondition {
  return nativeCalled(
    'satisfyPairCondition',
    '@nielspeter/eess-ts',
    nativePassed([description, fn]),
    () => {
      // It owns its empty layers (plan 0081), which the engine reports; `fn` judges the pairs.
      return marksOwnEmptyDiscovery(pairsByTheCaller(description, fn))
    },
  )
}
