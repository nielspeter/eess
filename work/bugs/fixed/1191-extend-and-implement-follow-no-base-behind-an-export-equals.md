# Bug 1191: `extend()` and `implement()` follow no base behind an `export =` or in a namespace

## Status

- **State:** Fixed — 2026-12-30, on `what-export-equals-names-is-exported`: a base is followed through what each name of a file leads to.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: `extend('Component')` finds no class that extends `React.PureComponent`, in every project with React's types.
- **Origin:** the review of [bug 1180](./1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-30

## Symptom

`@types/react` ends in `export = React`. With `classes(p).that().extend('Component').should().notExist()`:

| the class                                                                | 0.16.0 | 1.2.0    |
| ------------------------------------------------------------------------ | ------ | -------- |
| `import { PureComponent } from 'react'`, `class A extends PureComponent` | found  | **none** |
| `import React from 'react'`, `class A extends React.PureComponent`       | found  | **none** |
| `import * as React from 'react'`, `class A extends React.PureComponent`  | found  | **none** |
| `import { Component as Base } from 'react'`, `class A extends Base`      | found  | **none** |

`extend('PureComponent')` misses the second and the third class too, though the base is written there: the text of the clause is `React.PureComponent`. `implement()` is the same, for `React.ComponentLifecycle` and for the interfaces it
extends. [ADR-017](../../../adr/017-a-heritage-predicate-names-a-relation-not-a-clause.md) says that a base counts at any depth.

In a project's own files the same holds of a base behind `export = Base`, of one in a namespace (`N.Base`), and of one by a name that is another name (`const X = n.Base`, `import X = n.Base`, `const { Base: X } = await import('./n')`).
What a CommonJS file exports was lost too, and still is: [bug 1197](../1197-extend-and-implement-follow-no-base-behind-an-object-or-a-commonjs-export.md).

A rule that forbids such a class was green. A rule that asks for the base (`.should().extend('Component')`) reported a class that has it.

## Reach

Every project that has a class over React's types. Among the classes at hand it is small: in 25 projects with 871 configurations, 1,386 pairs of a class and a name it reaches, one was missed. Libraries write it more: in 424 installed
declaration files with such classes, 2,198 of 5,154 pairs were missed.

## Root cause

`World::exported` (`native/crates/eess-ts-native/src/rest.rs`) looked a name up in what a file's `export` declarations write, and in nothing else. [Bug 1180](./1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md)
gave the rules on exports one reader for the other forms, and the walk over the bases did not ask it. A dotted name was followed only from an `import * as`, one step, and a type inside a namespace was in no table.

## Fix

- The reader of a file says what each of its names leads to (`native/crates/eess-ts-native/src/reader/leads.rs`): a name that is another name, what a namespace exports (the reader of
  [bug 1186](./1186-the-names-a-commonjs-module-exports-are-not-counted.md), used for every namespace now), and what `export =` names. No object is read, and in a JavaScript file no constant and no `module.exports`: [bug 1197](../1197-extend-and-implement-follow-no-base-behind-an-object-or-a-commonjs-export.md).
- One walk reads them (`native/crates/eess-ts-native/src/rest/followed.rs`), from a clause to a declaration, for `extend()` and `implement()`. It goes by the declaration and not by its name: two classes of one name in
  two namespaces are two.
- A type and a value may have one name (`interface X {}` beside `const X = Base`). A name is asked as what it stands for: as a value after the `extends` of a class, as a type after `implements`, after the `extends` of an interface and in the type
  of a property, which `noAnyProperties()` reads. A `const` is no type.
- What names lead to is a graph, and the walk asks what can be reached in it: it holds a list of what is still to be asked, asks nothing twice, and has no depth. So files that hand each other on end by themselves, and what is met on a long
  way is not lost to a shorter one. The order is TypeScript's: what a module has itself, then the first `export *` that has the name. An `export *` hands on nothing of what an `export =` names (TypeScript's error 2498), so the next one is asked.
- A path that would grow without end (two files that each import a member of a member of the other) is known by what was asked already, and has no answer, as in TypeScript. What is left is bounded: after 200,000 names, or on a path of over 1,000 names, the rule
  is refused, and the refusal names the files that took the most ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). It is refused at each door: a verdict, `subjects()`, `select()`, `examinedUnits()`, the presets and the doctor.
- What a module answered, and the base of a class, are kept while a rule is judged.
- An alias of a type is followed to the type also where it has type arguments (`type FC<P> = FunctionComponent<P>`) and where it is an `import('./n').Props`.

`noUnusedExports()`, `haveMaxExports()` and `exportSymbolNamed()` see two more names by it, both from the table of [bug 1188](../1188-the-rules-on-exports-miss-what-export-equals-names-beside-a-namespace.md): the `M` of
`declare namespace N.M` and an `export import z = N.a`, in a namespace that `export =` names.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-base-behind-export-equals-is-followed.test.ts`, 63 tests. 36 forms stand on disk and in memory beside ts-morph's `getBaseClass()` and the type of each `implements` clause, then rings of files,
      and the types of React themselves where `EESS_TYPES_ROOT` names them. Run on the engine before the fix, 39 of the first 59 are red: 33 by an answer or a crash, and six rings and graphs that had not ended after 25 seconds. Of the other 20, nine say what is not followed, and four what an `export *` leaves to the next.
- [x] Six reviews. The second found rings of files that did not end, and a value read for the type of the same name. The third found that the mend lost a base first met at the end of a long way, which 1.2.0 found, so the walk was written anew. The fourth and the
      fifth found bases that a class has not, behind objects. That part was taken out again, and [bug 1197](../1197-extend-and-implement-follow-no-base-behind-an-object-or-a-commonjs-export.md) tells what was tried.
- [x] 32 breaks of the new code, one at a time, each asked of the tests, and all are red: what is read of a name, a namespace, a pattern and an `export =`, the value and the type of one name, what is remembered and what is kept, the order, both bounds and the refusal. Two were green at first, and
      have a form now: a name that is only a type is no answer where a class is asked for, and an `export *` beside an `export =` is not asked for a name that the `export =` has. The engine was right in both, beside TypeScript. TypeScript rejects every file of the second kind (error 2309); the guard stays, for with it the answer there is TypeScript's.
- [x] The last review found one form more: in a namespace of several blocks, a name that another block exports was read as the file's own name where the file has one too. 1.3.0 has it right. It is mended, with a red test for a value and for a type.
- [x] Barrels made at random, beside ts-morph's `getBaseClass()`: 200 graphs in the test, and 12,000 by hand, 108,000 questions. No base is missed and none is another. In 179 answers a base is found where TypeScript reports a circular alias and has none: it follows one `export *` while it
      compares two that give one name.
- [x] Beside 1.3.0, whose own engine answered: 85 forms of an object or a CommonJS export, 372 pairs of a class and a name in 2,357 JavaScript files, and 288 questions over seven small projects in four settings. No base that 1.3.0 finds is lost. Of the 288, 84 differed from 0.16.0 before and 14 do now: four by what a CommonJS file exports ([bug 1197](../1197-extend-and-implement-follow-no-base-behind-an-object-or-a-commonjs-export.md)), eight by
      the rarer forms of [bug 1192](../1192-extend-and-implement-follow-no-base-from-a-declared-module-or-a-global.md) and a member of an object, and two that find classes over React which 0.16.0 misses without `esModuleInterop`.
      In two forms of an `export *` 1.3.0 finds a base and this does not, and TypeScript has none: the first star has the name, with something that is no class.
- [x] The 424 declaration files: 2,198 pairs missed before, 34 now, all by [bug 1192](../1192-extend-and-implement-follow-no-base-from-a-declared-module-or-a-global.md). None is selected that 0.16.0 does not select. (Without `esModuleInterop`,
      `import React from 'react'` is an error of TypeScript, and the classes over it are found all the same.)
- [x] Time and memory, each measured before and after with an optimised engine and seven names asked:

      | the project                                                              | before        | after         |
      | ------------------------------------------------------------------------ | ------------- | ------------- |
      | one file over `@types/react` and `@types/node`                            | 40 ms, 85 MB  | 40 ms, 87 MB  |
      | 4,000 React classes, names that none has (the walk alone)                 | 1.9 s, 152 MB | 2.2 s, 158 MB |
      | the same, names that all have: 12,000 findings where there were none      | 1.8 s, 151 MB | 2.2 s, 187 MB |
      | 8,000 classes, fifty deep behind barrels, ten names: 16,000 findings more | 2.5 s, 166 MB | 1.8 s, 192 MB |
      | the largest project at hand, 2,934 files, two such classes                | 1.1 s, 190 MB | 1.2 s, 192 MB |

      The machine was busy, so each pair was run in turns, three times; the middle one stands here.
      They are of the walk when it still followed objects. With the final code the fourth was run again, twice, on a busier machine: 5.7 and 5.5 s before, 4.2 and 3.6 s after, with 191 MB.

Deferred: none
