import { isExcludedByComment as isExcludedShared } from '@nielspeter/eess'
import { nativeCalled, nativeRecorded, nativePassed } from '@nielspeter/eess/internal'
import type { ExclusionComment, ExclusionWarning, ParseResult } from '@nielspeter/eess'
import { nativeTsCall } from '../native-call.js'

export type { ExclusionComment, ExclusionWarning, ParseResult }

/**
 * The `eess-exclude` directives of a TypeScript source file, read behind the TypeScript scanner's
 * mask so a directive in a string or a template is not read (ADR-012): the engine's reading
 * (`eess_ts_native::called`, finding 5209), the kernel's parser behind this dialect's mask.
 */
export function parseExclusionComments(sourceText: string, filePath: string): ParseResult {
  return nativeCalled(
    'parseExclusionComments',
    '@nielspeter/eess-ts',
    nativePassed([sourceText, filePath]),
    () => {
      const v: unknown = nativeTsCall('parseExclusionComments', [sourceText, filePath])
      const list = (k: string): unknown[] => {
        const f: unknown = typeof v === 'object' && v !== null ? Reflect.get(v, k) : undefined
        return Array.isArray(f) ? f : []
      }
      return {
        exclusions: list('exclusions').map(comment),
        warnings: list('warnings').map(warning),
      }
    },
  )
}

function field(o: unknown, k: string): unknown {
  return typeof o === 'object' && o !== null ? Reflect.get(o, k) : undefined
}

function comment(c: unknown): ExclusionComment {
  const endLine = field(c, 'endLine')
  return {
    ruleId: String(field(c, 'ruleId')),
    reason: String(field(c, 'reason')),
    file: String(field(c, 'file')),
    line: Number(field(c, 'line')),
    isBlock: field(c, 'isBlock') === true,
    ...(typeof endLine === 'number' ? { endLine } : {}),
  }
}

function warning(w: unknown): ExclusionWarning {
  return {
    message: String(field(w, 'message')),
    file: String(field(w, 'file')),
    line: Number(field(w, 'line')),
    kind: field(w, 'kind') === 'undocumented' ? 'undocumented' : 'malformed',
  }
}

export const isExcludedByComment = nativeRecorded(
  'isExcludedByComment',
  '@nielspeter/eess-ts',
  isExcludedShared,
)
