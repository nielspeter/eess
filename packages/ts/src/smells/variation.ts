import type { Fingerprint } from './fingerprint.js'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsCall } from '../native-call.js'

/** One text that differs where two bodies' kinds align, and how often. */
export interface VariationAxis {
  readonly from: string
  readonly to: string
  readonly occurrences: number
}

/** What differs between two bodies whose kinds align (the engine's, finding 5209). */
export interface Variation {
  readonly axes: readonly VariationAxis[]
  readonly sharedTexts: number
  readonly comparedTexts: number
  readonly skipped: boolean
}

/** The texts that differ where `a`'s and `b`'s kinds align. */
export function variationBetween(a: Fingerprint, b: Fingerprint): Variation {
  return nativeCalled('variationBetween', '@nielspeter/eess-ts', nativePassed([a, b]), () => {
    const v: unknown = nativeTsCall('variationBetween', [a, b])
    const get = (k: string): unknown =>
      typeof v === 'object' && v !== null ? Reflect.get(v, k) : undefined
    const axes: unknown = get('axes')
    return {
      axes: (Array.isArray(axes) ? axes : []).map((x: unknown): VariationAxis => {
        const at = (k: string): unknown =>
          typeof x === 'object' && x !== null ? Reflect.get(x, k) : undefined
        return {
          from: String(at('from')),
          to: String(at('to')),
          occurrences: Number(at('occurrences')),
        }
      }),
      sharedTexts: Number(get('sharedTexts')),
      comparedTexts: Number(get('comparedTexts')),
      skipped: get('skipped') === true,
    }
  })
}
