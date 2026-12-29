import { called as nativeCalled, kernelCall, passed as nativePassed } from './native-seam.js'
import { isRecord } from './type-guards.js'
import type { ArchViolation } from './violation.js'

/**
 * Exclusion comment parsed from source code.
 */
export interface ExclusionComment {
  /** Rule ID being excluded */
  ruleId: string
  /** Required reason for the exclusion */
  reason: string
  /** File path where the comment was found */
  file: string
  /** Line number of the comment */
  line: number
  /** Whether this is a block exclusion (start/end) */
  isBlock: boolean
  /** End line for block exclusions */
  endLine?: number
}

/**
 * Validation warning for exclusion comments.
 */
export interface ExclusionWarning {
  /** Warning message */
  message: string
  /** File path */
  file: string
  /** Line number */
  line: number
  /**
   * What kind of fault this is, so a caller can act on it differently.
   *
   * `'undocumented'` — the directive is well-formed but states no reason. It is
   * refused (see the reason-free branches below), and a caller may additionally
   * promote this to a finding so the author is told what to fix rather than
   * shown the unrelated violation their waiver was covering. `eess-ts` does.
   *
   * `'malformed'` — the directive is broken syntax. Also refused, and the
   * original violation is already firing, so a stderr line is the right weight.
   *
   * Added when the two parsers were unified (ADR-012): only `eess-ts`'s copy had
   * it, and its `execute-rule` branches on it. Merging without it would have
   * silently downgraded bug 0039's gate to a stderr line.
   */
  kind: 'undocumented' | 'malformed'
}

/**
 * Result of parsing exclusion comments from a source file.
 */
export interface ParseResult {
  /** Successfully parsed exclusion comments */
  exclusions: ExclusionComment[]
  /** Warnings about malformed comments */
  warnings: ExclusionWarning[]
}

// Single-line: // eess-exclude <rule-id>[, <rule-id>]: <reason>
// Single-line without reason: // eess-exclude <rule-id>
// The directive must OPEN its comment (bug 0154). Masking alone took this file's
// own false-positive count from 12 to 7; the rest were genuine line comments that
// merely DESCRIBE the grammar — like the line above this one. No lexical rule can
// separate those, but anchoring to the start of the comment body separates all of
// them from every real directive, including the trailing `code // eess-exclude …`
// form.
//
// Rejected alternative: validating the rule-id's shape. It rejects `<rule-id>`
// and still accepts `// see eess-exclude a/b: why`, and it couples this parser to
// an id grammar nothing else enforces.

// Block start: // eess-exclude-start <rule-id>[, <rule-id>]: <reason>
// The trailing group is OPTIONAL. A bare `// eess-exclude-start` (no ids, no
// reason) used to match nothing at all — so it pushed no frame, said nothing,
// and the next `-end` closed the ENCLOSING block. Same two symptoms as the
// reason-free case, through a shape the reason-free fix did not reach: it is a
// bracket the reader can see, so it must consume the `-end` written for it.

// Block end: // eess-exclude-end

// In braces — the same three as `{/* … */}` in a file that may hold JSX, whose one
// comment between two tags it is (bug 1171). It covers the line after its braces
// close. No other block comment is a directive.

// HTML-comment forms — the same directives for text dialects whose sources
// aren't `//`-commented (markdown corpora, and any future text dialect).
// <!-- eess-exclude <rule-id>[, <rule-id>]: <reason> -->

/**
 * Scan a source file for eess-exclude comments.
 *
 * Supported formats:
 *   // eess-exclude <rule-id>: <reason>
 *   // eess-exclude-start <rule-id>: <reason>
 *   // eess-exclude-end
 *   // eess-exclude <rule-a>, <rule-b>: <reason>
 *   {/* eess-exclude <rule-id>: <reason> *\/}      (between two JSX tags; -start and -end too)
 *   <!-- eess-exclude <rule-id>: <reason> -->      (markdown / text dialects)
 *   <!-- eess-exclude-start <rule-id>: <reason> --> / <!-- eess-exclude-end -->
 */
/**
 * Blanks the spans of a file that are NOT comments, length- and line-preserving
 * so every reported position still points at the original.
 *
 * A dialect that knows its language supplies one; `eess-ts` passes a
 * ts-morph-backed masker. See ADR-012.
 */
/** The native kernel's `ParseResult`, read field by field (ADR-005: no cast). */
function parseResultOf(v: unknown): ParseResult {
  const list = (x: unknown): unknown[] => (Array.isArray(x) ? x : [])
  const exclusions = list(isRecord(v) ? v['exclusions'] : undefined).flatMap(
    (c): ExclusionComment[] => {
      if (!isRecord(c)) return []
      const { ruleId, reason, file, line, isBlock, endLine } = c
      if (
        typeof ruleId !== 'string' ||
        typeof reason !== 'string' ||
        typeof file !== 'string' ||
        typeof line !== 'number'
      )
        return []
      return [
        {
          ruleId,
          reason,
          file,
          line,
          isBlock: isBlock === true,
          ...(typeof endLine === 'number' ? { endLine } : {}),
        },
      ]
    },
  )
  const warnings = list(isRecord(v) ? v['warnings'] : undefined).flatMap(
    (w): ExclusionWarning[] => {
      if (!isRecord(w)) return []
      const { message, file, line, kind } = w
      if (typeof message !== 'string' || typeof file !== 'string' || typeof line !== 'number')
        return []
      return [{ message, file, line, kind: kind === 'undocumented' ? 'undocumented' : 'malformed' }]
    },
  )
  return { exclusions, warnings }
}

export type MaskNonComment = (sourceText: string, filePath: string) => string

export interface ParseExclusionOptions {
  /**
   * A dialect's own masker, applied BEFORE the kernel's default.
   *
   * Composition, not replacement (ADR-012 clause 3). An injected masker can only
   * blank MORE than the default, never less, so the worst a bad one can do is
   * hide a directive (loud) rather than expose one written inside a string
   * literal (silent, and bug 0154).
   */
  mask?: MaskNonComment
}

export function parseExclusionComments(
  sourceText: string,
  filePath: string,
  options?: ParseExclusionOptions,
): ParseResult {
  return nativeCalled(
    'parseExclusionComments',
    '@nielspeter/eess',
    nativePassed([sourceText, filePath, options]),
    () => {
      // The native kernel's reader (finding 5201); a mask the caller wrote is called back on it.
      const mask = options?.mask
      const said = kernelCall(
        'parseExclusionComments',
        [sourceText, filePath, mask === undefined ? null : { mask: true }],
        (call) => ({
          value: mask === undefined ? null : mask(String(call['text']), String(call['file'])),
        }),
      )
      return parseResultOf(said)
    },
  )
}

export function isExcludedByComment(
  violation: ArchViolation,
  comments: ExclusionComment[],
): boolean {
  return nativeCalled(
    'isExcludedByComment',
    '@nielspeter/eess',
    nativePassed([violation, comments]),
    () => {
      return kernelCall('isExcludedByComment', [violation, comments]) === true
    },
  )
}
