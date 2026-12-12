/**
 * Registered source text for files that are not on disk (ADR-024).
 *
 * A dialect whose files live in memory, as eess-md's `corpusFromText` does, claims a root and hands
 * the kernel the texts of the files under it. The kernel's waiver scan in `applyFilters` then reads a
 * claimed file's directives from those texts, never from the disk. This module owns the registry;
 * what a claim refuses and where the scan reads each file from are the kernel's (finding 5956), over
 * the registry as this module reads it.
 *
 * The registry lives on `globalThis` under a `Symbol.for` key, so every kernel copy in one realm
 * (two copies in one install tree, which `RELEASING.md` records happens) reads the same texts. That
 * also makes it writable by any code in the realm; the lookup's disk checks are what keep a forged
 * entry off a file that is on disk (clause 9).
 */
import { kernelDecided, member } from './native-seam.js'

/** The shape of the shared object. A change to it is a break (ADR-024 clause 6). */
const SHAPE_VERSION = 1
const KEY = Symbol.for('@nielspeter/eess/source-text')

interface Registry {
  readonly version: typeof SHAPE_VERSION
  readonly roots: Map<string, ReadonlyMap<string, string>>
}

function isRegistry(value: unknown): value is Registry {
  if (typeof value !== 'object' || value === null) return false
  if (!('version' in value) || value.version !== SHAPE_VERSION) return false
  if (!('roots' in value) || !(value.roots instanceof Map)) return false
  let wellFormed = true
  value.roots.forEach((files: unknown, root: unknown) => {
    if (typeof root !== 'string' || !(files instanceof Map)) {
      wellFormed = false
      return
    }
    files.forEach((text: unknown, key: unknown) => {
      if (typeof key !== 'string' || typeof text !== 'string') wellFormed = false
    })
  })
  return wellFormed
}

/**
 * What the registry key holds, as the kernel reads it: nothing, a registry of this shape (its roots
 * and texts, in their order), or what else was written there (`null`, its `typeof`, an object with
 * no numeric version, or its version). What each means is the kernel's.
 */
function slotOf(value: unknown): Record<string, unknown> {
  if (value === undefined) return { none: true }
  if (isRegistry(value))
    return { roots: [...value.roots].map(([root, files]) => [root, [...files]]) }
  if (value === null) return { foreign: 'null' }
  if (typeof value !== 'object') return { foreign: { typeof: typeof value } }
  if (!('version' in value) || typeof value.version !== 'number') return { foreign: 'noVersion' }
  return { foreign: { shape: String(value.version) } }
}

/**
 * The realm's registry, read now, as a terminal's request carries it: of this shape, its roots only,
 * each text asked for as the kernel's lookups need it (`sourceTexts`); `undefined` where there is none.
 */
export function sourceRegistry(): Record<string, unknown> | undefined {
  const value: unknown = Reflect.get(globalThis, KEY)
  if (value === undefined) return undefined
  return isRegistry(value) ? { claimed: [...value.roots.keys()] } : slotOf(value)
}

/** The registered texts the kernel asks for (`{ call: 'sourceTexts', wanted: [[root, key]…] }`), each or `null`. */
export function sourceTexts(call: Record<string, unknown>): Record<string, unknown> {
  const value: unknown = Reflect.get(globalThis, KEY)
  const wanted: unknown = call['wanted']
  const pairs: unknown[] = Array.isArray(wanted) ? wanted : []
  return {
    texts: pairs.map((pair) => {
      if (!isRegistry(value) || !Array.isArray(pair)) return null
      const root: unknown = pair[0]
      const key: unknown = pair[1]
      return typeof root === 'string' && typeof key === 'string'
        ? (value.roots.get(root)?.get(key) ?? null)
        : null
    }),
  }
}

/**
 * Claim `root`: each file under it is the text `files` holds for its path relative to `root`, and
 * nothing else. The kernel copies `files`; changing it afterwards changes nothing.
 *
 * Refused with an `ArchConfigError`, in the kernel's own words (a dialect adds its remedy): a
 * relative root; a root that exists on disk; a key that is not a canonical relative POSIX path, or a
 * value that is not a string; a root equal to, containing, or contained by a registered root, except
 * the same root with an exactly equal map; a registry of a shape this kernel does not know.
 */
export function registerSourceText(root: string, files: Readonly<Record<string, string>>): void {
  const entries = Object.entries(files)
  const texts = entries.map(([key, text]: [string, unknown]) => [
    key,
    typeof text === 'string' ? text : null,
  ])
  const value: unknown = Reflect.get(globalThis, KEY)
  // The root the kernel claimed (its normalised spelling), or none: claimed already with these texts.
  // The registry goes by its roots only, as a terminal's request carries it, where every root's texts
  // went with every claim (finding 5971): a root claimed already is the one whose texts a claim
  // compares, handed where the registry holds `root` as it is spelled, else asked for (`wants`).
  const held = isRegistry(value) ? value.roots.get(root) : undefined
  const slot = isRegistry(value)
    ? {
        claimed: [...value.roots.keys()],
        ...(held === undefined ? {} : { with: [root, [...held]] }),
      }
    : slotOf(value)
  let claimed = kernelDecided('registerSourceText', [root, texts, slot])
  const wants = member(claimed, 'wants')
  if (typeof wants === 'string' && isRegistry(value)) {
    claimed = kernelDecided('registerSourceText', [
      root,
      texts,
      { ...slot, with: [wants, [...(value.roots.get(wants) ?? [])]] },
    ])
    if (member(claimed, 'wants') !== undefined)
      throw new TypeError(`eess-native asked again for the texts of ${wants}`)
  }
  if (typeof claimed !== 'string') return
  const map = new Map(entries)
  if (isRegistry(value)) {
    value.roots.set(claimed, map)
    return
  }
  const registry: Registry = { version: SHAPE_VERSION, roots: new Map([[claimed, map]]) }
  // A non-writable key or a frozen `globalThis`: the texts would not be registered, and every
  // waiver in them would silently not apply; the kernel refuses it.
  if (!Reflect.set(globalThis, KEY, registry))
    kernelDecided('registerSourceText', [root, texts, { locked: true }])
}
