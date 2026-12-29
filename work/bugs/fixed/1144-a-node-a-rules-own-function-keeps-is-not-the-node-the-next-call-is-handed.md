# Bug 1144: a node a rule's own function keeps is not the node the next call is handed

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-one-rule-one-tree`: a node is one object per project, file and node, by every road to it in a project eess reads whole.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.0.7), in every project, and one the engine before 1.0 did not have: a rule whose predicate collects and whose condition looks up passes over what it forbids, and nothing in the run says why.
- **Origin:** self-found · the red tests of [bug 1148](../1148-a-file-is-two-objects-to-a-rules-own-function-where-eess-builds-no-view-of-one.md), 2026-12-29: asked across two functions of one rule, a rule in a project eess reads whole was green too. The two were one record until that one stayed open.
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

Two plain TypeScript files, and a rule whose first function notes each file and whose second asks for it:

```js
const noted = new Set()
const note = definePredicate('be noted', (f) => {
  noted.add(f)
  return true
})
const isNoted = defineCondition('not be noted', (files, ctx) =>
  files.filter((f) => noted.has(f)).map((f) => createViolation(f, 'noted', ctx)),
)
modules(p).that().satisfy(note).should().satisfy(isNoted)
```

| the rule                                        | 0.16.0  | 1.0.7                       |
| ----------------------------------------------- | ------- | --------------------------- |
| a predicate that notes, a condition that asks   | finds 2 | **finds 0, green**          |
| two predicates, the second asks                 | finds 2 | **finds 0, green**          |
| `p.getSourceFiles().includes(f)` for every file | true    | **false**                   |
| the function a `functions()` rule hands twice   | one     | **two**, a held project too |

## Root cause

A node object lived for one call. eess-ts dropped every node object it had made after each call of a function
(`Views.release`, in `packages/ts/src/native-view.ts`) and made others for the next, to save memory, and its comment said so.
Each call of a predicate over a whole selection was one call, so the first rule anyone tries kept working.

## Fix

**What a rule may rely on: a node is one object per project, file and node for as long as the project's files stay unchanged,
whichever call, function or rule is handed it.** The same sentence is in `docs/custom-rules.md`.

The node objects are kept, in one table for each project (`HandedFiles`), whichever handle was sent the file and whether a
rule or `getSourceFiles()` asked for it; so are the `ArchFunction`, `ArchCall` and `ArchJsxElement` made over a node
(`elementOver`) and a node's comment ranges. They go with `resetProjectCache()`, as `project()`'s own projects do, and a file whose
text changed is a new view with new nodes. Two `project()`s over one file are two trees, as two ts-morph projects were: a
"visited" set shared by two projects must not hide a file of the second.

**What stays wrong** is [bug 1148](../1148-a-file-is-two-objects-to-a-rules-own-function-where-eess-builds-no-view-of-one.md): a file a function
reaches from a file eess builds no view of is ts-morph's object there and eess's elsewhere. The page names it, with what to
write instead (`getFilePath()`), and the test pins that. An answer to it was built with this fix and taken out after its review: that
record says why.

### Why the objects are kept, and not held weakly

A function that reads every node of eess-ts's own 800 files (902,940 nodes), three rules in one process:

|                             | heap   | process memory | first rule | third rule | a `WeakSet` asked in a later turn, after a collection |
| --------------------------- | ------ | -------------- | ---------- | ---------- | ----------------------------------------------------- |
| dropped after each call     | 53 MB  | 461 MB         | 6.3 s      | 2.3 s      | none can be found                                     |
| **kept**                    | 118 MB | 468 MB         | 3.9 s      | 0.9 s      | finds all                                             |
| held by `WeakRef`           | 168 MB | 511 MB         | 4.7 s      | 1.5 s      | **finds 0**                                           |
| 0.16.0 (ts-morph keeps all) | 634 MB | 963 MB         | 9.2 s      | 3.6 s      | finds all                                             |

A `WeakRef`'s object is held until the turn ends, and a check is one turn, so it saves nothing there; after it, the answer of an
author's `WeakSet` would depend on when the collector runs.

### Everything a function is handed or can reach

Each was asked twice in one call, by two roads where there are two, and again in the next call, on three versions. "One" is one
object throughout.

| what                                                                                                      | 0.16.0                    | 1.0.7                      | now                                                                                   |
| --------------------------------------------------------------------------------------------------------- | ------------------------- | -------------------------- | ------------------------------------------------------------------------------------- |
| a node: from its parent, a child, a symbol's declaration, a base class, an export, an import's text       | one                       | one in a call, then others | one                                                                                   |
| a source file: handed, an import's target, `getSourceFile()`, `getProject().getSourceFiles()`             | one                       | one in a call, then others | one                                                                                   |
| the same from `p.getSourceFiles()`                                                                        | one                       | always another             | one                                                                                   |
| the `ArchFunction`, `ArchCall` or `ArchJsxElement` over a node                                            | one                       | another each call          | one                                                                                   |
| a comment range                                                                                           | one                       | another each time          | one                                                                                   |
| `getProject()`; `compilerNode`                                                                            | one                       | one; another each call     | one                                                                                   |
| a symbol, by a node, its type or an alias                                                                 | one                       | one                        | one                                                                                   |
| a type                                                                                                    | one                       | another each time          | one ([bug 1146](./1146-a-type-a-rules-own-function-asks-for-twice-is-two-objects.md)) |
| two object types written alike; a base type and the base class's own type; a property by its type or node | two, in TypeScript itself | two                        | two                                                                                   |
| a signature, a directory, `getJsDocs()`, a type's constraint or target, a symbol's exports                | one                       | refused by name            | refused by name, so never two                                                         |

The table is of a project eess reads whole. In one with a file it builds no view of, the elements a rule hands are one object each
all the same, and what is reached from that file is [bug 1148](../1148-a-file-is-two-objects-to-a-rules-own-function-where-eess-builds-no-view-of-one.md).

### What it costs

Nothing measured in time: ten rules whose functions follow every relative import of 550 files take 11.0 s of processor time before
and after, the mean of four runs each, on engines built alike. The heap keeps the nodes (above).

## Verification

- [x] Red test written first, through the public door (`packages/ts/tests/a-node-kept-between-calls-is-the-same-node.test.ts`): 29 of its 38 were red on the code before. By a `Set`, a `Map` key, `===`, `includes` and a `WeakSet`; across two calls, a predicate and a condition, two matchers and two rules; for functions, calls and types; by each road to a file; and in a workspace. Two projects over one file stay two trees.
- [x] What a rule hands its functions is one object each in a project with a file eess builds no view of, too, and a file reached there is found by its path.

Deferred: none
