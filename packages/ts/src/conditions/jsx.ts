import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { ArchJsxElement } from '../models/arch-jsx-element.js'

/**
 * The filtered JSX element set must be empty — no elements should match the predicates.
 *
 * @example
 * jsxElements(p).that().areHtmlElements('button').should().notExist().check()
 */
export function notExist(): Condition<ArchJsxElement> {
  return Object.freeze(recordedCondition('jsxNotExist', '@nielspeter/eess-ts', []))
}

/**
 * Every matched element must have the named attribute.
 *
 * @example
 * jsxElements(p).that().areHtmlElements('img').should().haveAttribute('alt').check()
 */
export function haveAttribute(_name: string): Condition<ArchJsxElement> {
  return recordedCondition('jsxHaveAttribute', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * No matched element may have the named attribute.
 *
 * @example
 * jsxElements(p).should().notHaveAttribute('style').check()
 */
export function notHaveAttribute(_name: string): Condition<ArchJsxElement> {
  return recordedCondition('jsxNotHaveAttribute', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Every matched element must have the named attribute with a value matching
 * the given string or regex.
 *
 * @example
 * jsxElements(p).that().areHtmlElements('input').should().haveAttributeMatching('type', 'text').check()
 */
export function haveAttributeMatching(
  _name: string,
  _value: string | RegExp,
): Condition<ArchJsxElement> {
  return recordedCondition(
    'jsxHaveAttributeMatching',
    '@nielspeter/eess-ts',
    nativePassed([_name, _value]),
  )
}

/**
 * No matched element may have the named attribute matching the given value.
 * Elements without the attribute pass.
 *
 * @example
 * jsxElements(p).should().notHaveAttributeMatching('className', /hidden/).check()
 */
export function notHaveAttributeMatching(
  _name: string,
  _value: string | RegExp,
): Condition<ArchJsxElement> {
  return recordedCondition(
    'jsxNotHaveAttributeMatching',
    '@nielspeter/eess-ts',
    nativePassed([_name, _value]),
  )
}
