import { refusedAsJavaScriptRefuses } from '../string-pattern.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { recordedPredicate } from '../core/recorded.js'
import { ArchConfigError } from '@nielspeter/eess'
import type { Predicate } from '@nielspeter/eess'
import { type ArchFunction, type FunctionKind } from '../models/arch-function.js'
import type { TypeMatcher } from '../helpers/type-matchers.js'

// --- Visibility predicates (plan 0032) ---

/**
 * Matches functions/methods with public visibility.
 *
 * - Class members: matches explicitly `public` or no access modifier (implicitly public).
 * - Standalone functions / arrow functions: always match (module-level, no visibility concept).
 */
export function arePublic(): Predicate<ArchFunction> {
  return recordedPredicate('arePublic', '@nielspeter/eess-ts', [])
}

/**
 * Matches class members with `protected` visibility.
 *
 * Standalone functions and arrow functions never match (they have no visibility modifier).
 */
export function areProtected(): Predicate<ArchFunction> {
  return recordedPredicate('areProtected', '@nielspeter/eess-ts', [])
}

/**
 * Matches class members with `private` visibility.
 *
 * Standalone functions and arrow functions never match (they have no visibility modifier).
 */
export function arePrivate(): Predicate<ArchFunction> {
  return recordedPredicate('arePrivate', '@nielspeter/eess-ts', [])
}

// --- Kind predicates (bug 0315) ---

/**
 * Matches functions of any of the given kinds: `'function'`, `'method'`, `'constructor'`,
 * `'getter'`, `'setter'` or `'property'` (see {@link FunctionKind}).
 */
export function areOfKind(..._kinds: FunctionKind[]): Predicate<ArchFunction> {
  namedKinds('areOfKind', _kinds)
  return recordedPredicate('areOfKind', '@nielspeter/eess-ts', _kinds)
}

/**
 * Matches functions of none of the given kinds. Since bug 0315 `functions()` collects a class's
 * constructor and accessors beside its methods; a rule that requires something they cannot give —
 * `beAsync()`, `contain(call(...))` — keeps to the functions that can with
 * `areNotOfKind('constructor', 'getter', 'setter')`.
 */
export function areNotOfKind(..._kinds: FunctionKind[]): Predicate<ArchFunction> {
  namedKinds('areNotOfKind', _kinds)
  return recordedPredicate('areNotOfKind', '@nielspeter/eess-ts', _kinds)
}

// --- Async predicates ---

/**
 * Matches async functions (declared with the `async` keyword).
 */
export function areAsync(): Predicate<ArchFunction> {
  return recordedPredicate('areAsync', '@nielspeter/eess-ts', [])
}

/**
 * Matches functions that are NOT async.
 */
export function areNotAsync(): Predicate<ArchFunction> {
  return recordedPredicate('areNotAsync', '@nielspeter/eess-ts', [])
}

/**
 * Matches functions with exactly `n` parameters.
 */
export function haveParameterCount(_n: number): Predicate<ArchFunction> {
  return recordedPredicate('haveParameterCount', '@nielspeter/eess-ts', nativePassed([_n]))
}

/**
 * Matches functions with more than `n` parameters.
 */
export function haveParameterCountGreaterThan(_n: number): Predicate<ArchFunction> {
  return recordedPredicate(
    'haveParameterCountGreaterThan',
    '@nielspeter/eess-ts',
    nativePassed([_n]),
  )
}

/**
 * Matches functions with fewer than `n` parameters.
 */
export function haveParameterCountLessThan(_n: number): Predicate<ArchFunction> {
  return recordedPredicate('haveParameterCountLessThan', '@nielspeter/eess-ts', nativePassed([_n]))
}

/**
 * Matches functions that have a parameter with the given name.
 */
export function haveParameterNamed(_name: string): Predicate<ArchFunction> {
  return recordedPredicate('haveParameterNamed', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Matches functions whose return type text matches the given pattern.
 *
 * The pattern is matched against the type checker's text representation
 * of the return type (e.g. "Promise<number>", "string", "void").
 *
 * @param _pattern - RegExp or string (converted to RegExp)
 
 */
export function haveReturnType(_pattern: RegExp | string): Predicate<ArchFunction> {
  refusedAsJavaScriptRefuses(_pattern)
  return recordedPredicate('haveReturnType', '@nielspeter/eess-ts', nativePassed([_pattern]))
}

/**
 * Matches functions that have at least one rest parameter (...args).
 */
export function haveRestParameter(): Predicate<ArchFunction> {
  return recordedPredicate('haveRestParameter', '@nielspeter/eess-ts', [])
}

/**
 * Matches functions that have at least one optional or default-valued parameter.
 *
 * Includes both `x?: string` (optional) and `x = 10` (default value).
 */
export function haveOptionalParameter(): Predicate<ArchFunction> {
  return recordedPredicate('haveOptionalParameter', '@nielspeter/eess-ts', [])
}

/**
 * Matches functions that have a parameter at the given index
 * whose type matches the given TypeMatcher.
 *
 * Note: For rest parameters (...args: string[]), the type is string[] not string.
 * Use arrayOf(isString()) or exactly('string[]') to match rest param types.
 * For optional parameters (x?: string), TypeMatcher strips undefined automatically.
 * Out-of-bounds or negative indices return false.
 */
export function haveParameterOfType(
  _index: number,
  _matcher: TypeMatcher,
): Predicate<ArchFunction> {
  return recordedPredicate(
    'haveParameterOfType',
    '@nielspeter/eess-ts',
    nativePassed([_index, _matcher]),
  )
}

/**
 * Matches functions that have a parameter whose name matches the given regex.
 * Unlike haveParameterNamed (exact match), this accepts a regex.
 */
export function haveParameterNameMatching(_pattern: RegExp): Predicate<ArchFunction> {
  return recordedPredicate(
    'haveParameterNameMatching',
    '@nielspeter/eess-ts',
    nativePassed([_pattern]),
  )
}

/** Every function kind, in eess-ts's order (`FunctionKind`). */
const KNOWN_KINDS: ReadonlySet<string> = new Set([
  'function',
  'method',
  'constructor',
  'getter',
  'setter',
  'property',
] satisfies FunctionKind[])

/**
 * The kinds a kind predicate names, checked when it is called as eess-ts checks them (finding 5205):
 * naming none is refused, and so is a string that is not a kind (a rule file loaded unchecked).
 */
function namedKinds(predicate: string, kinds: readonly string[]): void {
  if (kinds.length === 0)
    throw new ArchConfigError(
      predicate,
      'name at least one kind, e.g. constructor, getter or setter',
    )
  for (const kind of kinds) {
    if (!KNOWN_KINDS.has(kind))
      throw new ArchConfigError(
        predicate,
        `'${kind}' is not a function kind; the kinds are ${[...KNOWN_KINDS].join(', ')}`,
      )
  }
}
