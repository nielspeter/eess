# Bug 1168: a stylesheet or a text file imported with a query is judged as a source file of the project

## Status

- **State:** Fixed — 2026-12-29, on `ts-after-120`: an import with a query leads where the same import leads without it.
- **Severity:** High, raised from Medium at the fix. A false red: a rule over `modules()` named files that are no code. And **two false greens, in released code** (1.0.0 to 1.2.0): `notImportFrom('./w?worker')` found nothing, and under `node16` and `nodenext` a file imported only with a query was judged by no rule.
- **Origin:** self-found · the refusal of [bug 1163](./1163-a-file-with-a-syntax-error-is-passed-over-whole-and-nothing-says-so.md), which named a stylesheet in one of 352 tsconfigs, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`src/uses.ts`, as a project built by Vite writes it, named by the tsconfig alone (`bundler`):

```ts
import a from './a.css?raw'
import './b.css'
import c from './c.svg?url'
import t from './t.txt?raw'
import w from './w?worker'
```

`t.txt` and `w.ts` hold `eval("1")`.

| asked                                                | 0.16.0    | 1.0.0 to 1.2.0                               | now               |
| ---------------------------------------------------- | --------- | -------------------------------------------- | ----------------- |
| the files of `modules(p)`                            | `uses.ts` | `uses.ts`, `a.css`, `c.svg`, `t.txt`, `w.ts` | `uses.ts`, `w.ts` |
| `modules(p).should().resideInFile('**/*.ts')`        | green     | **red**, three findings                      | green             |
| `modules(p).should().notContain(call('eval'))` finds | nothing   | `w.ts` **and `t.txt`**                       | `w.ts`            |
| `modules(p).should().notImportFrom('./w?worker')`    | red       | **green**                                    | red               |
| `modules(p).should().notImportFrom('**/w.ts')`       | green     | red                                          | red               |
| under `node16`, `./w.js?worker`: is `w.ts` judged    | no        | **no**                                       | yes               |

`b.css`, imported with no query, is no file of the project.

## Root cause

The engine asks a bundler's resolver (`oxc_resolver`), which drops the query of `./a.css?raw` and answers with the file `a.css`. Its answer says that it dropped something, and no one asked.
The steps round it, which know that TypeScript follows no `./a.css`, saw a name that ends in `.css?raw` and let it by. Under `node16` and `nodenext` the engine follows TypeScript's own steps, which look for a file called `w.js?worker`.

An import that leads to a file is matched by that file's path, and by its text only where the text is no path. `./w?worker` was taken for a path.

## Fix

**Decided: an import with a query, or a fragment, leads where the same import leads without it.** To TypeScript the mark is a letter of the name, so 0.16.0 followed none, not a worker either. That is a dependency all the same: the bundler runs `w.ts`, and a layer that may not import `./db/w` may not import `./db/w?worker`.
Following TypeScript to the letter would have mended the stylesheet and made such a finding go quiet. In 15,211 sources of projects at hand four such imports lead to a file: a stylesheet with `?raw`, a source of the project's own with `?locations`, and two files of packages, with `?worker` and `?url`.

- `resolve_through` (`native/crates/eess-ts-native/src/project.rs`) asks for the whole name first (`./C#/named` is a file in a folder with a `#`), and where that leads nowhere for the name before the mark, by every step an import without one takes.
- `as_written` beside it is the one place that asks the resolver, and what the resolver found by dropping something is no answer there. Fourteen places asked it before, each for itself; clippy refuses the resolver's own method everywhere else now.
- `import_names` (`eval.rs`) gives a rule the text of such an import beside its path, for a `#` as for a `?`: under `node16` and `classic` such a name led nowhere before, and so was known by its text.
- A rule on types is refused where the project has a file that TypeScript's program lacks. It was so under `bundler` and `node10` in 1.2.0, and is so under `node16`, `nodenext` and `classic` now. The refusal (`packages/ts/src/native-checker.ts`) names the way out: the file in the `files` or `include` of the tsconfig.

What a function of one's own reads is ts-morph's, as before: `getModuleSpecifierSourceFile()` of such an import is `undefined`.

**Known limits.** A file with a `?` in its own name (`a?b.ts`, which Windows does not allow) is not found by an import, as before; TypeScript finds it. And a mark in the target of `imports` or `paths` (`"#w": "./src/w.ts?x"`) leads to no file now, as in TypeScript, where 1.2.0 found `w.ts`.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/an-import-with-a-query.test.ts`: sixteen imports with a mark take in the files the same imports take in without it, and each is found by its path and by its text, under `bundler`, `node16`, `node10` and `classic`; `#internal/x` of a package's own `imports` stays what it was; the refusal names the way out. Sabotage: `import_names` asking for `?` alone turns the four that read by text red.
- [x] The table, asked of 0.16.0, of the released 1.0.0 with its own engine, of 1.1.0, and of this tree.
- [x] The files of 352 tsconfigs at hand and what each of their imports leads to, before and after: 174,473 lines and 174,472. One is gone, the stylesheet imported with `?raw`; no other differs.

Deferred: none
