import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { ArchConfigError } from '@nielspeter/eess'
import {
  type InterfaceDeclaration,
  type TypeAliasDeclaration,
  type ClassDeclaration,
} from 'ts-morph'
import type { Condition } from '@nielspeter/eess'

// Inline the union to avoid conditions → predicates import cycle
// (same pattern as type-level.ts)
export type PropertyBearingNode = InterfaceDeclaration | TypeAliasDeclaration | ClassDeclaration

/**
 * Assert that all named properties exist on the element.
 * Every name must be present — violation per missing name.
 *
 * @param _names At least one property name required. Throws if called with zero arguments.
 *
 *
 *
 * @example
 * types(p).that().haveNameMatching(/Config$/)
 *   .should().havePropertyNamed('version', 'name')
 *   .check()
 */
export function havePropertyNamed(..._names: string[]): Condition<PropertyBearingNode> {
  if (_names.length === 0)
    throw new ArchConfigError(
      'havePropertyNamed',
      'havePropertyNamed() requires at least one property name',
    )
  return recordedCondition('conditionHavePropertyNamed', '@nielspeter/eess-ts', _names)
}

/**
 * Assert that none of the named properties exist on the element.
 * Violation per element per forbidden name found.
 *
 * @param _names At least one property name required. Throws if called with zero arguments.
 *
 *
 *
 * @example
 * types(p).that().resideInFolder('src/api')
 *   .should().notHavePropertyNamed('offset', 'pageSize', 'page', 'size')
 *   .because('use skip/limit for pagination')
 *   .check()
 */
export function notHavePropertyNamed(..._names: string[]): Condition<PropertyBearingNode> {
  if (_names.length === 0)
    throw new ArchConfigError(
      'notHavePropertyNamed',
      'notHavePropertyNamed() requires at least one property name',
    )
  return recordedCondition('conditionNotHavePropertyNamed', '@nielspeter/eess-ts', _names)
}

/**
 * Assert at least one property name matches the regex.
 * Semantics: EXISTS — violation if *no* property name matches.
 *
 * Note: this checks for existence of at least one match, unlike
 * `havePropertyNamed(...names)` which requires ALL names to exist.
 *
 * @example
 * types(p).that().haveNameMatching(/Entity$/)
 *   .should().havePropertyMatching(/^id$/)
 *   .check()
 */
export function havePropertyMatching(_pattern: RegExp): Condition<PropertyBearingNode> {
  return recordedCondition(
    'conditionHavePropertyMatching',
    '@nielspeter/eess-ts',
    nativePassed([_pattern]),
  )
}

/**
 * Assert no property name matches the regex.
 * Violation per matching property found.
 *
 * @example
 * types(p).should().notHavePropertyMatching(/^(data|info|stuff|item)$/).check()
 */
export function notHavePropertyMatching(_pattern: RegExp): Condition<PropertyBearingNode> {
  return recordedCondition(
    'conditionNotHavePropertyMatching',
    '@nielspeter/eess-ts',
    nativePassed([_pattern]),
  )
}

/**
 * Assert all properties are readonly.
 *
 * Checks direct declarations for explicit `readonly` keyword, and
 * falls back to TypeScript compiler's CheckFlags for mapped types
 * like Readonly<T>.
 *
 * @example
 * types(p).that().resideInFolder('src/state')
 *   .should().haveOnlyReadonlyProperties()
 *   .because('state objects must be immutable')
 *   .check()
 */
export function haveOnlyReadonlyProperties(): Condition<PropertyBearingNode> {
  return recordedCondition('haveOnlyReadonlyProperties', '@nielspeter/eess-ts', [])
}

/**
 * Assert property count does not exceed the maximum.
 * Detects god objects / oversized DTOs.
 *
 * @example
 * types(p).should().maxProperties(15)
 *   .because('large interfaces indicate a missing abstraction')
 *   .check()
 */
export function maxProperties(_max: number): Condition<PropertyBearingNode> {
  return recordedCondition('maxProperties', '@nielspeter/eess-ts', nativePassed([_max]))
}
