/**
 * How eess-md's values know how they were made (ADR-025 clause 2; finding 4590's form, as
 * eess-gherkin's and eess-mermaid's builders record theirs): a builder records its entry call when
 * it is constructed, a corpus the call that loaded it, and the root module records each function it
 * exports. So `new DocsRuleBuilder(c)`, `docs(c)` imported from `src`, and the package's entry all
 * give one plan (`eess-plan/1`'s chain), and the engine judges each the same.
 *
 * Imports only the kernel's internals: the builders import this module, and `native-collect.ts`
 * imports the builders.
 */
import { nativeRecipes, nativeRecorded, nativeNamed } from '@nielspeter/eess/internal'
import type { NativeMadeIn } from '@nielspeter/eess/internal'

const FROM = '@nielspeter/eess-md'

/** `made` was made by `name(...args)`, an entry of the package (a value already recorded keeps its own). */
export function recordMade(
  made: object,
  name: string,
  args: readonly unknown[],
  madeIn?: NativeMadeIn,
): void {
  if (!nativeRecipes.has(made))
    nativeRecipes.set(made, [
      { name, from: FROM, args: [...args], ...(madeIn !== undefined ? { made: madeIn } : {}) },
    ])
}

/** A builder records the entry call that makes it; its methods record each step after it (`nativeSteps(Class)`). */
export function recordBuilder(builder: object, name: string, args: readonly unknown[]): void {
  recordMade(builder, name, args)
  // its methods record each step after it where they are defined (`nativeSteps(Class)`, finding 4281)
}

/** An exported function of the root module, recording what it makes (the seam entry's own wrapper). */
export function recordedEntry<F>(name: string, fn: F): F {
  return nativeRecorded(name, FROM, fn)
}

/** An exported predicate value of the root module (`areLive`), named as the entry exports it. */
export function namedEntry<T>(name: string, value: T): T {
  return nativeNamed(name, FROM, value)
}

/** The engine's check of a step's arguments at the call (`native-collect.ts` registers it when it loads). */
let checkAtCall:
  | ((builder: object | undefined, name: string, args: readonly unknown[]) => void)
  | undefined

/** `native-collect.ts`'s check, registered when it loads (it imports the builders, which import this module). */
export function registerRefusedAtCall(
  check: (builder: object | undefined, name: string, args: readonly unknown[]) => void,
): void {
  checkAtCall = check
}

/**
 * What eess-md refuses of a step's arguments when the step is written (finding 5205), asked of the
 * engine: `builder` is the chain the step is written on, none for a function eess-md exports. The
 * engine's refusal is thrown here, at the caller's call, as eess-md throws it.
 */
export function refusedAtCall(
  builder: object | undefined,
  name: string,
  args: readonly unknown[],
): void {
  checkAtCall?.(builder, name, args)
}
