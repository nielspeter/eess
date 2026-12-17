# [Spike 0755](./0755-can-a-view-be-an-instance-of-ts-morphs-class.md): can a view be an instance of ts-morph's class

Run 2026-12-17, time-boxed to two hours (it used about an hour and a quarter of wall clock), on
`spike/0748-instanceof` at 3b472e6b. It answers [bug 0748](../bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md): `node instanceof
ClassDeclaration`, `type instanceof Type`, `node.constructor === ClassDeclaration` and
`node.constructor.name === 'ClassDeclaration'` are false for every view, in silence. The question: can the view
answer them truly, or refuse them by name, without loading ts-morph where it is not loaded, without changing
ts-morph's classes, and without breaking what is right today. Nothing that ships was built: the prototypes are
not committed.

## Method

- **Forms.** _Trap_: the guard each view stands behind (`refusing()`, `packages/ts/src/native-read.ts`) gets a
  `getPrototypeOf` that answers the prototype of the class ts-morph gives a node of that kind, taken from the
  ts-morph the process has loaded (`packages/ts/src/native-readers.ts` finds it), and `constructor` answers the
  same class. _Plain_: no proxy around a node; one ordinary class per kind with every member of ts-morph's
  answered or refusing, and one small proxy under it in the prototype chain that answers `getPrototypeOf`.
  _Throw_: the trap refuses every question. Each was a switch in one build, beside the build of 3b472e6b
  (_base_).
- **The class of a kind** was generated from ts-morph, as `packages/ts/scripts/ts-morph-shape.mjs` generates a
  kind's members: `createWrappedNode()`'s class for each of the 363 kinds. A comment's class is told by its
  parent, as ts-morph tells it.
- **The comparison.** Each view beside ts-morph's own object of the same kind and span, asked `instanceof` with
  every class ts-morph exports (511 in 27.0.2, 512 in 28.0.0), `constructor` and `isPrototypeOf`: every node, its
  type, its symbol, its comment ranges, and the project. Over a fixture of 59 files written for its kinds, with
  27.0.2 and 28.0.0 installed from the registry, and over eess-ts's own source and tests with 27.0.2.
- **Members.** Every member of ts-morph's object, read from one view of each kind, and whether the view has it;
  and ts-morph's own methods called over the view.
- **Libraries.** The harness of [bug 0743](../bugs/fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md),
  recovered from its session: the 79 libraries it installed and Node's own functions, each exported function
  called in nine shapes with a node, a type and a comment range; whether it was refused, threw or answered, and what. Base ran twice, to tell a form's
  differences from a library's own. Nine libraries ran out of their time and are compared as far as they came.
- **Layouts.** 30 ways to load and run a rule, with links to real installs of 27 and 28, as
  [bug 0736](../bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s
  fixture does, and one real pnpm workspace with both. The rule says what `instanceof ClassDeclaration` gives for a
  class.
- **Time.** In one rule, eleven members of each of 214,087 nodes, and the two questions, the builds alternating,
  seven runs of three each.

Linux x64, Node 24.22. Another build ran beside it, on 12 cores; the times in the table were taken last, with
nothing else of this spike running and the load average falling below 9.

## Measured

### Is it true

| form  | fixture, ts-morph 27: wrong of 2,866,199 | fixture, ts-morph 28: wrong of 2,870,272 | eess-ts itself, 874,683 nodes: wrong of 446,963,524 | `Object.getPrototypeOf(node) === C.prototype` |
| ----- | ---------------------------------------- | ---------------------------------------- | --------------------------------------------------- | --------------------------------------------- |
| base  | 51,862                                   | 51,820                                   | not run                                             | false for every view                          |
| trap  | **0**                                    | **0**                                    | **0**                                               | true (not for a comment range)                |
| plain | **0**                                    | **0**                                    | **0**                                               | false for every view                          |

The fixture holds 330 of ts-morph 27's 363 kinds; the rest are trivia, synthetic nodes and kinds no file parses to.
For those, the class of each kind is the same in 27 and 28, all 363, and every one is exported by name. ts-morph's
mixins (`NameableNode` and the like) are functions, not classes: `instanceof` one is false on both sides.
No class of ts-morph defines `Symbol.hasInstance` or `Symbol.toStringTag`.

### Two ts-morphs

One object can be an instance of one copy's classes only: `instanceof` walks a chain by identity, and behind the first
real prototype the chain is ts-morph's own. So where two are loaded, the view has to know whose class the rule holds.

| layout                                                                                                | base  | first reader's class | refuse where two are seen |
| ----------------------------------------------------------------------------------------------------- | ----- | -------------------- | ------------------------- |
| one ts-morph: ES module, CommonJS, TypeScript, command line, jiti, tsx, Bun, Jest, Vitest (two pools) | false | true                 | true                      |
| one, loaded inside the condition                                                                      | false | true                 | true                      |
| a rule that read `project()._project`: its elements are then ts-morph's own nodes                     | true  | true                 | true                      |
| no ts-morph loaded: `constructor.name`                                                                | false | true                 | true                      |
| root 27, package 28, the rule in either, only its own loaded                                          | false | true                 | true                      |
| two rule files in one run of the command line, 27 and 28                                              | false | true                 | true                      |
| both loaded, a rule run by `.check()`                                                                 | false | **false**            | refused                   |
| a tool with its own 28 whose condition asks, under the command line                                   | false | **false**            | refused                   |
| the same run, the rule file's own question                                                            | false | true                 | refused, though right     |
| two installs of one version, the second the rule's                                                    | false | **false**            | refused                   |
| ts-morph inlined by Vitest (`deps.inline`), or taken out of `require.cache`                           | false | **false**            | refused                   |
| an imported condition whose ts-morph another rule file of the run resolves                            | false | **false**            | **false**                 |
| ts-morph bundled into the rule's own file                                                             | false | **false**            | **false**                 |

An inlined ts-morph is not in `require.cache`, but its `@ts-morph/common` is, with no ts-morph that brought it: that
is how it is seen. Reading the call site was tried too: it answered each of the both-loaded layouts right, except a
helper that is handed the rule's class (`isA(c, C)`), which it answered false in silence. It names the file that asks,
not the one whose class is asked for, as
[bug 0736](../bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
found for numbers.

### Who else asks for the prototype

`instanceof`, `isPrototypeOf`, `Object.getPrototypeOf()`, `__proto__` and `for…in` reach the trap, and nothing in it
tells them apart, nor which class is asked for. `util.inspect`, `JSON.stringify`, `structuredClone`, a spread, `in`,
a member read, `Array.isArray` and `Object.prototype.toString` do not. Vitest's and Jest's printers read
`constructor.name`.

| over 80 libraries, against base                        | trap             | plain            | throw                    | trap, two ts-morphs loaded, refused |
| ------------------------------------------------------ | ---------------- | ---------------- | ------------------------ | ----------------------------------- |
| calls compared that base made without a refusal        | 385,069          | 384,860          | 385,739                  | 385,101                             |
| newly refused                                          | **0**            | **0**            | **20,424**, 62 libraries | **34,676** (9.0%), 68 libraries     |
| throw after es-toolkit's `deepFreeze()` froze the view | 1,109            | 553 (types only) |                          |                                     |
| a copy of the view whose methods no longer answer      | 190, 9 libraries | 110 (types only) |                          |                                     |

693 calls answered two ways between two runs of base. What is left of the trap's differences is the name a library prints
(`ClassDeclaration` where it printed `made`), random answers (`shuffle`, `sample`), and zod's utilities, which define
members on an object's prototype: over a view they now define them on ts-morph's class, as they do over ts-morph's own
node. The plain form's types were still behind a proxy, which is where its two differences come from.

### What else changes

| behaviour                                                                                    | base    | trap                                             | plain              | ts-morph's own       |
| -------------------------------------------------------------------------------------------- | ------- | ------------------------------------------------ | ------------------ | -------------------- |
| every member read, and `in`, of one node of each of 296 kinds (47,529)                       |         | identical                                        | identical          |                      |
| a method of ts-morph's handed out by a view                                                  | none    | none                                             | none               |                      |
| a copy made with `Object.create(Object.getPrototypeOf(n))` (lodash's `clone`), then a method | answers | throws a `TypeError`                             | answers            | throws a `TypeError` |
| `Object.freeze(n)`, then `instanceof` anything                                               | false   | throws; a proxy may not answer another prototype | true               | true                 |
| `util.inspect(n)` names it                                                                   | `made`  | `NodeView`                                       | `ClassDeclaration` | `ClassDeclaration`   |
| `structuredClone(n)`                                                                         | throws  | throws                                           | throws             | throws               |

Calling ts-morph's own methods over a view (`ClassDeclaration.prototype.getKind.call(n)`), which a rule can do today
as well: of 12,247 calls, 9,564 are refused by name, 2,441 throw, and 242 give the answer ts-morph's own object gives. None
gives another. These were the `get`, `is` and `has` methods that take no argument: the review of
[bug 0748](../bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md) called every one that changes nothing and found one
wrong, `forEachDescendantAsArray` over a `SyntaxList`, which the view itself refuses.

### Time

Milliseconds over 214,087 nodes, the median of seven (fastest):

|                             | base      | trap      | plain   | trap, no ts-morph loaded |
| --------------------------- | --------- | --------- | ------- | ------------------------ |
| eleven members of each node | 790 (778) | 794 (771) | 85 (78) | 798 (774)                |
| making each node's view     | 86 (81)   | 149 (136) | 60 (59) | 188 (182)                |
| `node instanceof C`         | 15 (15)   | 46 (42)   | 36 (33) | 292 (282)                |
| `node.constructor === C`    | 13 (13)   | 55 (53)   | 27 (24) | 316 (287)                |

The trap adds 0.3 µs to making a view, for a function more per node. With no ts-morph loaded, each question looks through
the loaded modules again (1.4 µs), so that one loaded inside the condition is found.

### The suites

eess-ts's suite, 3,767 tests, with the form in and the tests of the view's own classes told by a brand instead of
`instanceof NodeView`: green on ts-morph 27 and 28 for the recommended form, all 3,767 (266 and 194 s). An earlier run of it
failed three tests of [bug 0736](../bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
through a mistake of the prototype (the project's `constructor` was read when its view was made, not when it was
asked), so those tests hold where the refusal may not reach. The plain form fails one test by design, that a node
stands behind a proxy.

## Findings

1. **The view can answer truly.** Where one ts-morph is loaded, the class a kind has in it is known, and the answers
   are ts-morph's own for every kind, class and version measured.
2. **Nothing is lost where none is loaded**, and the claim holds: there is then no class to ask about.
   `constructor.name` still needs an answer, and a stand-in class of the right name from the shape file gives it;
   `===` with any class of the rule's is then rightly false.
3. **It cannot always refuse instead.** The question looks the same from a rule, a comparer and a clone. Refusing it
   everywhere refuses 20,424 library calls that 3b472e6b answers, in 62 of 80 libraries.
4. **Where two ts-morphs are seen, only a refusal is honest.** Choosing one leaves four silent layouts. The refusal
   names the remedy: `Node.isClassDeclaration(node)`, or a process per ts-morph. Its cost: in such a process 9% of the
   library calls measured over a view are refused, though they were right. That is wider than [bug 0736](../bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s
   refusal: two installs of one version number alike, and are still two sets of classes.
5. **The rule's source cannot decide it.** The question is as often in a function the condition calls, which its text
   does not show; `instanceof` in a rule is as often about an error. [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
   clause 6 never guesses from a function's text. Reasoned, not measured.
6. **ts-morph's methods do not answer in the view's place.** Members are still read off the view; only the prototype
   question is answered from ts-morph. The refusals of
   [bug 0743](../bugs/fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md) are unchanged.
7. **The guards are three, not one.** A file `getSourceFiles()` hands out before its view is asked, and a file the
   engine builds no view of, each stand behind a proxy of their own (`packages/ts/src/native-collect.ts`), which binds
   every function it answers: their `constructor` is a bound function, equal to no class, also for ts-morph's own file.
8. **eess-ts asks itself.** Its own `v instanceof NodeView` (eight places) has to become a brand, since the view's
   prototype is no longer its own.
9. **An error has the same defect.** `asKindOrThrow()` throws eess-ts's own `InvalidOperationError`, so
   `error instanceof InvalidOperationError` with ts-morph's is false. The loaded ts-morph's class can be thrown
   instead.
10. **A proxy costs most of a member read.** The plain form reads members nine times faster. It is not chosen here
    (below), and is worth a record of its own.

## Recommended

**The trap, answered from the one ts-morph that is loaded, refused by name where more than one is seen.**

- `refusing()` takes the object's class name, and answers `getPrototypeOf` with that class's prototype in the loaded
  ts-morph; `constructor`, on the view's own classes, answers the class, or a stand-in of its name where none is loaded.
  For `Type`, `TypeParameter`, `Symbol`, `Project` and the nodes. A comment range, which stands behind no proxy so that
  it can be cloned, gets a link in its prototype chain instead.
- The shape file gets each kind's class name, from the same generator, held by the same test on 27 and 28.
- Which ts-morph: `native-readers.ts`'s readers that are loaded; where the caller loaded none, the one eess-ts loaded
  for `_project`. More than one, or a `@ts-morph/common` that no loaded ts-morph brought, is refused, with both folders
  and the remedy in the message.
- After `Object.freeze(node)` the question is refused by name instead of JavaScript's own `TypeError`.
- Findings 7, 8 and 9 in the same change, the guide's paragraph rewritten, and a row in
  [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s Enforcement table for
  clause 6.

Why not the plain form: `Object.getPrototypeOf(node) === ClassDeclaration.prototype` stays false in silence, the
defect again in a rarer spelling, while what the trap breaks, a copy's methods and a frozen view, is loud. It also replaces the guard every custom rule
reads through. It is faster and cleaner to copy and freeze, so it is the form to weigh if the cost of a member read
becomes the question.

**What stays wrong in silence:** a ts-morph bundled into the rule's file, and an imported condition whose ts-morph
another rule file of the run resolves. Both are already
[bug 0742](../bugs/0742-a-constant-of-a-ts-morph-eess-ts-does-not-see-is-compared-in-silence.md)'s for numbers. Two more are narrow:
where the elements are ts-morph's own nodes (a file the engine builds no view of, or a rule that read
`project()._project`), they are instances of the project's ts-morph's classes and of no other copy's; and
`Object.getPrototypeOf(range) === CommentRange.prototype` for a comment range.

**What an adopter sees.** A rule that selects by `instanceof` or `constructor` starts to find what it forbids, so a
green build can turn red. A process with two ts-morphs that asks a view for its prototype, in a rule or in a library the
rule calls, is refused where it was answered. A frozen view, and a method of a lodash copy of one, throw. Nothing else
measured changes.

**Size.** About 200 lines of source in eight files and the shape file's generator, a generated table of 209 names, and tests: the comparison above as a
test on 27 and 28, the layouts beside those of
[bug 0736](../bugs/fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md),
and a red rule through `eess-ts check`. Risk: medium, as every custom rule's views pass through the guard; the
member reads are measured identical.

**Decision** (2026-12-17): the trap, answered from the one ts-morph the rule can hold and refused where more than one is
seen. **Built** the same day in [bug 0748](../bugs/fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md),
where a kind's views share one guard, so making a view costs less than before, not more. The plain form is
[plan 0756](../plans/0756-ts-a-view-read-without-a-proxy.md).

## Not measured

- Windows and macOS; a project of more than 874,683 nodes; ts-morph below 27.
- The base's answers over eess-ts's own source (the form's are zero wrong).
- How often adopters' rules use `instanceof`, or run with two ts-morphs loaded.
- Each library's answer against ts-morph's own object, only against 3b472e6b's.
- The recommended form over the libraries with one ts-morph: the trap that answers from the first ts-morph ran there, which
  differs from it only where two are seen and after a freeze.
- Throwing the loaded ts-morph's own error class (finding 9): not built.
