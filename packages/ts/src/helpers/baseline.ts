import type { ArchViolation } from '@nielspeter/eess'
import { nativeTsCall, nativeTsBoolean } from '../native-call.js'
import {
  nativeCalled,
  nativeViolationOf,
  nativePassed,
  nativeHeldData,
} from '@nielspeter/eess/internal'

/**
 * eess-ts's baseline (bugs 0010, 0012, 0027, 0171; plans 0067, 0071): reading a baseline file,
 * telling a known violation from a new one, the baseline's own findings about itself, writing a
 * baseline and its delta. Each is the engine's (`eess_ts_native::called`, finding 5209: the
 * kernel's `baseline::dialect`); a `Baseline` holds the data the file gave, which a terminal hands
 * the engine as it is (`check({ baseline })`).
 */

/** The keys of a finding the baseline makes about itself, as eess-ts wrote them. */
const META_KEYS = [
  'rule',
  'element',
  'file',
  'line',
  'message',
  'because',
  'suggestion',
  'bypassFilters',
]

/** Identity-hash format version (see the kernel's `baseline::dialect::HASH_VERSION`). */
const HASH_VERSION = 5

/** One entry of a baseline file. */
export interface BaselineEntry {
  rule: string
  file: string
  line: number
  hash: string
  /** The accepted measurement of a metric finding (bug 0012). */
  measured?: number
  /** What that measurement counts (bug 0171). */
  measuredUnit?: string
  /** The subject's hash, for the description-change diagnosis (bug 0027). */
  subject?: string
}

/** The accepted measurement of a metric entry, and its unit. */
interface AcceptedMeasurement {
  value: number
  unit?: string
}

/** A baseline file. */
export interface BaselineFile {
  generatedAt: string
  hashVersion?: number
  root?: string
  count: number
  violations: BaselineEntry[]
}

/** A violation's identity hash, its paths read from `root`. */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function hashViolation(violation: ArchViolation, root?: string): string {
  return String(
    nativeTsCall('hashViolation', [violation, root === undefined ? null : hostText(root)]),
  )
}

export interface BaselineOptions {
  /** The repository root identities are read from; by default discovered from the baseline's folder. */
  readonly root?: string
}

/** A record of what the engine read, as data. */
function record(v: unknown): Record<string, unknown> {
  return typeof v === 'object' && v !== null ? Object.fromEntries(Object.entries(v)) : {}
}

/** Half of a surrogate pair alone (a pair is one code point to a `u` pattern). */
const LONE_SURROGATE = /\p{Surrogate}/u

/**
 * A text as the engine reads it: the string, or `{ units }`, its UTF-16 code units, where half of a
 * surrogate pair stands alone, which the request's JSON cannot carry to the engine (finding 5360).
 */
function hostText(text: string): string | { units: number[] } {
  if (!LONE_SURROGATE.test(text)) return text
  const units: number[] = []
  for (let i = 0; i < text.length; i++) units.push(text.charCodeAt(i))
  return { units }
}

/** A text as the engine hands it over, in the form {@link hostText} gives. */
function textOf(value: unknown): string {
  const units: unknown =
    typeof value === 'object' && value !== null ? Reflect.get(value, 'units') : undefined
  return Array.isArray(units)
    ? units.map((u) => String.fromCharCode(Number(u))).join('')
    : String(value)
}

/**
 * Load a baseline from a JSON file.
 *
 * @param baselinePath - Path to the baseline JSON file
 * @param options - See \{@link BaselineOptions\}
 * @returns A Baseline object for use with check(\{ baseline \})
 */
export function withBaseline(baselinePath: string, options?: BaselineOptions): Baseline {
  const given = nativePassed([baselinePath, options])
  if (options === undefined) options = {}
  return nativeCalled('withBaseline', '@nielspeter/eess-ts', given, () => {
    const read = record(
      nativeTsCall('withBaseline', [baselinePath, { root: options.root ?? null }]),
    )
    const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : [])
    const known = new Set(list(read['known']).map(String))
    const subjects = new Map(
      list(read['subjects']).map((pair): [string, string] => [
        String(list(pair)[0]),
        textOf(list(pair)[1]),
      ]),
    )
    const accepted = new Map(
      list(read['accepted']).map((a): [string, AcceptedMeasurement] => {
        const r = record(a)
        return [
          String(r['hash']),
          {
            value: Number(r['value']),
            unit: r['unit'] === null || r['unit'] === undefined ? undefined : textOf(r['unit']),
          },
        ]
      }),
    )
    const sourcePath = typeof read['sourcePath'] === 'string' ? read['sourcePath'] : undefined
    return new Baseline(
      known,
      textOf(read['root']),
      Number(read['hashVersion']),
      sourcePath,
      subjects,
      accepted,
    )
  })
}

/** The caller's own findings at the places the engine names. */
function findingsAt(violations: readonly ArchViolation[], places: unknown): ArchViolation[] {
  const at: unknown[] = Array.isArray(places) ? places : []
  return at.flatMap((i) => (typeof i === 'number' && violations[i] ? [violations[i]] : []))
}

/**
 * Generate a baseline file from a list of violations.
 *
 * A configuration finding (`bypassFilters`) is never baselined: it reports that a rule could not
 * judge, which is nothing to accept. The baseline is written for every other finding, then each
 * configuration finding is printed to stderr and returned in the delta's `refused` (bug 0638). Over
 * configuration findings alone it still replaces `outputPath`, with no entry.
 *
 * It returns where `@nielspeter/eess`'s own `generateBaseline` throws and `eess-ts baseline` exits 1,
 * so a script that must fail tests `refused` (bug 0917).
 *
 * Call this to create/update the baseline:
 * ```typescript
 * const violations = collectAllViolations(rules)
 * generateBaseline(violations, 'arch-baseline.json')
 * ```
 */
export function generateBaseline(
  violations: ArchViolation[],
  outputPath: string,
  options?: BaselineOptions,
): BaselineDelta {
  const given = nativePassed([violations, outputPath, options])
  if (options === undefined) options = {}
  return nativeCalled('generateBaseline', '@nielspeter/eess-ts', given, () => {
    const d = record(
      nativeTsCall('generateBaseline', [violations, outputPath, { root: options.root ?? null }]),
    )
    const refused = findingsAt(violations, d['refused'])
    const count = (v: unknown): number | undefined => (typeof v === 'number' ? v : undefined)
    return {
      before: count(d['before']),
      after: Number(d['after']),
      added: Number(d['added']),
      removed: Number(d['removed']),
      priorHashVersion: count(numberOf(d['priorHashVersion'])),
      priorUnreadable: d['priorUnreadable'] === true,
      ...(refused.length > 0 ? { refused } : {}),
    }
  })
}

/** What writing a baseline changed (plan 0071). */
export interface BaselineDelta {
  readonly before: number | undefined
  readonly after: number
  readonly added: number
  readonly removed: number
  readonly priorHashVersion?: number
  readonly priorUnreadable: boolean
  /** The configuration findings no baseline accepts, left out of the file; absent where there is none. */
  readonly refused?: readonly ArchViolation[]
}

/**
 * A number as the engine reads it: JSON's, or `"Infinity"` and `"-Infinity"`, which JSON has not (a
 * baseline's `hashVersion` or `measured` of `1e400`, finding 5341).
 */
function hostNumber(value: number | undefined): number | string | undefined {
  return value === undefined || Number.isFinite(value) ? value : String(value)
}

/** A number as the engine hands it over, in the form {@link hostNumber} gives. */
function numberOf(value: unknown): unknown {
  return value === 'Infinity' || value === '-Infinity' ? Number(value) : value
}

/**
 * A loaded baseline. Passed to check(\{ baseline \}) to filter known violations.
 */
export class Baseline {
  // eess-exclude eess/max-parameters: published constructor; an options object would break it
  constructor(
    private readonly knownHashes: Set<string>,
    private readonly root: string,
    private readonly hashVersion: number = HASH_VERSION,
    private readonly sourcePath?: string,
    /** Subject hash -> the rule description recorded against it (bug 0027). */
    private readonly knownSubjects: ReadonlyMap<string, string> = new Map(),
    /** Hash -> the measurement accepted for it, for metric findings (bug 0012). */
    private readonly acceptedMeasurements: ReadonlyMap<string, AcceptedMeasurement> = new Map(),
  ) {}

  /** This baseline as the data the engine reads (a terminal's request carries it too: `check({ baseline })`). */
  private data(): Record<string, unknown> {
    return {
      known: [...this.knownHashes],
      root: hostText(this.root),
      hashVersion: hostNumber(this.hashVersion),
      sourcePath: this.sourcePath ?? null,
      subjects: [...this.knownSubjects].map(([subject, rule]) => [subject, hostText(rule)]),
      accepted: [...this.acceptedMeasurements].map(([hash, m]) => ({
        hash,
        value: hostNumber(m.value),
        unit: m.unit === undefined ? null : hostText(m.unit),
      })),
    }
  }

  /** Whether the baseline holds an entry with this violation's identity. */
  hasEntry(violation: ArchViolation): boolean {
    return nativeTsBoolean('Baseline.hasEntry', [this.held(), violation])
  }

  /** Whether this violation is already accepted by the baseline (a metric: no worse than accepted). */
  isKnown(violation: ArchViolation): boolean {
    return nativeTsBoolean('Baseline.isKnown', [this.held(), violation])
  }

  /**
   * Filter out known violations, returning only new ones, behind what the baseline has to say about
   * itself (a stale unit, a changed description, a baseline that matched nothing).
   */
  filterNew(violations: ArchViolation[]): ArchViolation[] {
    const answer = record(nativeTsCall('Baseline.filterNew', [this.held(), violations]))
    const meta: unknown[] = Array.isArray(answer['meta']) ? answer['meta'] : []
    // The baseline's own findings, as eess-ts's constructor wrote them (its keys, in its order).
    const findings: ArchViolation[] = meta.map((m) =>
      nativeViolationOf({ ...record(m), message: textOf(record(m)['message']), keys: META_KEYS }),
    )
    return [...findings, ...findingsAt(violations, answer['kept'])]
  }

  /** Number of known violations in the baseline */
  /**
   * What the engine holds of this baseline (finding 5956, step 13): `data()` sent once, the first
   * time a call reads it, and named after (`{"$held": <id>}`).
   */
  private held(): Record<string, unknown> {
    return nativeHeldData(this, () => this.data())
  }

  get size(): number {
    return this.knownHashes.size
  }
}
