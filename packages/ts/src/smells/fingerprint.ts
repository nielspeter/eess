import type { Node, SyntaxKind } from 'ts-morph'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsCall, nativeTsNumber, nodeArg } from '../native-call.js'

/**
 * A function body's shape, as the duplicate-bodies smell compares bodies: each descendant's kind,
 * the text of each identifier and literal, and the calls it makes. Built and compared by the
 * engine (`eess_ts_native::called`, finding 5209).
 */
export interface Fingerprint {
  readonly kinds: readonly SyntaxKind[]
  readonly texts: readonly (string | undefined)[]
  readonly calls: readonly string[]
  readonly nodeCount: number
  readonly distinctVocabulary: number
}

/** The fingerprint of `body` (`body.getDescendants()`, as the engine walks it). */
export function buildFingerprint(body: Node): Fingerprint {
  return nativeCalled('buildFingerprint', '@nielspeter/eess-ts', nativePassed([body]), () => {
    const v: unknown = nativeTsCall('buildFingerprint', [nodeArg(body)])
    const field = (k: string): unknown[] => {
      const f: unknown = typeof v === 'object' && v !== null ? Reflect.get(v, k) : undefined
      return Array.isArray(f) ? f : []
    }
    const count = (k: string): number =>
      Number(typeof v === 'object' && v !== null ? Reflect.get(v, k) : 0)
    return {
      kinds: field('kinds').map((k): SyntaxKind => Number(k)),
      texts: field('texts').map((t) => (typeof t === 'string' ? t : undefined)),
      calls: field('calls').map(String),
      nodeCount: count('nodeCount'),
      distinctVocabulary: count('distinctVocabulary'),
    }
  })
}

/** How alike two fingerprints are: the longest common run of kinds over the longer one, 0 to 1. */
export function computeSimilarity(a: Fingerprint, b: Fingerprint): number {
  return nativeCalled('computeSimilarity', '@nielspeter/eess-ts', nativePassed([a, b]), () => {
    return nativeTsNumber('computeSimilarity', [a, b])
  })
}
