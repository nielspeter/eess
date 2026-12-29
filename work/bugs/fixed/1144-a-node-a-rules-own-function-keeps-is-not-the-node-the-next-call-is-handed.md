# Bug 1144: a node a rule's own function keeps is not the node the next call is handed

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-one-rule-one-tree`: a node is one object per project, file and node, by every road to it.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.0.7), in every project, and one the engine before 1.0 did not have: a rule whose predicate collects and whose condition looks up passes over what it forbids, and nothing in the run says why.
- **Origin:** self-found · the design of [bug 1140](../1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29. Recorded first as two objects for a file eess builds no view of; the red test across two functions of one rule showed the wider fault.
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

And a second way to the same green. "No file imports a file that another one imports", where `a.js` and `b.js` both import
`p.js` and one function remembers what it saw:

| `b.js` opens with            | 0.16.0      | 1.0.7                  |
| ---------------------------- | ----------- | ---------------------- |
| nothing                      | red, `b.js` | red, `b.js`            |
| `/** @typedef {string} T */` | red, `b.js` | **`✓ … 0 failing`, 0** |

## Root cause

Two causes, one effect.

1. **A node object lived for one call.** eess-ts dropped every node object it had made after each call of a function
   (`Views.release`, in `packages/ts/src/native-view.ts`) and made others for the next, to save memory, and its comment said so.
   Each call of a predicate over a whole selection was one call, so the first rule anyone tries kept working.
2. **A project could be handed from two trees.** eess hands its own view of a file, and ts-morph's own node where it builds no
   view of it (finding 4923; [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
   amendment of 2026-12-15). A file both lead to was then two objects.

## Fix

**What a rule may rely on: a node is one object per project, file and node for as long as the project's files stay unchanged,
whichever call, function or rule is handed it.** The same sentence is in `docs/custom-rules.md`.

1. **The node objects are kept**, in one table for each project (`HandedFiles`), whichever handle was sent the file and whether
   a rule or `getSourceFiles()` asked for it; so are the `ArchFunction`, `ArchCall` and `ArchJsxElement` made over a node
   (`elementOver`) and a node's comment ranges. They go with `resetProjectCache()`, as `project()`'s own projects do. Two
   `project()`s over one file are two trees, as two ts-morph projects were: a "visited" set shared by two projects must not
   hide a file of the second.
2. **A project is handed from one tree.** Before the first call the engine looks whether it builds a view of every file the project
   holds (`Project::unviewed`). Where one has none, every element goes by its span and the host hands the node of the project's own
   ts-morph, also of the files eess reads; `getSourceFiles()` lists ts-morph's files. eess says once on stderr which file it
   is. A walk that leaves the project for a file with no view is refused by name, as before.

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

| what                                                                                                      | 0.16.0                    | 1.0.7                      | now                                                                                                       |
| --------------------------------------------------------------------------------------------------------- | ------------------------- | -------------------------- | --------------------------------------------------------------------------------------------------------- |
| a node: from its parent, a child, a symbol's declaration, a base class, an export, an import's text       | one                       | one in a call, then others | one                                                                                                       |
| a source file: handed, an import's target, `getSourceFile()`, `getProject().getSourceFiles()`             | one                       | one in a call, then others | one                                                                                                       |
| the same from `p.getSourceFiles()`                                                                        | one                       | always another             | one                                                                                                       |
| the `ArchFunction`, `ArchCall` or `ArchJsxElement` over a node                                            | one                       | another each call          | one                                                                                                       |
| a comment range                                                                                           | one                       | another each time          | one                                                                                                       |
| `getProject()`; `compilerNode`                                                                            | one                       | one; another each call     | one                                                                                                       |
| a symbol, by a node, its type or an alias                                                                 | one                       | one                        | one                                                                                                       |
| a type                                                                                                    | one                       | another each time          | one ([bug 1146](./1146-a-type-a-rules-own-function-asks-for-twice-is-two-objects.md))                     |
| two object types written alike; a base type and the base class's own type; a property by its type or node | two, in TypeScript itself | two                        | two                                                                                                       |
| a signature, a directory, `getJsDocs()`, a type's constraint or target, a symbol's exports                | one                       | refused by name            | refused by name, so never two; in a project handed from ts-morph's tree they are ts-morph's own, each one |

### What it costs

- **A project eess reads whole**: nothing measured. Ten rules whose functions follow every relative import of 550 files take
  11.0 s of processor time before and after, the mean of four runs each, on engines built alike. The heap keeps the nodes
  (above). Whether every file has a view is asked once a read of the project, of the text already held: 57 to 65 ms for 773 files.
- **A project with one such file** (the same 550 and one JavaScript file with a `@typedef`):

  |                                                                       | 1.0.7         | now           |
  | --------------------------------------------------------------------- | ------------- | ------------- |
  | ten such rules                                                        | 5.3 to 5.9 s  | 5.9 s         |
  | their process memory                                                  | 1,039 MB      | 605 MB        |
  | ten of eess's own rules                                               | 0.3 s         | 0.3 s         |
  | `getSourceFiles()`, reading only paths                                | 0.3 s, 117 MB | 2.5 s, 508 MB |
  | a matcher of its own that names a kind (53,627 calls), processor time | 3.1 s         | 8.2 s         |
  | one that names none (875,308 nodes), processor time                   | 6.6 s         | 27.1 s        |

  0.16.0 took 6.6 s and 12.3 s for the two matchers. The last is asked of every node of every file; one that names its `syntaxKinds` is the first.

## What it changes for a project with such a file

- **Without `ts-morph` where the project finds it, every rule with a function of its own is refused there**, by a message that says
  what to add; until now only one that was handed that file was. npm installs the peer where the project finds it. pnpm
  installs it beside eess-ts alone, so a project declares it itself, as `docs/custom-rules.md` asks; tried with both.
- A function that walks into that file is judged, where it was refused.
- `getSourceFiles()` reads the ts-morph project at once.

## Verification

- [x] Red test written first, through the public door: 34 of the 42 written first were red on the code before (`packages/ts/tests/a-node-kept-between-calls-is-the-same-node.test.ts`): by a `Set`, a `Map` key, `===`, `includes` and a `WeakSet`; across two calls, a predicate and a condition, two matchers and two rules; for functions, calls and types; by each road to a file; in a workspace; and each in a project with a file eess builds no view of. Two projects over one file stay two trees.
- [x] A file a walk reaches after the first call is one object too, or refused by name (`packages/ts/tests/cli/a-rule-refused-for-a-file-eess-cannot-read.test.ts`).
- [x] A rule in a project with no such file is judged as before, with no extra read of the disk.
- [x] A matcher that names no kind is asked of the same nodes in either tree: 875,207 nodes of 221 kinds over 550 files, one hash of their kinds, places and parents, comments and JSDoc among them.

Deferred: none
