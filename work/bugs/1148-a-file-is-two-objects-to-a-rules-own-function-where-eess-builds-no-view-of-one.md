# Bug 1148: a file is two objects to a rule's own function, where eess builds no view of one of the files it walks from

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.0.7 and, for a file whose comment is still not read, on this tree; 0.16.0 judges the same rule right. One answer was built, reviewed and taken out again (below).
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0), and still there: a rule that finds a breach passes, and nothing in the run says why. Its reach fell with [bug 1140](./fixed/1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md)'s fix, which reads every file with a `@typedef`: what is left without a view is 10 of the 65,186 different JSDoc comments installed here, in 7 of 419 JavaScript files and 3 declaration files. The likeliest of them is one people write, a `//` comment inside a `@typedef {{ … }}` over several lines. `docs/custom-rules.md` says it, with what to write instead.
- **Origin:** self-found · the design of [bug 1140](./fixed/1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md), 2026-12-29. It was the first half of [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md), split from it when that one closed.
- **Reported:** 2026-12-29

## Symptom

The rule "no file imports a file that another one imports". `a.js` and `b.js` both import `p.js`:

```js
const led = new Set()
const again = definePredicate('import a file another one imports', (f) => {
  const to = f.getImportDeclarations()[0]?.getModuleSpecifierSourceFile()
  const seen = to !== undefined && led.has(to)
  if (to) led.add(to)
  return seen
})
modules(p).that().satisfy(again).should().notExist()
```

| `b.js` opens with                             | 0.16.0      | 1.0.7                  | now                    |
| --------------------------------------------- | ----------- | ---------------------- | ---------------------- |
| nothing                                       | red, `b.js` | red, `b.js`            | red, `b.js`            |
| `/** @typedef {string} T */`                  | red, `b.js` | **`✓ … 0 failing`, 0** | red, `b.js`            |
| a `@type` with a `//` comment inside its type | red, `b.js` | **`✓ … 0 failing`, 0** | **`✓ … 0 failing`, 0** |

**With `led` keyed by `to.getFilePath()` the rule finds `b.js` on all three.** That is what the page tells an author to write.

The other face of it: the file with no view itself is one object from `p.getSourceFiles()` and another in a rule.

Three more rules that miss `b.js` in silence for the same cause, found by the review of 2026-12-29 (each finds it on 0.16.0, and with a `@typedef` on this tree, with
`p.js` holding `export class K {…}` and `export const k = new K()`, and `a.js` and `b.js` each `export class … extends K {}` and
`export const y = k`):

- a file that is in `new Set(p.getSourceFiles())`;
- a base class that another class extends too: `led.has(c.getBaseClass())`. `getFilePath()` does not tell two classes of one file
  apart: keep the file's path and the class's name;
- a type met twice: `led.has(d.getType())`. Keep `getText()`.

**A second fault of the same file, on 1.0.7 and now:** where the file with no view itself changes between two runs of one process, with
no `resetProjectCache()`, a rule's own function is handed its old text, and a breach written into it passes. eess's own rules read the new one.

What is right in such a project since [bug 1144](./fixed/1144-a-node-a-rules-own-function-keeps-is-not-the-node-the-next-call-is-handed.md)'s fix:
the elements a rule hands its functions are each one object, across calls, functions and rules, that file's too. Wrong is only
what is reached both by a walk that starts in a file with no view and by any other road: a file, a class, a type.

## Root cause

eess builds its own view of a file and hands its nodes to the author's function. Where it builds none (a form its walk refuses
by name), it hands ts-morph's own tree of that file instead (finding 4923; [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
amendment of 2026-12-15). A walk that starts there stays in ts-morph's tree, so every file it reaches is ts-morph's object,
beside eess's own of the same file.

## Fix

Not built. [Bug 1140](./fixed/1140-one-jsdoc-typedef-callback-overload-or-import-refuses-every-rule-whose-own-function-reaches-the-file.md) read the comments that left a file without a
view, and with them went this fault from every project that holds none of the forms it still refuses (its section "What stays refused"). Each of those is
one more thing to read; whether anything else is worth building for ten comments is the open question.

### The answer that was built and taken out: the whole project from ts-morph's tree

Where one file of a project had no view, every element of the project, in every file, was handed as ts-morph's own node, and
`getSourceFiles()` listed ts-morph's files. It made the rule above right, and the rest of 1144's tests with it. A review by runs
found what it broke, so it is not to be built again without an answer to each:

| what                                                                                                                                                                        | 1.0.7                                         | with it                                                                                                                                    |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| **two copies of ts-morph** (27 at the root, for the rule; 28 in the package, for the project), a rule over a file that is read: `d.getType().getFlags() & TypeFlags.String` | refused by name                               | **`0 failing`**                                                                                                                            |
| the same, `s instanceof ClassDeclaration`                                                                                                                                   | finds the class                               | **finds nothing**                                                                                                                          |
| **a file changed between two runs of one process**, with no `resetProjectCache()`: a breach written into it                                                                 | found                                         | **passes**; types, `getSourceFiles()` and texts are the old ones; a node that moved or is new is refused, with a text that names no remedy |
| **pnpm**, `ts-morph` not declared by the project itself, run past pnpm's command shims (`node script.mjs`); the shims set `NODE_PATH`                                       | judged, where the rule is not handed the file | every rule with a function of its own refused                                                                                              |
| a matcher that names a kind, over 550 files, processor time (0.16.0: 6.6 s)                                                                                                 | 3.1 s                                         | 8.2 s                                                                                                                                      |
| a matcher that names no kind (0.16.0: 12.3 s)                                                                                                                               | 6.6 s                                         | 27.1 s                                                                                                                                     |
| `getSourceFiles()` of 551 files, paths only                                                                                                                                 | 0.3 s, 117 MB                                 | 2.5 s, 508 MB                                                                                                                              |

- **Two copies**: ts-morph's own nodes answer their own numbers and classes, so the comparison of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md) and
  [bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md) never sees them. That holds of the one file
  with no view today ([bug 0740](./0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md)); the answer made it every file.
- **A changed file**: the engine reads the disk again for each request; a ts-morph project is made once and kept until
  `resetProjectCache()`. It would have to be kept with the content of the read it was made at, and made again where a call's is another.
- **pnpm**: `ts-morph` is looked for from the project and the working directory. Beside eess-ts itself, third, mends it (tried by the
  review in a copy), and [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) does not say from where ts-morph is loaded.
- It widens what [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) says of when ts-morph is loaded and which TypeScript decides a type (clauses 6 and 10), so it would need an amendment.

The code was `67c77583f` on this fix's branch: the engine looked whether every file has a tree (57 to 65 ms for 773 files) and
sent each element by its span, a matcher's candidate by its place in the walk; both trees handed the same 875,207 nodes.

## Verification

- [x] In a project whose files are all read, the rule above, the list, the base class, the type, and a file changed between two runs of one process, are right: asked of a file with `@typedef` before and after, 2026-12-29.
- [ ] Red test written first, through the public door: the rule above, by a predicate and a condition, and across two functions of one rule.
- [ ] The file with no view is one object from `getSourceFiles()` and in a rule.
- [ ] A base class and a type reached from the file with no view are the objects reached from any other file.
- [ ] The file with no view, changed between two runs of one process, is handed with its new text.
- [ ] None of the seven rows of the table above is worse than on 1.0.7.

Deferred: none
