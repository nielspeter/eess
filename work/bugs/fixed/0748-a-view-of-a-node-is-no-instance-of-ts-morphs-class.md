# Bug 0748: a view of a node is no instance of ts-morph's class, and says so in silence

## Status

- **State:** Fixed — 2026-12-17, on `fix/0748-instanceof`: a view is an instance of the class of the ts-morph
  the rule imports, and the question is refused by name where eess-ts cannot tell which ts-morph that is.
- **Severity:** High — `node instanceof ClassDeclaration` and `node.constructor.name === 'ClassDeclaration'` in a
  custom rule are false for every class, so a rule that selects by one passes over what it forbids, with no
  error. `instanceof` is the ordinary way to narrow a type in TypeScript. ts-morph's own documentation tells
  nodes apart with `Node.isClassDeclaration(node)`, which is answered right.
- **Origin:** self-found · [bug 0743](./0743-a-types-compilertype-answers-undefined-for-its-flags.md)'s list of
  the uses of a view that read no member of it; `constructor`, its enforcement review
- **Reported:** 2026-12-16 · **Fixed:** 2026-12-17

## Symptom

With ts-morph's own nodes each of these is true for a class. With the native view's each is false, with
ts-morph 27 and 28:

- `c instanceof ClassDeclaration`, and so `type instanceof Type`, `project instanceof Project`
- `c.constructor.name === 'ClassDeclaration'`
- `c.constructor === ClassDeclaration`, `type.constructor === Type`

## Reproduction

Over the first statement of a file that declares a class, with the classes imported from `ts-morph`:
each of the above is false, beside `Node.isClassDeclaration(c)`: true.

## Root cause

The view is eess-ts's own class, and eess-ts loads no ts-morph
([bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)), so nothing puts
ts-morph's prototype or constructor behind it. `instanceof` reads only the object's prototype; a proxy can
answer or throw there, but printing, comparing and cloning an object read it too, and it is not told who asks.

## Fix

The design is [spike 0755](../../spikes/0755-can-a-view-be-an-instance-of-ts-morphs-class.md)'s.

- **The guard** (`packages/ts/src/native-guard.ts`), one for each kind of view, answers `getPrototypeOf` and
  `constructor` with ts-morph's own class. Members are still the view's: none of ts-morph's methods answers in its
  place, and what [bug 0743](./0743-a-types-compilertype-answers-undefined-for-its-flags.md) refuses is refused.
- **The class's name** for each kind is in the shape file, generated from ts-morph; a comment node's goes by what
  holds it.
- **Whose class** (`classesLoaded()`, `packages/ts/src/native-readers.ts`): the ts-morph this process has loaded, by the
  rules [bug 0736](./0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
  set for numbers. It loads none, and changes none of ts-morph's classes.
- **A comment range** stands behind no proxy, so that it can be cloned. It has a link in its prototype chain instead.
- **Beside it:** the two stand-ins of a file that bound their `constructor` (`packages/ts/src/native-collect.ts`); a view
  is told by a mark, not by `instanceof NodeView`; and what `asKindOrThrow()` and its siblings throw is an error of ts-morph's class.

**With no ts-morph loaded** nothing is lost: no rule then holds a class to compare with. `constructor` is the view's own
class, one for each of ts-morph's and by its name, so `node.constructor.name` and
`a.constructor === b.constructor` are right. A printer names it so too.

### Where it is refused

Where the process has loaded more than one copy of ts-morph a rule may hold. Two installs of one version are the same
question: their numbers are one, their classes two. An `@ts-morph/common` loaded without the ts-morph that brought it counts as well: a
bundler inlined that one, it was taken out of `require.cache`, or the package was imported by itself, and these look alike. Under the command line the rule file's copy answers, also beside other rule
files with another version. It is refused only where an import brought a copy that no rule file of the run resolves: that import may be the
condition that asks, and answering it by the rule file's copy was measured to be a silent `false`.

**Printers cannot be let through.** `instanceof` hands the guard neither the class nor the asker. Vitest's
`toBeInstanceOf()` asks from the same file as its `toEqual()`, so to let that file through would pass
`expect(node).not.toBeInstanceOf(ClassDeclaration)` in silence. With two copies loaded, of 38 everyday uses
of a view 14 are judged for all five kinds of object, and 24 refused for at least one:

| judged                                                                                                                                                                                                                                          | refused                                                                                                                                                                                                                                      |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `console.log()` and `util.inspect()` of a node, a type, a symbol and a project; template strings, `JSON.stringify()`, `Map`, `Set`, `await`; lodash's `uniq`, `groupBy`, `sortBy`, `flattenDeep`, `filter`, `isEqual` of one with itself; Ramda | Vitest's, Jest's and chai's deep equality and printers, so the message of a failed `expect(node)`; `util.isDeepStrictEqual()` of two; lodash's `isPlainObject`, `cloneDeep`, `isEmpty`; `instanceof Map`; `console.log()` of a comment range |

**How often:** in none of 28 runs over four real installs of a monorepo with 27 and 28 (npm, npm without a root
ts-morph, npm with a tool that has its own, pnpm; Vitest's four pools, `--no-isolate`, each package by itself, and one run of the command line
over both rule files) was a rule refused: each process held one copy. It takes a script or a test that imports both.

### What is not answered

- A ts-morph eess-ts does not see, false in silence: the list in
  [bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md), such as one bundled into the rule's file, or a
  shared condition whose ts-morph another rule file of the run resolves.
- A node of a file the engine builds no view of, where the rule imports another copy than the project's: it is ts-morph's own node, of the
  project's copy, and `instanceof` is false in silence, also with two installs of one version
  ([bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md)).
- `error instanceof InvalidOperationError` with two copies loaded: false. To refuse in place of the error would fail a
  rule that only catches it. Also in [bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md).
- A ts-morph newer than the tested ones that gives a kind of node another class: the view answers with the old one. CI sees it at
  the next pull request.
- `Object.getPrototypeOf(range) === CommentRange.prototype`: false, for the link. `range instanceof CommentRange` is true.
- A copy of a node (lodash's `clone()`) has ts-morph's prototype, so its methods throw, as those of a copied ts-morph node do.
- After `Object.freeze(node)` JavaScript lets the guard name no class, and `instanceof` is refused.

## Verification

- [x] Red test written first: a rule that selects by `instanceof`, and one by `constructor`, through
      `eess-ts check`. `packages/ts/tests/cli/class-of-a-view.test.ts`, committed red over 3b472e6b: 16 of 17, with
      ts-morph 27 and 28, through the built command line and a script that calls `.check()`.
- [x] Against ts-morph's own objects: `it('is ts-morph\'s own answer for every kind of node and every class it exports')`,
      over more than 310 kinds and 500 classes of 27, of 28 and of the installed ts-morph. Once by hand over eess-ts's own source, 874,683 nodes: none
      wrong (the spike).
- [x] What is refused stays refused: 47,529 members of 296 kinds read alike before and after, and
      `packages/ts/tests/core/view-members.test.ts` holds that no method of a view is ts-morph's.
- [x] What a right rule may call: each exported function of 79 libraries, and Node's own, over a node, a type and a
      comment range, 384,867 calls that were not refused before. With one ts-morph loaded none is refused now, but for
      those es-toolkit makes after its own `deepFreeze()` froze the view.
- [x] Each branch broken once and its test seen red: 34 rows. Four were green first: one is pinned, three were branches
      nothing needed, and are deleted.
- [x] Time, alternating, seven runs, the median: eleven members of each of 214,087 nodes 851 ms before and 846 ms after;
      making their views 82 ms and 66 ms, as a kind's views now share one guard; `check:arch` whole, eleven
      runs over one tree, 2,374 ms and 2,400 ms (fastest 2,277 and 2,289).
- [x] No ts-morph is loaded where it was not: `packages/ts/tests/cli/ts-morph-unloaded.test.ts`, and a rule that asks for a
      class with none loaded leaves none.
- [x] The two reviews' findings. With no ts-morph loaded each question looked through every loaded module: 41 to 48 µs at 775 modules,
      469 to 578 at 3,000. The answer now stands until the next call back, under 1 µs from 100 to 3,000 modules, and a ts-morph a condition loads in
      between is looked up by name where the project, the rule file or the working directory resolves it. The refusal says first to
      install one copy. A comment in a class expression, and the error's class with two copies, have a test.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: [bug 0740](../0740-the-nodes-of-a-ts-morph-project-eess-ts-made-answer-another-numbering.md),
[bug 0742](../0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md). Found beside it:
[bug 0757](../0757-a-refusal-caught-inside-identify-is-no-finding.md) and
[bug 0758](../0758-one-shape-file-must-fit-every-ts-morph-version.md).
