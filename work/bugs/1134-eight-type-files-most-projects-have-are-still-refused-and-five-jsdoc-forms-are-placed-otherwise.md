# Bug 1134: eight type files that most projects have are still refused, and five JSDoc forms are placed otherwise than TypeScript places them

## Status

- **State:** Draft. Measured over the type files themselves, one run each; no red test written.
- **Severity:** High, for the first form of the first table and by the measure of [bug 1132](./fixed/1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md): a rule whose own function follows every import is still refused in a project that imports `next` or `next/server`, though the rule and the code are right, and 0.16.0, which read ts-morph's own tree, judged such rules. It fails closed: nothing passes by it. The other two forms were met by no walk over imports, and the second table's answer a wrong span or name to a function that reads a comment's nodes, which no rule of eess's own does: Medium and Low by themselves.
- **Origin:** self-found · the fix of [bug 1132](./fixed/1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md), which looked once over the type files nearly every project has, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

With [bug 1132](./fixed/1132-a-jsdoc-name-that-ends-in-a-dot-refuses-every-rule-whose-function-reaches-the-file.md) fixed, the native view of 1,866
type files was asked for once: `@types/react` 19.3.0 (13 files), `@types/react-dom` 19.3.0 (14), `@types/node` 24.19.5
(72), TypeScript 5.9.3's own `lib` (102) and `next` 16.5.3 (1,665). Eight are refused, by three forms:

| the form                                                                                   | refused as                                                                        | the files                                                                                                   |
| ------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| a backtick after a name: ``{@link KeyObject `KeyObject`}``, ``@param [url] `HTTP` status`` | a JSDoc name followed by what TypeScript's scanner reads as a comment or a string | `@types/node`'s `crypto.d.ts`, `module.d.ts` and `perf_hooks.d.ts`; `next/dist/server/api-utils/index.d.ts` |
| an accessor in an interface: `interface A { get a(): string }`                             | an accessor signature                                                             | `lib.dom.d.ts`, `lib.es2024.arraybuffer.d.ts`, `lib.es2024.sharedmemory.d.ts`                               |
| a name in braces after `@see`: `@see {visitNode}`                                          | a braced JSDoc @see name inside a body                                            | `typescript.d.ts`                                                                                           |

**The first is met by an ordinary walk.** Over a project with one file that imports from `next`, `next/server`,
`next/headers`, `next/navigation` and `next/image`, a predicate that follows every import and re-export was refused after 21
files, at `next/dist/server/api-utils/index.d.ts`. It is the only file of `next`'s 1,665 that is refused. The walk of a
project that imports `react`, `react-dom` and `next/link` is judged. The three files of `@types/node` are reached by no
import of `node:crypto` (`getModuleSpecifierSourceFile()` answers nothing for a module declared by name), and TypeScript's
`lib` files by no import at all.

The second is no JSDoc form, and is refused in a project's own file too.

**Read otherwise, with no refusal.** Of 19 neighbour forms compared with ts-morph's own answers, these differ, as they did
before that fix. Each places a node of the comment, or names it, otherwise:

| the comment                    | ts-morph                                                 | the native view                      |
| ------------------------------ | -------------------------------------------------------- | ------------------------------------ |
| `@see class`, `@see this.name` | a reserved word is no name: a missing one, then the text | the word is the name                 |
| `{@link Foo#default}`          | the member's name is missing                             | the member's name is `default`       |
| `@param label.text[]`          | the name runs to after the `[]`, which are its tokens    | the name ends before the `[]`        |
| `{@link a} {@link b}`          | the text between starts where the second link does       | it starts right after the first link |
| `@extends Base {@link other}`  | the same                                                 | the same                             |

One more, met by review: the last part of `@see name.More` with a no-break space before `More` reads ` More`, the space with
it, where ts-morph reads `More`: the start of a node is looked for byte by byte, and that space is two.

Two more of the 19 are refused by name: `{@link Foo#bar.baz}` and `@see name.#own`.

## Reproduction

The forms of the tables, each in a file of its own, recorded by
`node native/conformance/record/ts-view.mjs --out <cases.json> <folder>` (the oracle is ts-morph) and compared by
`EESS_VIEW_CASES=<cases.json> cargo test -p eess-ts-native --test view_cases -- --nocapture`, which prints each refusal and
each difference.

## Root cause

Not one cause. The refusals are named in `native/crates/eess-ts-native/src/ts_kinds/jsdoc.rs` (the backtick, the braces) and
in the walk of a type's members. The differences are places where the port of TypeScript's JSDoc parser reads a name by
the JSDoc scanner's words where TypeScript asks whether the word is reserved, or ends a node before the tokens after it.

## Fix

Not built. The backtick first, alone: TypeScript's ordinary scanner reads a template there, to its closing backtick, and the
name ends before it. That form is all that keeps `next`'s types and `@types/node`'s from being read whole, and it is an
ordinary thing to write in a link, in a project's own files as well.

## Verification

- [ ] Red test written first: a rule whose own function follows an import into a file with ``{@link Name `Name`}`` is judged, and the walk over `next`'s types above.
- [ ] Recorded cases for each form of both tables, by ts-morph; the recorded view cases that are there are unmoved.
- [ ] The view of each file named above is built and equals ts-morph's.

Deferred: none
