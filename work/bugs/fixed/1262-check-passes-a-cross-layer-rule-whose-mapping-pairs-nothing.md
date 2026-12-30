# Bug 1262: `.check()` passes a `crossLayer()` rule whose mapping pairs nothing

## Status

- **State:** Fixed — 2026-12-30, on `a-mapping-that-pairs-nothing-is-told`: a rule whose `mapping()` keeps no pair of files has a finding of its own, at every door.
- **Severity:** High. **A false green**, in released code: a test that calls `.check()` passes, whatever the code is. The command is red over the same rule.
- **Origin:** self-found while [plan 1248](../../plans/completed/1248-expect-missing-names-a-glob-and-a-layer.md) was built: a test of a declared layer expected `.check()` to throw.
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

As it was in 1.4.0 and before. Two layers with a file each, and a `mapping()` that is misspelt so that it keeps no pair:

```ts
const pairs = crossLayer(p)
  .layer('app', 'src/app/**')
  .layer('infra', 'src/infra/**')
  .mapping(() => false)
  .forEachPair()
pairs.should(haveConsistentExports(left, right)).check() // passes
pairs.should(satisfyPairCondition('own', judge)).check() // passes
```

| the condition                                                             | `.check()`, `.warn()`, `.violations()` | `checkAll()`, `eess-ts check` |
| ------------------------------------------------------------------------- | -------------------------------------- | ----------------------------- |
| `haveConsistentExports()`, `satisfyPairCondition()`, a condition by hand  | **green**                              | red                           |
| the same, three layers, and the pair with the third is declared missing   | **green**                              | red                           |
| `haveMatchingCounterpart()`: each file of the left layer that has no pair | red                                    | red                           |
| a layer with no file, any condition                                       | red                                    | red                           |
| each two layers with one that is declared missing                         | green, rightly                         | green, rightly                |

What the command said was not of help: it advised `.expectEmpty()`, and `crossLayer()` refuses that step.

**No other family of rules has it.** Every kind of rule was put to each door over nothing, 52 forms: `modules()`, `functions()`, `classes()`, `types()`, `calls()`, `jsxElements()`, `slices()`, `crossProject()`, `tsconfig()`, the smells, the two GraphQL builders and `within()` are red at every one. `correspondence()` of the kernel is green over nothing by decision ([ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md), amended 2026-10-21), and says so on its receipt.

## Root cause

A pass over nothing is refused in two places. The command and `checkAll()` ask the receipt at the end of a run (`evidence_gate`, `native/crates/eess-kernel-native/src/report.rs`). `.check()`, `.warn()` and `.violations()` do not ask it ([bug 0919](../0919-the-kernels-terminal-passes-a-receipt-without-evidence.md)), so there each family of rules has to say it as a finding of the rule. A rule over a selection does (`nothing_examined`, `native/crates/eess-ts-native/src/eval/judge.rs`). A rule over pairs of layers did not.

## Fix

A `crossLayer()` rule that kept no pair, and has found nothing else, is told so:

```
mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept:
4 between the layers "app" and "infra".
```

The `Fix:` has three ways out:

- mend `mapping()`;
- where the files to pair are not there yet, or no longer, give their layer a glob of those files alone and declare it with `.expectMissing('infra')`;
- where `mapping()` keeps the pairs that must not be, "no file of `app` has the name of one of `infra`", no pair is the good answer, and the rule cannot say so: a slip in `mapping()` looks the same. The question goes into the condition: keep every pair, `mapping(() => true)`, and let `satisfyPairCondition()` report the one that must not be. Over two layers of 600 files, 360,000 pairs, that took 7.4 s where the first form took 5.1 s and one that keeps no pair 4.5 s: `mapping()` is asked of every pair in each. Such a rule passed `.check()` and was red at the command, so it is one whose test turns red with nothing wrong in the code.

No comment, no `.excluding()` and no baseline takes the finding away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).

- Two layers of which one is declared missing are not named, and a rule in which each two have one is green, as it was.
- The receipt is as it was: `examined: 0`, and `declaredEmpty` only where each two layers have a declared one.
- The command shows this finding now in the place of the kernel's. `diagnose()`, which advised `.expectEmpty()` too, gives the same ways out.

The code is `native/crates/eess-ts-native/src/eval/unpaired.rs`.

**As it was:** three layers, where the first two keep a pair and the last two none. That is [bug 1270](../1270-a-chain-of-layers-of-which-two-keep-no-pair-passes.md).

## Verification

- [x] Red test written first, through the public doors: `packages/ts/tests/a-mapping-that-keeps-no-pair-is-told.test.ts`. 9 of its first 14 cases were red; the 5 that hold what stays were green.
- [x] Each way out in the `Fix:` is tried as it is written, and passes; the third over a clean project and over one with a pair that must not be, which it finds.
- [x] The crate's own test beside it, over a project in memory, and each branch that decides broken by itself: 9, each red.
- [x] One test of the crate held a green over nothing: a condition of the host's that says it speaks of its own empty layers, and does not. The rule is told of the empty layer now. No condition written with this release's eess-ts gets there.

- [x] One recorded answer changed, and is pinned as decided: the advice of `diagnose()` for a `crossLayer()` rule, `zeroSubjectsAdvice-of-rules-that-examine-something` in `native/conformance/cases/host/decided.json`.

Deferred: none
