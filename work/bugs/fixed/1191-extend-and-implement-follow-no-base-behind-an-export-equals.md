# Bug 1191: `extend()` and `implement()` follow no base behind an `export =`, a `module.exports` or a namespace

## Status

- **State:** Fixed — 2026-12-29, on `what-export-equals-names-is-exported`: a base is followed through what each name of a file leads to.
- **Severity:** High. **A false green, in released code**, in eess-ts since 1.0.0: `extend('Component')` finds no class that extends `React.PureComponent`, in every project with React's types.
- **Origin:** the review of [bug 1180](./1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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

In a project's own files the same holds of a base behind `module.exports = { Base }`, `module.exports = Base`, `exports.Base = Base` or `export = Base`, of one in a namespace (`N.Base`), and of one by a name that is another name
(`const X = n.Base`, `import X = n.Base`, `const { Base: X } = await import('./n')`).

A rule that forbids such a class was green. A rule that asks for the base (`.should().extend('Component')`) reported a class that has it.

## Reach

Every project that has a class over React's types. Among the classes at hand it is small: in 25 projects with 871 configurations, 1,386 pairs of a class and a name it reaches, one was missed. Libraries write it more: in 424 installed
declaration files with such classes, 2,198 of 5,154 pairs were missed.

## Root cause

`World::exported` (`native/crates/eess-ts-native/src/rest.rs`) looked a name up in what a file's `export` declarations write, and in nothing else. [Bug 1180](./1180-what-export-equals-or-module-exports-names-is-told-as-not-exported.md)
gave the rules on exports one reader for the other forms, and the walk over the bases did not ask it. A dotted name was followed only from an `import * as`, one step, and a type inside a namespace was in no table.

## Fix

- The reader of a file says what each of its names leads to (`native/crates/eess-ts-native/src/reader/leads.rs`): a name that is another name, what a namespace exports (the reader of
  [bug 1186](./1186-the-names-a-commonjs-module-exports-are-not-counted.md), used for every namespace now), what `export =` or `module.exports` is, and what a CommonJS module hands out by name.
- One walk reads them (`native/crates/eess-ts-native/src/rest/followed.rs`), from a clause to a declaration, for `extend()` and `implement()`. It goes by the declaration and not by its name: two classes of one name in
  two namespaces are two.
- A default import of a CommonJS module is the whole module under `esModuleInterop`, unless the module says `__esModule`, as TypeScript has it.
- A type and a value may have one name (`interface X {}` beside `const X = Base`). A name is asked as what it stands for: as a value after the `extends` of a class, as a type after `implements`, after the `extends` of an interface and in the type
  of a property, which `noAnyProperties()` reads. A `const` is no type.
- What names lead to is a graph, and the walk asks what can be reached in it: it holds a list of what is still to be asked, asks nothing twice, and has no depth. So files that hand each other on end by themselves, and what is met on a long
  way is not lost to a shorter one. The order is TypeScript's: what a module has itself, then the first `export *` that has the name.
- A name that would grow without end (two files that each spread a member of the other) is known by what is being asked already, and has no answer, as in TypeScript. What no order bounds is the number of ways: after 200,000 names the rule is
  refused, and the refusal names the files that took the most ([ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). It is refused at each door: a verdict, `subjects()`, `select()`, `examinedUnits()`, the
  presets and the doctor.
- What a module answered, and the base of a class, are kept while a rule is judged.
- An alias of a type is followed to the type also where it has type arguments (`type FC<P> = FunctionComponent<P>`) and where it is an `import('./n').Props`.

`noUnusedExports()`, `haveMaxExports()` and `exportSymbolNamed()` see two more names by it, both from the table of [bug 1188](../1188-the-rules-on-exports-miss-what-export-equals-names-beside-a-namespace.md): the `M` of
`declare namespace N.M` and an `export import z = N.a`, in a namespace that `export =` names.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-base-behind-export-equals-is-followed.test.ts`, 42 forms on disk and in memory beside ts-morph's `getBaseClass()` and the type of each `implements` clause, and the
      types of React themselves where `EESS_TYPES_ROOT` names them. 43 of its 45 tests failed before; one of the other two says that a class the namespace does not export is no base.
- [x] Twelve breaks of the new code, each built and asked of the test: the value a module is, a default import, an `export * as`, a name handed out, a spread, a name that is another, an alias of a type, a second block of a namespace, a type
      inside a namespace, `typeof`, an `import()` and the members of an object. Each is red by a form of its own.
- [x] After the second review, which found two faults in the first version of this fix, 13 tests more: a type and a value of one name in six forms, the same in `noAnyProperties()`, what a `require()` gives as a type, and five rings of files that lead to each other, each in a process
      of its own. All but the `require()` were red on that version, the rings stopped after 25 seconds, and each answers in milliseconds now. How many steps a ring takes is counted in
      `native/crates/eess-ts-native/src/rest/followed.rs`. The rings of `export *` did not end in 1.2.0 either, and `type P = P2` beside `type P2 = P` ended the process there.
- [x] The third review found that the mend of the second lost a base that was first met at the end of a long way: seven barrels that hand on each other, or a barrel of twelve files with one more behind it. 1.2.0 found both. So the walk was
      written anew. 15 tests more, ten of them red on the version before: six ways through many files with the class behind the last of them (a ring of forty barrels and a chain of three hundred among them), a line of 90 classes, a base that is not found out, and 200 graphs
      of barrels made at random, whose every answer is the one of ts-morph's `getBaseClass()`. Six forms hold guards of the walk that no test asked for.
- [x] The same with 12,000 graphs and 108,000 questions: no base missed. In 88 answers a base is found where TypeScript reports a circular alias and has none: it follows one `export *` while it compares two that give one name.
- [x] Twenty-one breaks of the walk as it is now, each red by a test; in two of them the run does not end.
- [x] 61 forms beside 0.16.0: 56 differed before, and five do now, all by a base that stands in no module of its own: [bug 1192](../1192-extend-and-implement-follow-no-base-from-a-declared-module-or-a-global.md).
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

Deferred: none
