import { recordedPredicate } from '../recorded.js'
import type { Predicate } from '@nielspeter/eess'

/**
 * Plan 0503 — the free predicate twin of `taskItems().haveTextMatching()` (ADR-023 clause 2: the
 * method keeps the plain word): elements whose `text` matches the caller's pattern: a box's text (all of its own
 * content, bug 0507), and any other element that carries one. The pattern is read without `g` and
 * `y`, so `lastIndex` never carries from one element to the next. eess-md fixes no words: each
 * caller passes its own pattern.
 */
export function predicateHaveTextMatching<T extends { readonly text: string }>(
  _re: RegExp,
): Predicate<T> {
  return recordedPredicate('predicateHaveTextMatching')
}
