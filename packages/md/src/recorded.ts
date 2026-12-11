/**
 * What eess-md's predicate and condition functions hand back (ADR-025 clauses 2 and 4, finding
 * 5201's kind): a token the kernel's recorder names by the call that made it, which eess-md-native
 * reads in the rule's plan. A token judges nothing in JavaScript: asked to (`test`, `evaluate`), it
 * refuses by name (clause 5).
 */
import type { Condition, Predicate, Undecided } from '@nielspeter/eess'
import { nativeDecline } from '@nielspeter/eess/internal'

/** Asked to judge in JavaScript: refused by name. */
function judgedByTheEngine(name: string): never {
  return nativeDecline(
    'eess-md',
    `${name}()`,
    'rule-kind-not-ported',
    `${name}() is judged by eess-md's engine from the rule's plan; it judges nothing in JavaScript`,
  )
}

/** `native-collect.ts`'s judgement of a token asked of an element a `select()` handed out (finding 5206). */
let selectedTest: ((name: string, token: object, element: unknown) => boolean) | undefined

/** Registered by `native-collect.ts` when it loads (it imports the builders, which import this module). */
export function registerSelectedTest(
  test: (name: string, token: object, element: unknown) => boolean,
): void {
  selectedTest = test
}

/**
 * A predicate the engine judges: `name` is the function that made it. Asked by the caller of an
 * element a `select()` handed out, the engine judges it in that selection (finding 5206).
 */
export function recordedPredicate<T>(name: string, canBeUndecided = false): Predicate<T> {
  const token: Predicate<T> = {
    get description(): string {
      return describedAs(name, token, 'predicate')
    },
    test: (element: T): boolean =>
      selectedTest === undefined ? judgedByTheEngine(name) : selectedTest(name, token, element),
    // A predicate that can leave a document undecided says so (ADR-021), as eess-md's does: its
    // causes are the engine's (finding 5252).
    ...(canBeUndecided
      ? {
          undecided: (element: T): readonly Undecided[] =>
            undecidedOf === undefined ? judgedByTheEngine(name) : undecidedOf(name, token, element),
        }
      : {}),
  }
  return token
}

/** `native-collect.ts`'s causes of a document predicate asked of a document (finding 5252). */
let undecidedOf:
  | ((name: string, token: object, element: unknown) => readonly Undecided[])
  | undefined

/** Registered by `native-collect.ts` when it loads. */
export function registerUndecided(
  read: (name: string, token: object, element: unknown) => readonly Undecided[],
): void {
  undecidedOf = read
}

/** A condition the engine judges: `name` is the function that made it. */
export function recordedCondition<T>(name: string): Condition<T> {
  const token: Condition<T> = {
    get description(): string {
      return describedAs(name, token, 'condition')
    },
    evaluate: (): never => judgedByTheEngine(name),
  }
  return token
}

/** `native-collect.ts`'s reading of what a token says it is (finding 5206), registered when it loads. */
let describer: ((token: object, as: 'predicate' | 'condition') => string | undefined) | undefined

/** Registered by `native-collect.ts` when it loads. */
export function registerDescriber(
  describe: (token: object, as: 'predicate' | 'condition') => string | undefined,
): void {
  describer = describe
}

/** What each token says it is, asked of the engine once. */
const said = new WeakMap<object, string>()

/**
 * A token's `description`, the words the engine reads off its recipe in a rule (finding 5206); where
 * no builder reads it, the function's name stands, a label no rule reads.
 */
function describedAs(name: string, token: object, as: 'predicate' | 'condition'): string {
  if (!said.has(token)) said.set(token, describer?.(token, as) ?? name)
  return said.get(token) ?? name
}
