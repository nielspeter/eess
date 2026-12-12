import { called as nativeCalled, kernelFormatted, passed as nativePassed } from './native-seam.js'
import type { ArchViolation } from './violation.js'

/**
 * Format violations as GitHub Actions annotation commands.
 *
 * Each violation becomes an `::error` or `::warning` command that GitHub
 * renders as an inline annotation on the PR diff.
 *
 * File paths are converted to relative (GitHub needs relative paths from repo root).
 *
 * @param violations - The violations to format
 * @param severity - 'error' for ::error, 'warning' for ::warning
 *
 * @example
 * // In a GitHub Actions workflow step:
 * // - run: npm run test 2>&1 | tee test-output.txt
 * // Or directly from the test file:
 * console.log(formatViolationsGitHub(violations))
 */
export function formatViolationsGitHub(
  violations: ArchViolation[],
  severity?: 'error' | 'warning',
): string {
  const given = nativePassed([violations, severity])
  if (severity === undefined) severity = 'error'
  return nativeCalled('formatViolationsGitHub', '@nielspeter/eess', given, () => {
    return kernelFormatted('formatViolationsGitHub', violations, [severity])
  })
}
