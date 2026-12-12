import { refusedAsJavaScriptRefuses } from '../string-pattern.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { recordedPredicate } from '../core/recorded.js'
import type { Predicate } from '@nielspeter/eess'
import type { ArchCall } from '../models/arch-call.js'

/**
 * Matches calls on an object with the given name.
 *
 * For `app.get(...)`, onObject('app') matches.
 * For `router.route.get(...)`, onObject('router.route') matches.
 *
 * @param _name - Exact object name (after optional-chaining normalization)
 
 */
export function onObject(_name: string): Predicate<ArchCall> {
  return recordedPredicate('onObject', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Matches calls whose method name matches the given pattern.
 *
 * For `app.get(...)`, withMethod('get') matches.
 * For `app.get(...)`, withMethod(/^(get|post)$/) matches.
 * For `handleError(...)` (bare call), withMethod('handleError') matches.
 *
 * @param _nameOrRegex - Exact method name or regex pattern
 
 */
export function withMethod(_nameOrRegex: string | RegExp): Predicate<ArchCall> {
  return recordedPredicate('withMethod', '@nielspeter/eess-ts', nativePassed([_nameOrRegex]))
}

/**
 * Matches calls where the argument at the given index matches a pattern.
 *
 * The pattern is matched against the argument's getText() output.
 * Use for flexible argument matching (e.g., variable references, expressions).
 *
 * @param _index - Zero-based argument position
 * 
 * @param _pattern - Regex or exact string to match against argument text
 
 */
export function withArgMatching(_index: number, _pattern: string | RegExp): Predicate<ArchCall> {
  refusedAsJavaScriptRefuses(_pattern)
  return recordedPredicate(
    'withArgMatching',
    '@nielspeter/eess-ts',
    nativePassed([_index, _pattern]),
  )
}

/**
 * Matches calls where the argument at the given index is a string literal
 * matching the given glob pattern.
 *
 * Only matches when the argument is an actual string literal (quoted).
 * The glob is matched against the string content (without quotes).
 *
 * @param _index - Zero-based argument position
 *
 * @param _glob - Glob pattern matched against the string literal value
 *
 *
 *
 * @example
 * // Match: router.get('/api/users', handler)
 * // Match: router.get('/api/users/:id', handler)
 * // No match: router.get(pathVariable, handler)
 * withStringArg(0, '/api/users/**')
 */
export function withStringArg(_index: number, _glob: string): Predicate<ArchCall> {
  return recordedPredicate('withStringArg', '@nielspeter/eess-ts', nativePassed([_index, _glob]))
}
