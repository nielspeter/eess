import type { CompilerOptions } from 'ts-morph'
import { nativeCalled, nativePassed } from '@nielspeter/eess/internal'
import { nativeTsBoolean } from '../native-call.js'

/**
 * The compiler flags that `strict: true` turns on implicitly. tsc resolves each
 * of these via `getStrictOptionValue` — `getCompilerOptions()` returns them
 * UNSET when only `strict` is present, so the rule must mirror that resolution.
 *
 * NOTE: this list is a manual mirror of tsc's strict family and must be updated
 * when TypeScript adds a strict-governed flag. Pinned to TypeScript ~5.9
 * (`strictBuiltinIteratorReturn` added in 5.6). The `satisfies` check below fails
 * to compile if a name here is not a real `CompilerOptions` key. A count check
 * alone can't detect a NEW TS flag this list is missing (the array length never
 * changes on its own), so the test suite also pins the TypeScript minor version
 * — a bump trips it and forces a manual re-check of this family.
 */
const STRICT_FAMILY = [
  'alwaysStrict',
  'noImplicitAny',
  'noImplicitThis',
  'strictBindCallApply',
  'strictBuiltinIteratorReturn',
  'strictFunctionTypes',
  'strictNullChecks',
  'strictPropertyInitialization',
  'useUnknownInCatchVariables',
] as const satisfies ReadonlyArray<keyof CompilerOptions>

export type StrictFamilyFlag = (typeof STRICT_FAMILY)[number]

const STRICT_FAMILY_SET: ReadonlySet<string> = new Set(STRICT_FAMILY)

/** How many flags the strict family governs. Guarded by a test against TS drift. */
export const STRICT_FAMILY_SIZE = STRICT_FAMILY.length

export function isStrictFamily(key: string): key is StrictFamilyFlag {
  return nativeCalled('isStrictFamily', '@nielspeter/eess-ts', nativePassed([key]), () => {
    return STRICT_FAMILY_SET.has(key)
  })
}

/**
 * Mirror of tsc's `getStrictOptionValue` for the strict family.
 *
 * The effective value of a strict-family flag is:
 *   1. its explicit value, if set (true or false); otherwise
 *   2. the value of `strict`, if set; otherwise
 *   3. `false` (the TypeScript default before `strict`).
 */
export function resolveFlag(opts: CompilerOptions, flag: StrictFamilyFlag): boolean {
  return nativeCalled('resolveFlag', '@nielspeter/eess-ts', nativePassed([opts, flag]), () => {
    // What it reads of `opts`, as stock reads it (`strict` only where the flag is not set), as
    // data; the engine decides (finding 5956's E22).
    const explicit: unknown = opts[flag]
    const strict: unknown = explicit === undefined ? opts.strict : undefined
    const read = Object.fromEntries([
      ['strict', described(strict)],
      [flag, described(explicit)],
    ])
    return nativeTsBoolean('resolveFlag', [read, flag])
  })
}

/** A caller's value as the engine reads it: as it is where JSON holds it, else described. */
function described(v: unknown): unknown {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'number' && !Number.isFinite(v)) return { $number: String(v) }
  if (typeof v === 'bigint') return { $bigint: v.toString() }
  if (v === null || typeof v === 'boolean' || typeof v === 'number' || typeof v === 'string')
    return v
  return { $typeof: typeof v }
}
