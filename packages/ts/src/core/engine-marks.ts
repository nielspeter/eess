/**
 * What eess-ts's host marks on a caller's objects, shared by the tokens that mark them
 * (`core/recorded.ts`) and the run that reads the marks (`native-collect.ts`). A module of its own,
 * importing nothing, so neither of those two imports the other to reach them (finding 5893: the
 * cycle Bun evaluated in the other order, reading a mark before it was made).
 */

/**
 * The `expression()` matchers that have written their broad-matcher warning: eess-ts writes it
 * once per matcher, whether it was first asked by the caller or in a rule (finding 5211).
 */
export const broadWarned = new WeakSet<object>()

/** The pair conditions whose empty layers the engine reports: `satisfyPairCondition`'s. */
const EMPTY_BY_ENGINE = new WeakSet<object>()

/** Marks `condition` as one whose empty layers the engine reports. */
export function markEmptyByEngine(condition: object): void {
  EMPTY_BY_ENGINE.add(condition)
}

/**
 * The layers handed to a pair condition that their rule declares missing, with `.expectMissing()`. Each run
 * makes the layers it hands over, so no mark is read by another run.
 */
const DECLARED_MISSING = new WeakSet<object>()

/** Marks `layer` as one that its rule declares missing. */
export function markDeclaredMissing(layer: object): void {
  DECLARED_MISSING.add(layer)
}

/** Whether `layer`'s rule declares it missing: it has no file, and that is no finding. */
export function declaredMissing(layer: object): boolean {
  return DECLARED_MISSING.has(layer)
}

/** Whether the engine reports `condition`'s empty layers, the caller's function judging only pairs. */
export function emptyByEngine(condition: object): boolean {
  return EMPTY_BY_ENGINE.has(condition)
}
