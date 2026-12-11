// eess-exclude-start eess/no-dead-modules: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only importer it can see
// eess-exclude-end
import type { ArchViolation } from '@nielspeter/eess'
import { nativeThrownData, nativeViolationOf } from '@nielspeter/eess/internal'
import { nativeTsCall } from '../native-call.js'

/**
 * The findings eess-ts's command line makes about a rule file rather than about the code: a rule
 * file that could not be evaluated, one that misconfigured a builder, one whose terminal stopped
 * it at import, one whose own printing escaped the run's filters, one that contributed no rules,
 * and a location-less finding attributed to the file it came from
 * ([ts-archunit Bug 0026](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0026-a-location-less-finding-does-not-say-which-rule-file-it-came-from.md)).
 *
 * They are the engine's (finding 5988, `eess-ts-native`'s `rule_file_findings.rs`): each command's
 * end makes them itself from what the rule file threw (`nativeRuleFiles`). These three exports ask
 * the engine the same, for eess's own tests of the findings' text.
 */

/** The engine's findings, as eess's own objects. */
function findingsOf(answer: unknown): ArchViolation[] {
  return (Array.isArray(answer) ? answer : []).map((v: unknown) =>
    nativeViolationOf(
      typeof v === 'object' && v !== null ? Object.fromEntries(Object.entries(v)) : {},
    ),
  )
}

/**
 * Attribute findings that have no source location of their own to the rule file they came from,
 * at line 1 (`::error file=x,line=0` is not a valid GitHub annotation).
 */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function attributeToRuleFile(
  violations: readonly ArchViolation[],
  file: string,
): ArchViolation[] {
  return findingsOf(nativeTsCall('attributeToRuleFile', [violations, file]))
}

/** The configuration finding for a rule file that could not be evaluated. */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function ruleFileFailure(file: string, error: unknown, ruleFiles: number): ArchViolation {
  const thrown = nativeThrownData(error, (list) => list)
  const [finding] = findingsOf(nativeTsCall('ruleFileFailure', [file, thrown, ruleFiles]))
  if (finding === undefined) throw new TypeError('the engine answered no rule-file finding')
  return finding
}

/** A rule error's own findings, else one configuration finding naming the file (or the builder). */
// eess-exclude eess/no-unused-exports: consumed by the test suite; the build tsconfig this gate reads excludes tests, so `src` is the only usage it can see
export function failureOrViolations(
  file: string,
  error: unknown,
  ruleFiles: number,
): ArchViolation[] {
  const thrown = nativeThrownData(error, (list) => list)
  return findingsOf(nativeTsCall('failureOrViolations', [file, thrown, ruleFiles]))
}
