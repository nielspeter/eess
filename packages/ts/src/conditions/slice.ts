import { recordedCondition } from '../core/recorded.js'
import { nativePassed } from '@nielspeter/eess/internal'
import type { Condition } from '@nielspeter/eess'
import type { Slice } from '../models/slice.js'
import type { ImportOptions } from '../core/import-options.js'

/**
 * Assert that no circular dependencies exist between slices.
 *
 * Builds a directed dependency graph from imports and re-exports,
 * then runs Tarjan's SCC algorithm to detect cycles.
 * Each cycle produces a violation listing the cycle path.
 *
 * @example
 * slices(project)
 *   .matching('src/features/*\/')
 *   .should().beFreeOfCycles()
 *   .check()
 */
/**
 * `canonicalizeCycle` lived here, and sorting replaced it — bug 0056.
 *
 * It rotated an SCC to start at its lexicographically smallest member, for a real reason:
 * Tarjan emits membership in traversal order, traversal follows the file walk, and the same
 * cycle therefore had two identities on two machines. That is the concern
 * [ts-archunit bug 0010](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0010-violation-identity-embeds-absolute-paths.md) introduced
 * the `identity` field for — the original docstring cited it here, a little loosely, since
 * 0010 itself is about absolute paths rather than about cycles.
 *
 * Rotation was necessary and **not sufficient**, and the reason is in its own docstring's
 * final claim — *"Direction is NOT normalized, because `a -> b -> c -> a` and
 * `a -> c -> b -> a` traverse different edges and are genuinely different cycles"*. That
 * premise requires the array to be an edge-ordered PATH. It is not, for any component of
 * three or more: measured, a real ring `a→b→c→d→a` came out as `a -> d -> c -> b -> a`,
 * every arrow reversed. So the preserved "direction" was information about the traversal,
 * not about the graph — and reordering two imports moved the element from `[a, c, b]` to
 * `[a, b, c]`, reddening CI on a cosmetic edit.
 *
 * Sorting subsumes rotation for a set and adds the missing half. If a future change
 * recovers a REAL path (bug 0055's fuller fix), direction becomes genuine information
 * again — and then the right shape is a sorted member set for the identity with the path
 * carried in the message, not a return to rotation.
 *
 * **`identity`/`element` moved off the member set entirely — plan 0104.** One violation
 * per SCC (keyed by the sorted member set above) let `.excluding()` waive a whole tangled
 * component with one pattern, so a brand-new edge between two already-waived members was
 * silently absorbed — a second, doubly fail-open bug in the same family. Each internal
 * edge of the component now gets its own violation, `identity`, and `element`
 * (`cycle-edge::${from}->${to}`, `${from} -> ${to}`) — every such edge provably lies on
 * some cycle, because the component's own connectivity supplies a return path. The sorted
 * `members` set computed above still exists and is still load-bearing: it now serves the
 * MESSAGE's "part of a cycle with: ..." context only, not identity or element.
 */

/**
 * Every slice must be free of dependency cycles.
 *
 * **The graph counts eager static dependencies: `import` declarations AND
 * re-exports.** Since v0.48.0 `export { x } from './b.js'` and `export * from
 * './b.js'` are edges — they emit an import of the module, so it is evaluated — which
 * means a **barrel cycle** (`a → barrel → a`) is detected. It was not before v0.48.0,
 * and that was the commonest cycle shape there is.
 *
 * Not counted, each for a reason: **dynamic `import()`** (lazy, so it cannot deadlock
 * initialization, and it is usually the deliberate *fix* for a cycle), **`require()`**
 * (CJS; this is an ESM-only package), and **type positions** like
 * `type X = import('./b.js').Y` (erased).
 *
 * Type-only imports and re-exports are dropped by default — see `ignoreTypeImports`
 * below, and note the default differs from `notDependOn`/`respectLayerOrder` on
 * purpose: a cycle asks whether the module is *evaluated*, those ask whether the code
 * is *coupled*.
 *
 * **This docstring said the opposite until v0.49.1.** It described the re-export
 * blindness as permanent, and it argued for its own importance on the ground that "this
 * docstring is read when the rule fails, and a changelog is read once" — then v0.48.0
 * updated the changelog and left this text standing, along with the same claim in two
 * shipped preset `because` strings that are **printed inside every finding**. Found by
 * review, not by the suite; nothing pins prose against behaviour.
 */
export function beFreeOfCycles(_options?: ImportOptions): Condition<Slice> {
  return recordedCondition('beFreeOfCycles', '@nielspeter/eess-ts', nativePassed([_options]))
}

/**
 * Assert that slices respect a layered dependency order.
 *
 * **Which edges count:** every kind `notImportFrom()` and `onlyImportFrom()` count — plain
 * imports, re-exports, `import('…')` and `type X = import('…').Y` — because this is a
 * **coupling** question and a lazy import of a forbidden slice is still a forbidden
 * dependency. `require()` is not counted (ESM-only package, ADR-004). Contrast
 * `beFreeOfCycles`, which counts only the eager kinds because a cycle is a deadlock in
 * initialization order.
 *
 * Stated here rather than only in `docs/slices.md` because this docstring is what an IDE
 * and an agent read. The same omission stood from v0.48.0 to v0.49.1 and nothing pinned
 * prose against behaviour then either
 * ([ts-archunit bug 0059](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0059-slice-conditions-and-module-conditions-disagree-about-a-dependency.md)).
 *
 * Given layers ['presentation', 'application', 'persistence', 'domain'],
 * layer N may depend on layers N+1, N+2, ... but NOT on layers N-1, N-2, ...
 * That is, dependencies must flow downward (toward higher indices) only.
 *
 * A layer not present in the slice set is passed over, a misspelt one with it. After `assignedFrom()`
 * the rule fails where fewer than two of the layers are keys of its map and that has a key which is none of
 * them, for nothing is compared then.
 *
 * @param layers - Ordered layer names, from highest (e.g., UI) to lowest (e.g., domain)
 *
 * @example
 * slices(project)
 *   .assignedFrom(layers)
 *   .should().respectLayerOrder('presentation', 'application', 'persistence', 'domain')
 *   .check()
 */
export function respectLayerOrder(layers: string[], options: ImportOptions): Condition<Slice>
export function respectLayerOrder(...layers: string[]): Condition<Slice>
export function respectLayerOrder(
  ..._args: [string[], ImportOptions] | string[]
): Condition<Slice> {
  return recordedCondition('respectLayerOrder', '@nielspeter/eess-ts', _args)
}

/**
 * Assert that no slice depends on any of the listed slices.
 *
 * **Which edges count:** every kind `notImportFrom()` and `onlyImportFrom()` count — plain
 * imports, re-exports, `import('…')` and `type X = import('…').Y` — because this is a
 * **coupling** question: a lazy import of a forbidden slice is still a forbidden dependency.
 * `require()` is not counted (ESM-only, ADR-004). Contrast `beFreeOfCycles`, which counts
 * only the eager kinds because a cycle is a deadlock in initialization order. Dynamic and
 * type-expression edges were invisible here until
 * [ts-archunit bug 0059](https://github.com/nielspeter/ts-archunit/blob/main/bugs/fixed/0059-slice-conditions-and-module-conditions-disagree-about-a-dependency.md);
 * this note exists because that docstring said nothing either way.
 *
 * Use for explicit isolation rules, e.g., "no slice may depend on legacy".
 *
 * @param forbiddenSlices - Names of slices that must not be depended upon, each a key of
 *   `assignedFrom()`'s map where the slices come from one: a name that is not is a finding of the rule
 *
 * @example
 * slices(project)
 *   .matching('src/features/*\/')
 *   .should().notDependOn('legacy', 'deprecated')
 *   .check()
 */
export function notDependOn(forbiddenSlices: string[], options: ImportOptions): Condition<Slice>
export function notDependOn(...forbiddenSlices: string[]): Condition<Slice>
export function notDependOn(..._args: [string[], ImportOptions] | string[]): Condition<Slice> {
  return recordedCondition('notDependOn', '@nielspeter/eess-ts', _args)
}
