# Bug 0667: `crossLayer` overflows the stack on two large layers

## Status

- **State:** Fixed — 2026-12-09, in the native release: a `crossLayer` rule's pairs are built into one list by
  the engine (eess-ts-native's `eval_rest.rs`), and the host hands a mapping's pairs over with `Array.from` and
  `map`, never a spread into `push()`, so two large layers are judged where 8595143 threw past about 125,000
  pairs (the native-engine work's findings 0001 and 6096). Reproduced 2026-11-28 on main at 8595143c.
- **Severity:** Medium — a false red. Nothing passes: the CLI reports the rule file as "could not
  be evaluated" and exits 1. But every rule in that file enforces nothing until the layers shrink,
  and the message names neither `crossLayer` nor the layer sizes, so the author is not told what to
  change.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

A `crossLayer` rule whose mapping pairs more than roughly 120,000 file pairs makes the whole rule
file fail with `Maximum call stack size exceeded`. Measured 2026-11-28 at 8595143c, Node 24.22.0,
default stack size, mapping `() => true`:

| files per layer | pairs   | result                                         |
| --------------- | ------- | ---------------------------------------------- |
| 250             | 62,500  | builds                                         |
| 300             | 90,000  | builds                                         |
| 350             | 122,500 | builds                                         |
| 400             | 160,000 | `RangeError: Maximum call stack size exceeded` |

The CLI output for 400 × 400:

```text
Architecture Violation [1 of 1]

  Rule: eess-ts: rule file

  This rule file could not be evaluated, so its rules enforced nothing in this run: Maximum call stack size exceeded.
  layers.rules.ts:1 — layers.rules.ts
  ...
✗ eess-ts — 0 rules across 1 file · 1 of 0 rules failing · 1 violation (715ms)
```

The limit is on the number of pairs the mapping accepts, not on the number of files: a mapping that
keeps few pairs is safe at any size. A many-to-many mapping (`() => true`, "same folder", a prefix
match) on two layers of a few hundred files each reaches it. The handover saw it on a public
project with 472 × 472 files and on eess itself.

## Reproduction

From the root of an eess checkout, after `npm ci && npm run build`, make a fixture inside the
checkout (so `@nielspeter/eess-ts` resolves) with 400 files in each layer:

```sh
D=scratch-fx1; N=400
mkdir -p $D/src/left $D/src/right
echo '{"compilerOptions":{"strict":true,"module":"Node16","moduleResolution":"Node16","target":"ES2022","noEmit":true},"include":["src"]}' > $D/tsconfig.json
i=0; while [ $i -lt $N ]; do
  echo "export const l$i = $i" > $D/src/left/f$i.ts
  echo "export const r$i = $i" > $D/src/right/f$i.ts
  i=$((i+1)); done
```

`scratch-fx1/layers.rules.ts`:

```ts
import { project, crossLayer, haveMatchingCounterpart } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [
  crossLayer(p)
    .layer('left', 'src/left/**')
    .layer('right', 'src/right/**')
    .mapping(() => true)
    .forEachPair()
    .should(haveMatchingCounterpart())
    .rule({ id: 'fx/every-pair' }),
]
```

```sh
cd scratch-fx1 && node ../packages/ts/dist/cli/bin.js check layers.rules.ts; echo exit $?
```

Prints the output above and `exit 1`. With `N=300` the rule file evaluates.

## Root cause

`CrossLayerBuilder.mapping()` builds the pairs for each consecutive pair of layers with
`computePairs` (`packages/ts/src/builders/cross-layer-builder.ts` line 38 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/eval_rest.rs`)) and appends them with a
spread:

```ts
if (left && right) allPairs.push(...computePairs(left, right, fn))
```

(`packages/ts/src/builders/cross-layer-builder.ts` line 124 at 8595143). A spread passes every element as a
separate argument, and V8 caps a call's arguments by stack size, so the call throws once
`computePairs` returns more than about 120,000 pairs. The stack names
`CrossLayerBuilder.mapping` (line 109 of the built `cross-layer-builder.js` in `packages/ts/dist/builders/`). Because `.mapping()` runs
while the rule file is imported, the throw takes every rule in the file down with it.

The same `push(...array)` shape is used in other places where the array can be large, among them
`packages/ts/src/core/rule-builder.ts` line 504 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/eval.rs`) (a condition's violations) and
`packages/ts/src/cli/commands/check.ts` line 227 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/check.rs`). None of those was measured here; they are named so a
fix can decide whether they are the same bug.

## Fix

Not designed. The obvious candidate is to append without a spread (a loop, or `concat`) in
`mapping()`. Whether a pairing that size should also be a finding in its own right (a mapping that
accepts every pair is rarely meant) is a separate question.

## Verification

- [x] Red first: a test that builds a `crossLayer` over two layers whose mapping accepts more than
      150,000 pairs and expects `.mapping()` not to throw. It throws `RangeError` today.
      _Done-otherwise:_ eess-ts-native's `eval_rest::tests::cross_layer_judges_every_pair_of_two_large_layers`
      (two layers of 400 files, 160,000 pairs).
- [x] The same rule's `check()` reports the pair count it examined ([ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md)'s `examined`), so the
      test proves the pairs were judged, not just built. _Done:_ the same test asserts 160,000 examined.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

The threshold, bisected by the method review: with the mapping `() => true` it builds at 124,843
pairs and throws at 125,312, on Node 24.22.0. The other `push(...)` sites in `packages/*/src`, 52 at
8595143c, are not judged here: the fix audits each one, and changes those that can take an unbounded
array.

Audited at the native cutover (the native-engine work's finding 6117): on Node 24.22.0 a spread into
`push()` throws from 125,167 elements at the top of the stack and from 116,171 a thousand frames
down. 26 sites are left in `packages/*/src`: the 10 a line-by-line search finds, and 16 that Prettier
splits over lines (74 at 8595143 counted so, where the line-by-line count is 52). Eight can take an
array with no bound and append one element at a time now: a rule's violations (`baseline-generator.ts`,
`native-seam.ts` three times), the declarations of one exported name (`native-checker.ts`), the rules
a rule file exports (`doctor.ts`), and the rules `strictBoundaries()` makes per boundary folder found
on disk (`boundaries.ts` twice). The other 18 are bounded: 14 append the at most one rule of
`collectRule()` or `assertDiscovered()`, two the rules of a preset option the caller writes
(`typeImportsAllowed`, `restrictedPackages`), one the globs of the same call's own arguments
(`ignorePaths(...globs)`), and one the populations of one rule's plan (`native-collect.ts`). Pinned
by `packages/core/tests/a-rule-with-more-violations-than-a-call-takes.test.ts` and
`packages/ts/tests/core/check-all-with-more-violations-than-a-call-takes.test.ts` (200,000 violations
of one rule through `violations()`, a builder's own `collectViolations()`, `check()`,
`collectViolations()` and `checkAll()`; each fails before the change with `RangeError`).

Deferred: none
