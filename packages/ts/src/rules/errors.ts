export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import type { ClassDeclaration, SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * No throwing generic Error — use typed domain errors instead.
 *
 * @example
 * classes(p).that().extend('BaseService')
 *   .should().satisfy(noGenericErrors())
 *   .because('use DomainError, NotFoundError, etc.')
 *   .check()
 */
export function noGenericErrors(): Condition<ClassDeclaration> {
  return recordedCondition('noGenericErrors', '@nielspeter/eess-ts', [])
}

/**
 * No throwing TypeError — usually indicates a programming error, not a domain error.
 */
export function noTypeErrors(): Condition<ClassDeclaration> {
  return recordedCondition('noTypeErrors', '@nielspeter/eess-ts', [])
}

// ─── Function variants ────────────────────────────────────────────

export function functionNoGenericErrors(): Condition<ArchFunction> {
  return recordedCondition('functionNoGenericErrors', '@nielspeter/eess-ts', [])
}

export function functionNoTypeErrors(): Condition<ArchFunction> {
  return recordedCondition('functionNoTypeErrors', '@nielspeter/eess-ts', [])
}

// ─── Module variants ─────────────────────────────────────────────

/**
 * No throwing generic Error anywhere the FILE runs code — bug 0337.
 *
 * The third spelling of one rule, and the broadest: `noGenericErrors` reads a
 * class, `functionNoGenericErrors` a function, this one the whole module. Each is
 * the same `notContain(newExpr('Error'))` over a different subject, so there is no
 * second derivation of what a generic error is.
 *
 * It exists because `agentGuardrails` built `no-generic-errors` over `functions()`
 * while its own imperative says "Do NOT throw new Error()" — not "…in a
 * function". Measured before this: a `throw new Error()` at top level and one in a
 * class's static block were both reported as nothing.
 *
 * A rule reads exactly ONE of these three (bug 0333): the subject kinds nest, so
 * running two for one rule id reports the same throw twice.
 */
export function moduleNoGenericErrors(): Condition<SourceFile> {
  return recordedCondition('moduleNoGenericErrors', '@nielspeter/eess-ts', [])
}

// ─── Silent catch detection ──────────────────────────────────────

/**
 * Catch blocks anywhere a class runs code must reference the caught error variable: member
 * bodies, parameter defaults, property initializers (an arrow-function event handler included),
 * static blocks, decorators, computed names and `extends` (bug 0306). It forbids something, so
 * it reads all of it, as `notContain()` on the class builder does.
 *
 * Detects catch blocks that silently discard errors — no logging,
 * no rethrowing, no passing to another function. A common source of
 * hidden production bugs.
 */
export function noSilentCatch(): Condition<ClassDeclaration> {
  return recordedCondition('noSilentCatch', '@nielspeter/eess-ts', [])
}

export function functionNoSilentCatch(): Condition<ArchFunction> {
  return recordedCondition('functionNoSilentCatch', '@nielspeter/eess-ts', [])
}

export function moduleNoSilentCatch(): Condition<SourceFile> {
  return recordedCondition('moduleNoSilentCatch', '@nielspeter/eess-ts', [])
}
