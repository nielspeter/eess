import { recordedPredicate } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import { ArchConfigError } from '@nielspeter/eess'
import type { Predicate } from '@nielspeter/eess'
import type { ArchJsxElement } from '../models/arch-jsx-element.js'

/**
 * Matches HTML intrinsic elements with the given tag names.
 * At least one tag name is required — throws if called with zero tags.
 *
 * @example
 * areHtmlElements('button', 'input', 'select')
 * areHtmlElements(...STANDARD_HTML_TAGS)
 */
export function areHtmlElements(..._tags: string[]): Predicate<ArchJsxElement> {
  if (_tags.length === 0)
    throw new ArchConfigError(
      'areHtmlElements',
      'areHtmlElements() requires at least one tag name. ' +
        'Use areHtmlElements(...STANDARD_HTML_TAGS) for all standard HTML elements.',
    )
  return recordedPredicate('areHtmlElements', '@nielspeter/eess-ts', _tags)
}

/**
 * Matches component elements (uppercase first char or dot-notation).
 * No args = all components. With args = only those component names.
 * Use full dotted names for namespaced components (e.g. 'Icons.Check').
 *
 * @example
 * areComponents()                     // all component elements
 * areComponents('Button', 'Input')    // only these components
 * areComponents('Icons.Check')        // dotted component name
 */
export function areComponents(..._names: string[]): Predicate<ArchJsxElement> {
  return recordedPredicate('areComponents', '@nielspeter/eess-ts', _names)
}

/**
 * Filter to elements that have the named attribute (any value).
 * Predicate-only — use `haveAttribute` for the condition equivalent.
 *
 * @example
 * withAttribute('onClick')            // elements with onClick
 * withAttribute('data-testid')        // elements with data-testid
 */
export function withAttribute(_name: string): Predicate<ArchJsxElement> {
  return recordedPredicate('jsxWithAttribute', '@nielspeter/eess-ts', nativePassed([_name]))
}

/**
 * Filter to elements where the named attribute matches a string or regex.
 * Predicate-only — use `haveAttributeMatching` for the condition equivalent.
 *
 * @example
 * withAttributeMatching('type', 'submit')     // type="submit"
 * withAttributeMatching('className', /error/)  // className contains "error"
 */
export function withAttributeMatching(
  _name: string,
  _value: string | RegExp,
): Predicate<ArchJsxElement> {
  return recordedPredicate(
    'jsxWithAttributeMatching',
    '@nielspeter/eess-ts',
    nativePassed([_name, _value]),
  )
}
