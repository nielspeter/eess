import { called as nativeCalled, passed as nativePassed } from './native-seam.js' /**
 * Symbol used to tag silent exclusion patterns.
 * Not exported — only isSilent() should inspect this.
 */
const SILENT: unique symbol = Symbol('silent-exclusion')

/**
 * An entry of `.excluding()` declared by `silent()` to match nothing in some runs, with the reason.
 *
 * For example, a list shared by the workspaces of a monorepo, where not every
 * workspace has the violation every entry is for.
 */
export interface SilentExclusion {
  readonly pattern: string | RegExp
  /** Why the entry may match nothing. */
  readonly reason: string
  readonly [SILENT]: true
}

/**
 * Declare that an entry of `.excluding()` may match nothing, and why.
 *
 * An entry that matches no violation of its rule is an error: left in the list, it excuses the
 * next violation it matches. Use `silent()` for one that is in use in some runs of the rule and
 * not in others, such as a list shared by several workspaces. The reason is for whoever reads the
 * list; without one, the declaration is not taken and the entry is judged as any other.
 *
 * @example
 * import { silent } from '\@nielspeter/eess-ts'
 *
 * modules(p)
 *   .should().satisfy(noDeadModules())
 *   .excluding('index.ts', silent('worker.ts', 'only the api workspace has one'))
 *   .check()
 */
export function silent(pattern: string | RegExp, reason: string): SilentExclusion {
  return nativeCalled('silent', '@nielspeter/eess', nativePassed([pattern, reason]), () => {
    return { pattern, reason, [SILENT]: true }
  })
}

/**
 * Check whether a value is a SilentExclusion.
 */
function isSilent(value: unknown): value is SilentExclusion {
  return typeof value === 'object' && value !== null && SILENT in value
}

/**
 * Record `patterns` into a builder's exclusion state: the entries, and the places of those `silent()`
 * declares with a reason. Answers the places of those it was given none for, which declare nothing.
 *
 * A free function over the two collections rather than a method, because the two
 * builders that need it sit in incompatible class hierarchies — `eess-ts` has
 * `RuleDeclaration -> TerminalBuilder -> RuleBuilder` where the kernel has two
 * levels — so inheritance cannot share it. It mutates only what it is handed,
 * so no private state crosses a package boundary.
 *
 * The two copies were byte-identical (`no-copy-paste` reported 100%).
 */
export function recordExclusions(
  patterns: readonly (string | RegExp | SilentExclusion)[],
  exclusions: (string | RegExp)[],
  silentIndices: Set<number>,
): number[] {
  const unstated: number[] = []
  for (const p of patterns) {
    if (isSilent(p)) {
      exclusions.push(p.pattern)
      // Typed as text, and what JavaScript or a rule file written for 1.x calls it without is not.
      const reason: unknown = p.reason
      const states = typeof reason === 'string' && reason.trim() !== ''
      if (states) silentIndices.add(exclusions.length - 1)
      else unstated.push(exclusions.length - 1)
    } else {
      exclusions.push(p)
    }
  }
  return unstated
}
