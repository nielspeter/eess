import path from 'node:path'
import type { ArchViolation } from './violation.js'
import { ArchRuleError } from './errors.js'
import { isRecord } from './type-guards.js'
import {
  called as nativeCalled,
  heldData,
  kernelCall,
  kernelKept,
  thrownOf,
  passed as nativePassed,
} from './native-seam.js'

/**
 * A single entry in the baseline file.
 *
 * Violations are identified by rule + file + content hash.
 * Line numbers are stored for human readability but NOT used for matching —
 * they drift as code moves. The content hash (of the violation message +
 * element name) provides stable identity.
 */
export interface BaselineEntry {
  /** Rule description (from the fluent chain) */
  rule: string
  /** Relative file path (relative to baseline file location) */
  file: string
  /** Line number at time of baseline (informational, not used for matching) */
  line: number
  /** Stable identity hash: sha256(rule + element + message) */
  hash: string
  /**
   * The measurement this entry accepted, for a metric finding
   * (`ArchViolation.measured`). Absent for every non-metric entry, so a
   * baseline with no metric findings is byte-identical to one without this
   * field at all.
   */
  measured?: number
  /**
   * What {@link measured} counts — `code-lines`, `methods`, `complexity`.
   *
   * Written since [bug 0171](../../../work/bugs/fixed/0171-a-metric-unit-change-silently-loosens-every-baselined-ratchet.md).
   * An accepted ceiling is a number IN A UNIT, and comparing across a change of
   * unit does not measure a regression — it moves the bar. Absent on entries
   * written before stamping, which {@link Baseline.isKnown} treats as "unknown
   * unit": comparable only for metrics whose meaning has never changed.
   *
   * No dialect on the kernel emits `measured` today; this is here so the hole
   * cannot open silently in the one that does, and so the two copies of this
   * file do not disagree about what a baseline entry means.
   */
  measuredUnit?: string
}

/** A measurement an entry accepted, and what that number counts (bug 0171). */
interface AcceptedMeasurement {
  value: number
  /** `undefined` on entries written before unit stamping. */
  unit?: string
}

/**
 * The baseline file structure.
 */
export interface BaselineFile {
  /** ISO timestamp when the baseline was generated */
  generatedAt: string
  /** Number of violations recorded */
  count: number
  /** The violations */
  violations: BaselineEntry[]
}

/**
 * Load a baseline from a JSON file: the native kernel reads it (finding 5209), and the `Baseline`
 * holds what it read.
 *
 * @param baselinePath - Path to the baseline JSON file
 * @returns A Baseline object for use with check(\{ baseline \})
 */
export function withBaseline(baselinePath: string): Baseline {
  return nativeCalled('withBaseline', '@nielspeter/eess', nativePassed([baselinePath]), () => {
    const read = kernelCall('withBaseline', [baselinePath])
    const failed = isRecord(read) ? read['error'] : undefined
    if (isRecord(failed)) throw thrownOf(failed)
    const held = isRecord(read) ? read : {}
    const known = Array.isArray(held['known']) ? held['known'].map(String) : []
    const accepted = new Map<string, AcceptedMeasurement>()
    for (const a of Array.isArray(held['accepted']) ? held['accepted'] : []) {
      const value = isRecord(a) ? numberOf(a['value']) : undefined
      if (!isRecord(a) || typeof a['hash'] !== 'string' || value === undefined) continue
      accepted.set(a['hash'], {
        value,
        unit: typeof a['unit'] === 'string' ? a['unit'] : undefined,
      })
    }
    const root = typeof held['root'] === 'string' ? held['root'] : undefined
    return new Baseline(new Set(known), path.dirname(path.resolve(baselinePath)), root, accepted)
  })
}

/** A number as the kernel hands it over: JSON's, or `"Infinity"` and `"-Infinity"`, which JSON has not. */
function numberOf(value: unknown): number | undefined {
  if (typeof value === 'number') return value
  return value === 'Infinity' || value === '-Infinity' ? Number(value) : undefined
}

/**
 * Generate a baseline file from a list of violations: the native kernel writes it (finding 5209).
 *
 * A configuration finding (`bypassFilters`) is never baselined: it reports that a rule's instrument
 * is broken. The baseline is written for every other finding, then each configuration finding is
 * printed to stderr and the call throws an `ArchRuleError` carrying them (bug 0595), as
 * `eess-ts baseline` prints them and exits 1. Over findings that are all configuration findings this
 * still overwrites `outputPath`, with `count: 0`: what it accepted before then reads as new, which
 * fails the next `check`, not passes it.
 *
 * @throws ArchRuleError when `violations` holds a configuration finding, after writing the file.
 *
 * Call this to create/update the baseline:
 * ```typescript
 * const violations = collectAllViolations(rules)
 * generateBaseline(violations, 'arch-baseline.json')
 * ```
 */
export function generateBaseline(violations: ArchViolation[], outputPath: string): void {
  return nativeCalled(
    'generateBaseline',
    '@nielspeter/eess',
    nativePassed([violations, outputPath]),
    () => {
      const said = kernelCall('generateBaseline', [violations, outputPath])
      if (isRecord(said)) {
        throw new ArchRuleError(kernelKept(violations, said['refused']), String(said['reason']))
      }
    },
  )
}

/**
 * A loaded baseline. Passed to check(\{ baseline \}) to filter known violations. What it holds is
 * what the native kernel read; the kernel answers each question of it (finding 5209).
 */
export class Baseline {
  constructor(
    private readonly knownHashes: Set<string>,
    private readonly baselineDir: string,
    /** Computed once at load time — must match `generateBaseline()`'s root for entries to line up. */
    private readonly root?: string,
    /** hash -> accepted measurement, for metric findings. */
    private readonly accepted: Map<string, AcceptedMeasurement> = new Map(),
  ) {}

  /**
   * Check if a violation is known (exists in the baseline). For a metric finding (`measured` set),
   * "known" is a ratchet: known only at or under the measurement that was accepted, in the same unit.
   */
  isKnown(violation: ArchViolation): boolean {
    return (
      kernelCall('Baseline.isKnown', [heldData(this, () => baselineHeld(this)), violation]) === true
    )
  }

  /**
   * Filter out known violations, returning only new ones. A `bypassFilters` configuration finding
   * is never treated as known.
   */
  filterNew(violations: ArchViolation[]): ArchViolation[] {
    return kernelKept(
      violations,
      kernelCall('Baseline.filterNew', [heldData(this, () => baselineHeld(this)), violations]),
    )
  }

  /** Number of known violations in the baseline */
  get size(): number {
    return this.knownHashes.size
  }
}

/** What a `Baseline` holds, as the native kernel reads it back (its own state, read by name). */
export function baselineHeld(b: Baseline): Record<string, unknown> {
  return {
    known: [...b['knownHashes']],
    root: b['root'] ?? null,
    accepted: [...b['accepted']].map(([hash, m]) => ({
      hash,
      value: Number.isFinite(m.value) ? m.value : String(m.value),
      unit: m.unit,
    })),
  }
}
