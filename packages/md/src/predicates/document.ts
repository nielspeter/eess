import { recordedPredicate } from '../recorded.js'
import { refusedAtCall } from '../native-record.js'
import { type Predicate } from '@nielspeter/eess'
import type { MdDocument } from '../model/document.js'
import type { HaveSectionOptions } from '../model/sections.js'

/** Documents whose repository-relative path matches the folder glob, e.g. `'guides/**'`. */
export function resideInFolder(_glob: string): Predicate<MdDocument> {
  return recordedPredicate('resideInFolder')
}

/** Documents whose repository-relative path matches the file glob, e.g. `'guides/*.md'`. */
export function resideInFile(_glob: string): Predicate<MdDocument> {
  return recordedPredicate('resideInFile')
}

/** Documents whose file name (not its folder) matches the pattern. */
export function haveNameMatching(_re: RegExp): Predicate<MdDocument> {
  return recordedPredicate('haveNameMatching')
}

/**
 * Predicate form of `haveSection` — "documents that have section X", at `depth` when given (plan
 * 0496). The name is recorded for the section-name scan of the rule that holds it.
 */
export function predicateHaveSection(
  _name: string | RegExp,
  _options: HaveSectionOptions = {},
): Predicate<MdDocument> {
  refusedAtCall(undefined, 'predicateHaveSection', [_name, _options])
  return recordedPredicate(
    'predicateHaveSection',
    _options.satisfying !== undefined && 'undecided' in _options.satisfying,
  )
}

/** Documents `corpus()` marked frozen: matched by its `frozen` globs (plan 0457). */
export function areFrozen(): Predicate<MdDocument> {
  return recordedPredicate('areFrozen')
}

/** Documents `corpus()` did not mark frozen (plan 0457). */
export function areLive(): Predicate<MdDocument> {
  return recordedPredicate('areLive')
}
