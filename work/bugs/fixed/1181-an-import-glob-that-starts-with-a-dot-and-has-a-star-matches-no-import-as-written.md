# Bug 1181: `notImportFrom('./a*')` finds no import written `./a.css`, and says nothing

## Status

- **State:** Fixed — 2026-12-29, on `a-path-glob-finds-every-relative-import`: a rule that passes for this reason alone says so, and says what to write.
- **Severity:** High. **A false green, in released code**, in every version: a rule that forbids an import by such a glob passes, and nothing says that the glob can match no import.
- **Origin:** self-found · a test of imports with a query, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

As it was in 0.16.0 and in 1.0.0 to 1.2.0. An import that leads to no source file was known by its text alone. `src/none.ts` holds `import './a.css'`, `src/up.ts` holds `import '../gone/a.css'`:

| the rule on the file                | the glob      | finds the import | said          |
| ----------------------------------- | ------------- | ---------------- | ------------- |
| `notImportFrom`                     | `./a.css`     | yes              | red           |
| `notImportFrom`                     | `./a*`        | **no**           | **green**     |
| `notImportFrom`                     | `./*`, `./**` | **no**           | **green**     |
| `notImportFrom`                     | `./{a,b}.css` | **no**           | **green**     |
| `notImportFrom`                     | `{./a*,x}`    | yes              | red           |
| `notImportFrom`, in `src/up.ts`     | `../gone/*`   | yes              | red           |
| `onlyImportFrom`                    | `./a*`        | **no**           | **false red** |
| `.that().importFrom(…)` as a filter | `./a*`        | **no**           | selects none  |

The same for an import with a query, which is known by its text too: `./w*` on `./w?worker`.

**An import that leads to a file is missed as well**, which is nearly every import. It is known by its path, not by its text, so `./a*` and `../a*` do not find `./a.js` or `../a.js` from `src/`, and `./a.js` in full does not
find it either. A `./` glob finds one only where it happens to fit from the project's root: `./src/w*` finds `src/w.ts`.

## Root cause

By the answers: a leading `./` is taken off the glob, not off the text it is asked of. So `./a*` means `a*`, which holds for a path from the root and never for a text that starts with `./`. A glob with
no star is compared whole first, and `./a.css` is equal. In a glob for a file (`resideInFile('./src/*')`) the same `./` is a fault that is told (`text_fault`, `native/crates/eess-ts-native/src/eval.rs`); in one for an
import it is not.

## Fix

**Decided: such a glob matches as it did, and a rule that passes because of it says so.** Each glob of an import that starts with `./` or `../` is asked a second time by the text, as both are written.
Where an import, or a module, passes the rule and would not pass then, the rule has a configuration finding: it names the import, where it leads, how many are passed over, and the glob to write. One for each glob; no comment and no baseline takes it away ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)).

Measured first, on 40,695 relative imports in 121 projects at hand, of which 99 % lead to a file. For each distinct target, the glob a person would write to forbid it (`./name*`, `../name*`) was asked of the import it was written for:

| what is done with the glob                                                 | `./name*`, leads to a file | `./name*`, by text | `../name*`, leads to a file | `../name*`, by text | silent |
| -------------------------------------------------------------------------- | -------------------------- | ------------------ | --------------------------- | ------------------- | ------ |
| as it was                                                                  | 62 of 5,354                | 0 of 102           | 0 of 6,682                  | 112 of 112          | 99 %   |
| **A.** asked of the text as both are written, where only the text is known | 62                         | 102                | 0                           | 112                 | 98 %   |
| **A2.** the same for an import that leads to a file                        | 5,354                      | 102                | 6,682                       | 112                 | none   |
| **B.** refused, as a glob for a file is                                    | told                       | told               | told                        | told                | none   |

- **A** leaves the silence where nearly all imports are.
- **A2** makes a glob mean something else in each folder: in a sample of 684 such globs, 17 also found an import of another file with the same text.
- **B** also refuses what works, `./a.css` in full and `../gone/*`: a run that is rightly green would turn red.
- What was built is A2 as the diagnosis and not as the answer. Only a run that is wrongly green turns red.

It is told by the rule's answer and not by the glob's, so nothing is said:

- where another glob of the rule answers for the import: `onlyImportFrom('./x*', '**/src/**')`, or a list that holds `./x*` and `**/x*`;
- where the module is not one the rule is about, by its other predicates. One written by hand is asked first, of the modules that reach it by the path and of those that reach it by the text: the finding hangs on its answer, and the first version of this fix took an unanswered one for true, which made `that().satisfy(inApp).and().importFrom('./legacy*')` red for a module `inApp` leaves out;
- where the rule reports the import already. `onlyImportFrom('./x*')` and `dependOn('./x*')` do, and that finding's `Fix:` line says what to write. A second finding, which no baseline holds, would have turned a run red that was not green by this fault.

A list shared by many packages, where `./x*` is meant for one, is told in each package that imports `./x…` and passes, for the rule says that of each; `**/x*` says it of all of them.

**The glob to write** is `**/x*`, and `src/ui/x*` for the folder of the module the finding names. Each is offered only if it matches that import: `./x.js` becomes `**/x.ts`, `./widgets` becomes `**/widgets/index.ts`, and a file of another package is named from the repository's root.
For a glob with no name in it, `./*` or `./*.js`, only the second is offered: `**/*` would match every import there is. [Bug 1189](./1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) was mended first, for an import of a stylesheet had no other glob.

The code is `native/crates/eess-ts-native/src/eval/by_text.rs`. The predicates are read by the text in the one reader that reads them by the path (`judge/host_order.rs`).

**Known limits.** A glob whose `./` stands in braces (`{./a*,x}`) is not told, nor one of dots alone (`.`, `..`): [bug 1194](../1194-an-import-glob-of-dots-alone-is-silent.md). `./*.css` is not told of `./a.css?raw`, whose text ends otherwise. And `./x*` still finds what it happens to fit from the project's root, `x…` there and a package of that name.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-glob-with-a-dot-is-told.test.ts`: each glob to write is told, and finds what was passed over; every step that reads imports; the five ways in which nothing is to be said; a predicate written by hand before and after the glob, in `and()` and in `not(or())`, that leaves the module out, takes it in, or cannot judge it; and the `Fix:` line of a finding that is there already.
- [x] Asked of real imports: 250 of them in 73 projects at hand, each forbidden by four globs (`./name*`, the text in full, `./*`, `./**`, and the same with `../`). Of the 1,000 rules 876 say what to write, 124 find an import as it was, and none is silent. Every glob they say to write finds the import they name.
- [x] A test held the silence as a fact, that `../services/*` finds no `../services/helper.js` (`packages/ts/tests/conditions/bare-package-imports.test.ts`), so that the fault "stays diagnosable". It says both now: no finding of the import, and one of the rule. Its recorded case is the one answer of the recorded cases that differs, and is pinned as decided.
- [x] The rule files at hand that hold such a glob: none of 49, with 154 import globs.

Deferred: none
