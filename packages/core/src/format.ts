import { called as nativeCalled, kernelFormatted, passed as nativePassed } from './native-seam.js'
import type { ArchViolation } from './violation.js'

/**
 * Format options for violation output.
 */
export interface FormatOptions {
  /** Working directory for relative path display. Default: process.cwd() */
  cwd?: string
  /** Whether to include code frames in output. Default: true */
  codeFrames?: boolean
}

/**
 * Format violations into a rich, readable terminal string.
 *
 * Groups violations by rule, shows a counter ("Architecture Violation [1 of 3]"),
 * displays code frames and suggestions, and uses ANSI colors for emphasis.
 */
export function formatViolations(
  violations: ArchViolation[],
  reason?: string,
  options?: FormatOptions,
): string {
  return nativeCalled(
    'formatViolations',
    '@nielspeter/eess',
    nativePassed([violations, reason, options]),
    () => {
      // The native kernel's formatter (finding 5201): colour as the run writes it.
      return kernelFormatted('formatViolations', violations, [reason ?? null, options ?? null])
    },
  )
}

/**
 * Format violations into a plain-text string (no ANSI codes).
 *
 * Public export, for callers that aggregate violations themselves and need
 * output free of ANSI codes — serialized, logged to a file, or embedded in
 * another tool's report. `ArchRuleError.message` is a one-line summary and does
 * not use this; the run's detail is written by `writeReport`.
 */
export function formatViolationsPlain(violations: ArchViolation[], reason?: string): string {
  return nativeCalled(
    'formatViolationsPlain',
    '@nielspeter/eess',
    nativePassed([violations, reason]),
    () => {
      return kernelFormatted('formatViolationsPlain', violations, [reason ?? null])
    },
  )
}
