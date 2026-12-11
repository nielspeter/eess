/**
 * ts-morph, loaded on its first use rather than when eess-ts is imported (finding 6150): ts-morph and
 * the TypeScript it carries take some 150 ms to load, and a run whose rules the engine judges whole
 * (no view, no checker, no project of the caller's) reads none of it. Every value of ts-morph eess-ts
 * reads is read through {@link loadedTsMorph}; its types are imported as types.
 */
import { createRequire } from 'node:module'
import type * as TsMorph from 'ts-morph'

let loaded: typeof TsMorph | undefined

/** ts-morph's module, loaded now if no read has loaded it yet. */
export function loadedTsMorph(): typeof TsMorph {
  if (loaded === undefined) {
    // eslint-disable-next-line @typescript-eslint/no-unsafe-assignment -- `require` is typed `any`: the module is ts-morph, typed by its own declarations above (ADR-005's interop boundary)
    const required: typeof TsMorph = createRequire(import.meta.url)('ts-morph')
    loaded = required
  }
  return loaded
}
