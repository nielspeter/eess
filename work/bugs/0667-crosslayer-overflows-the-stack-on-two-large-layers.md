# Bug 0667: `crossLayer` overflows the stack on two large layers

## Status

- **State:** Draft — reproduced 2026-11-28 on main at 8595143c; no red test yet, and the fix is not
  designed.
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
`computePairs` (`packages/ts/src/builders/cross-layer-builder.ts:38`) and appends them with a
spread:

```ts
if (left && right) allPairs.push(...computePairs(left, right, fn))
```

(`packages/ts/src/builders/cross-layer-builder.ts:124`). A spread passes every element as a
separate argument, and V8 caps a call's arguments by stack size, so the call throws once
`computePairs` returns more than about 120,000 pairs. The stack names
`CrossLayerBuilder.mapping` (line 109 of the built `cross-layer-builder.js` in `packages/ts/dist/builders/`). Because `.mapping()` runs
while the rule file is imported, the throw takes every rule in the file down with it.

The same `push(...array)` shape is used in other places where the array can be large, among them
`packages/ts/src/core/rule-builder.ts:504` (a condition's violations) and
`packages/ts/src/cli/commands/check.ts:227`. None of those was measured here; they are named so a
fix can decide whether they are the same bug.

## Fix

Not designed. The obvious candidate is to append without a spread (a loop, or `concat`) in
`mapping()`. Whether a pairing that size should also be a finding in its own right (a mapping that
accepts every pair is rarely meant) is a separate question.

## Verification

- [ ] Red first: a test that builds a `crossLayer` over two layers whose mapping accepts more than
      150,000 pairs and expects `.mapping()` not to throw. It throws `RangeError` today.
- [ ] The same rule's `check()` reports the pair count it examined ([ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)'s `examined`), so the
      test proves the pairs were judged, not just built.
- [ ] `npm run validate` green.

The threshold, bisected by the method review: with the mapping `() => true` it builds at 124,843
pairs and throws at 125,312, on Node 24.22.0. The other `push(...)` sites in `packages/*/src`, 52 at
8595143c, are not judged here: the fix audits each one, and changes those that can take an unbounded
array.

Deferred: none
