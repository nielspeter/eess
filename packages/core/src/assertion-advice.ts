import { kernelText } from './native-seam.js'

/**
 * The assertion-less remedy, by state — bug 0155.
 *
 * A pure function of three facts about a rule, deliberately outside
 * `RuleBuilder`: the class is gated at 300 lines and 20 methods by this repo's
 * own `arch.internal.rules.ts`, and this capability pushed it over both. It is
 * also genuinely independent of the builder — three inputs, one string — so a
 * dialect builder with its own hierarchy can reuse it rather than reinvent the
 * wording.
 *
 * **Branches on `reachedShould`/`misplaced`, never on the builder's phase:**
 * `.should().that()` lands back in the predicate phase having reached
 * `.should()`, and any phase-derived message would tell that author a
 * verifiable falsehood.
 */
interface AssertionState {
  /** Whether `.should()` was ever reached. */
  readonly reachedShould: boolean
  /** Descriptions of predicate-only methods written after `.should()`. */
  readonly misplaced: readonly string[]
  /** How many conditions the rule actually carries. */
  readonly conditionCount: number
}

export function assertionAdviceFor(state: AssertionState): string {
  // The native kernel's (finding 5209): `eess_kernel::terminal::assertion_advice`.
  return kernelText('assertionAdviceFor', [state])
}
