export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import type { ClassDeclaration, SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'

/**
 * No eval() calls in any code a class runs — `eval(…)`, through a global object
 * (`globalThis`, `window`, `self`, `global`), a string-keyed bracket, or the indirect
 * `(0, eval)(…)`. An `eval` bound to a local name first is not seen (bug 0305).
 *
 * @example
 * classes(p).should().satisfy(noEval()).check()
 */
export function noEval(): Condition<ClassDeclaration> {
  return recordedCondition('noEval', '@nielspeter/eess-ts', [])
}

/**
 * No Function constructor (equivalent to eval) — called with or without `new`, and
 * through a global object.
 *
 * @example
 * classes(p).should().satisfy(noFunctionConstructor()).check()
 */
export function noFunctionConstructor(): Condition<ClassDeclaration> {
  return recordedCondition('noFunctionConstructor', '@nielspeter/eess-ts', [])
}

/**
 * No process.env read in any code a class runs, as `notContain()` on the class
 * builder defines it, spelled `process.env`, `process['env']`, or through a
 * global object. An `env` destructured from `process` or imported from `node:process` is
 * not seen (bug 0305); `import.meta.env` is not Node's environment and is not reported.
 *
 * Use dependency injection for configuration instead.
 *
 * @example
 * classes(p).that().resideInFolder('** /domain/** ')
 *   .should().satisfy(noProcessEnv())
 *   .because('use Config injection instead')
 *   .check()
 */
export function noProcessEnv(): Condition<ClassDeclaration> {
  return recordedCondition('noProcessEnv', '@nielspeter/eess-ts', [])
}

/**
 * No console.log calls in any code a class runs — including `console['log']` and through a
 * global object.
 *
 * Use a logger abstraction instead.
 *
 * @example
 * classes(p).that().resideInFolder('** /src/** ')
 *   .should().satisfy(noConsoleLog())
 *   .check()
 */
export function noConsoleLog(): Condition<ClassDeclaration> {
  return recordedCondition('noConsoleLog', '@nielspeter/eess-ts', [])
}

/**
 * No direct console access (any method: log, warn, error, debug, info), including
 * bracketed and global-object spellings.
 * Stricter than noConsoleLog — catches all console methods.
 */
export function noConsole(): Condition<ClassDeclaration> {
  return recordedCondition('noConsole', '@nielspeter/eess-ts', [])
}

/**
 * No JSON.parse calls — centralize deserialization.
 */
export function noJsonParse(): Condition<ClassDeclaration> {
  return recordedCondition('noJsonParse', '@nielspeter/eess-ts', [])
}

// ─── Function variants ────────────────────────────────────────────

export function functionNoEval(): Condition<ArchFunction> {
  return recordedCondition('functionNoEval', '@nielspeter/eess-ts', [])
}

export function functionNoFunctionConstructor(): Condition<ArchFunction> {
  return recordedCondition('functionNoFunctionConstructor', '@nielspeter/eess-ts', [])
}

export function functionNoProcessEnv(): Condition<ArchFunction> {
  return recordedCondition('functionNoProcessEnv', '@nielspeter/eess-ts', [])
}

export function functionNoConsoleLog(): Condition<ArchFunction> {
  return recordedCondition('functionNoConsoleLog', '@nielspeter/eess-ts', [])
}

export function functionNoConsole(): Condition<ArchFunction> {
  return recordedCondition('functionNoConsole', '@nielspeter/eess-ts', [])
}

export function functionNoJsonParse(): Condition<ArchFunction> {
  return recordedCondition('functionNoJsonParse', '@nielspeter/eess-ts', [])
}

// ─── Module variants ──────────────────────────────────────────────

export function moduleNoEval(): Condition<SourceFile> {
  return recordedCondition('moduleNoEval', '@nielspeter/eess-ts', [])
}

/**
 * No Function constructor anywhere in a file — the module counterpart of
 * {@link noFunctionConstructor}, added for bug 0333 so the `recommended` floor can read a rule over
 * the broadest subject it has a variant for.
 */
export function moduleNoFunctionConstructor(): Condition<SourceFile> {
  return recordedCondition('moduleNoFunctionConstructor', '@nielspeter/eess-ts', [])
}

export function moduleNoProcessEnv(): Condition<SourceFile> {
  return recordedCondition('moduleNoProcessEnv', '@nielspeter/eess-ts', [])
}

export function moduleNoConsoleLog(): Condition<SourceFile> {
  return recordedCondition('moduleNoConsoleLog', '@nielspeter/eess-ts', [])
}
