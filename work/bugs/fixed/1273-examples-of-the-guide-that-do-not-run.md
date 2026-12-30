# Bug 1273: eleven examples of the guide do not compile, or are refused when they run

## Status

- **State:** Fixed.
- **Severity:** Low. Each fails on its first run and passes nothing, but a reader copies these pages, and most of the messages do not say what to write.
- **Origin:** self-found, running every `crossLayer()` example of the documentation under the kernel that [bug 1262](./1262-check-passes-a-cross-layer-rule-whose-mapping-pairs-nothing.md) changed
- **Reported:** 2026-12-30

## Symptom

`docs/what-to-check.md`, under "Cross-Layer Consistency", ended its rule so:

```ts
  .forEachPair()
  .should()
  .haveMatchingCounterpart()
  .check()
```

```
TypeError: m.should(...).haveMatchingCounterpart is not a function
```

So every TypeScript block of `docs/` and of the READMEs that makes a rule and that `check:docs-code` does not compile was put through `tsc` once, by hand, with the imports it needs before it: 283 of 490 blocks, against the packages of the coming release. What a page leaves to its reader was given a type. 274 compiled.

| page                    | blocks | what was wrong                                                                                                                                                    |
| ----------------------- | ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `docs/what-to-check.md` | 2      | the one above; and a predicate and a condition of the reader's own without the type of what they are given, the condition without a return                        |
| `docs/graphql.md`       | 4      | `returnListOf()` without the type name it takes; `haveMatchingResolver('src/resolvers/**')`, which takes the files' texts by path. eess-ts refuses both by name   |
| `docs/cross-layer.md`   | 3      | `haveMatchingCounterpart(layers)`, where `layers` is the page's own builder and no list of layers. The argument is optional and read by nothing                   |
| `docs/api-reference.md` | -      | the same two signatures of GraphQL's, the argument of `haveMatchingCounterpart()`, and three classes as exports that eess-ts does not export (of 284 names asked) |

Compiling is not running. The same blocks were run over a small project, and two of `docs/custom-rules.md` that compile were refused: "have JSDoc on all public methods" asks `getJsDocs()`, and "have no public fields" asks `isStatic()` and `isReadonly()`, which the view does not answer ([bug 1274](../1274-a-propertys-isstatic-and-getjsdocs-are-refused.md)). Three of `docs/smell-detection.md` were refused as well, rightly, for the small project had no such folders, but in words that name no folder ([bug 1275](../1275-a-smell-over-a-folder-that-matches-nothing-names-no-folder.md)).

## Root cause

`npm run check:docs-code` compiles a block that has its own imports and its own `project()`. The others are fragments, and nothing had read them. The first example of `docs/cross-layer.md` has both, and was left out by a comment that called it a fragment.

## Fix

The text, on the five pages. The two conditions of `docs/custom-rules.md` ask `getLeadingCommentRanges()` and `getModifiers()`, which the view answers. The comment in `docs/cross-layer.md` is gone, so the gate compiles that example from now on.

No gate is built for the fragments: that was one look, by hand. Of the tables in `docs/api-reference.md` the names were compared with what eess-ts exports, and the signatures were not, but for those above.

**Not faults.** The "before" halves of the migration pages, and one block that shows an exclusion comment inside a class's method.

**Python.** Two blocks that make a rule are run by no test, both in `docs/python.md`: the `docs=` example, and the one that declares a package missing by `sys.version_info`. Both run, on eess-py 1.1.3.

## Verification

- [x] All 282 blocks that the gate does not compile do (one of the 283 is the gate's now), and each of the eleven was seen to fail before.
- [x] The eleven were run over a small project, the ones that use a name of the page's with that name before them: each is judged. The conditions of `docs/custom-rules.md` and `docs/what-to-check.md`, the pairs of `docs/cross-layer.md`, and `haveMatchingResolver()` and `returnListOf()` of `docs/graphql.md` were each seen to report a fault that was put there.
- [x] `npm run check:docs-code` compiles the first example of `docs/cross-layer.md`.
