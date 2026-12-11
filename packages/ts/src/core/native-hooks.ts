/**
 * How `core` reaches the native host glue (finding 4749): the glue sits at the package's `src`
 * root, outside every boundary, and fills these when it loads (each public entry and the suite's
 * `setupFiles` load it first). This module imports nothing, so `core` imports nothing outside
 * itself; what the glue answers is typed by the glue (`NativeGlue`, which it augments).
 */

/** What the glue answers `core`: each member but `loaded` declared by the glue itself (`src/native-glue.ts`). */
import { nativeDecline } from '@nielspeter/eess/internal'

export interface NativeGlue {
  readonly loaded: true
}

/** A hook of the glue asked before the glue was loaded: refused by name, never answered here. */
class NativeGlueMissingError extends Error {
  constructor(hook: string) {
    super(
      `eess-native: ${hook} was asked before eess-ts's native host glue was loaded (it is loaded by each of the package's entry points)`,
    )
    this.name = 'NativeGlueMissingError'
  }
}

let glue: NativeGlue | undefined

/** The glue, filled once when it loads. */
export function registerNativeGlue(filled: NativeGlue): void {
  glue = filled
}

/** The glue, for `hook`; refused by name where it has not loaded. */
export function nativeGlue(hook: string): NativeGlue {
  if (glue === undefined) throw new NativeGlueMissingError(hook)
  return glue
}

/** What eess-ts's run reads of its own terminal state, registered by `execute-rule.ts`. */
interface RunHooks {
  callerAggregates: () => boolean
  noteWritten: (n: number) => void
}
let runHooks: RunHooks | undefined

/** `execute-rule.ts`'s `callerAggregates` and what the native terminal wrote, registered when it loads. */
export function registerNativeRun(hooks: RunHooks): void {
  runHooks = hooks
}

/** Whether a caller aggregates the findings (`callerAggregates()`); `false` before it registers. */
export function nativeCallerAggregates(): boolean {
  return runHooks?.callerAggregates() ?? false
}

/** What the native terminal wrote, told to the run. */
export function nativeNoteWritten(n: number): void {
  runHooks?.noteWritten(n)
}

/**
 * What eess-ts's builders say of themselves (`describeRule()`, `globs()`, `examinedUnits()`, …),
 * asked of a builder with no plan: the engine answers it from a builder's plan, so a builder that
 * has none is declined by name, as its terminals are (finding 5956, step 3).
 */
export function notPlanned(method: string): never {
  return nativeDecline(
    'eess-ts',
    method,
    'rule-kind-not-ported',
    `${method} of a builder with no plan: the engine answers it from the builder's plan, and eess-ts answers it nowhere else (ADR-025 clause 5)`,
  )
}

/**
 * A list no engine terminal answered, handed to one of eess-ts's terminals (a list the caller
 * assembled): refused by name, since nothing filters or reports it in JavaScript (finding 5201).
 */
export function notJudgedByTheEngine(terminal: string): never {
  return nativeDecline(
    'eess-ts',
    terminal,
    'rule-kind-not-ported',
    `${terminal} over a list no engine terminal answered; eess-ts filters only what its engine judged (ADR-025 clause 5)`,
  )
}
