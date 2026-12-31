export * from '../native-glue.js'
import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { SourceFile } from 'ts-morph'
import type { Condition } from '@nielspeter/eess'
import type { ArchFunction } from '../models/arch-function.js'
import { STUB_PATTERNS } from '../helpers/matchers.js'

/**
 * Module must be imported by at least one other module.
 * Detects dead/orphaned files that nobody references.
 *
 * Exclude the entry points the project has via .excluding(): an entry that matches nothing is an error.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('src/**')
 *   .should().satisfy(noDeadModules())
 *   .excluding('main.ts')
 *   .check()
 */
export function noDeadModules(): Condition<SourceFile> {
  return recordedCondition('noDeadModules', '@nielspeter/eess-ts', [])
}

/**
 * Every exported symbol must be referenced by at least one other file.
 * Detects exports that bloat the public API without consumers.
 *
 * @example
 * modules(p)
 *   .that().resideInFolder('src/**')
 *   .should().satisfy(noUnusedExports())
 *   .check()
 */
export function noUnusedExports(): Condition<SourceFile> {
  return recordedCondition('noUnusedExports', '@nielspeter/eess-ts', [])
}

/**
 * No stub or deferred-work comments in a function's body OR its own leading docstring.
 * Catches common markers (see STUB_PATTERNS) and phrases like
 * "not implemented" or "coming soon".
 *
 * Pass a custom pattern to override the defaults.
 *
 * @example
 * functions(p)
 *   .that().resideInFolder('src/**')
 *   .should().satisfy(noStubComments())
 *   .check()
 */
// The default is the shipped pattern itself, so a call that passes it reads as one that leaves it out.
export function noStubComments(_pattern: RegExp = STUB_PATTERNS): Condition<ArchFunction> {
  const given = nativePassed([_pattern === STUB_PATTERNS ? undefined : _pattern])
  return recordedCondition('noStubComments', '@nielspeter/eess-ts', given)
}

/**
 * Functions must not have empty bodies.
 * An empty function compiles and passes type checks but does nothing. An empty constructor whose every
 * parameter is a parameter property, or a private or protected one that takes nothing, does something,
 * and is not reported (bug 0315).
 *
 * @example
 * functions(p)
 *   .that().resideInFolder('src/**')
 *   .should().satisfy(noEmptyBodies())
 *   .check()
 */
export function noEmptyBodies(): Condition<ArchFunction> {
  return recordedCondition('noEmptyBodies', '@nielspeter/eess-ts', [])
}
