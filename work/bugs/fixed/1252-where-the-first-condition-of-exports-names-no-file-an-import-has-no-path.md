# Bug 1252: where the first condition of `exports` that holds names no file, an import has no path

## Status

- **State:** Fixed — 2026-12-30, on `exports-are-walked-as-typescript-walks-them`: the engine walks a package's `exports` and `imports` itself, by TypeScript's rule.
- **Severity:** High. **A false green, in released code**, for every rule that needs the path: a glob on it, and `extend()` or `implement()` of what the package exports. `notImportFrom('@modelcontextprotocol/sdk/**')` is right, for it asks by the name that is written.
- **How often:** of 8,792 names that 1,457 installed packages export, 46 had no path from an ES module, 12 from a CommonJS file and 12 under `bundler`. 2 and 2 had the path of another file in the last two. One project of 25 at hand writes such an import, 5 times.
- **Origin:** self-found · [bug 1251](./1251-a-package-typed-under-at-types-is-not-found-from-an-es-module.md), the comparison with TypeScript over real projects, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`@modelcontextprotocol/sdk` 1.32.2 says of everything below it:

```json
"./*": { "types": "./dist/esm/*.d.ts", "import": "./dist/esm/*", "require": "./dist/cjs/*" }
```

A project writes `import … from '@modelcontextprotocol/sdk/types.js'`. By `types` that is `types.js.d.ts`, which does not exist. TypeScript goes on to `import` and finds `types.d.ts`. The engine gave the import no path.

The more common form, from an ES module, has `import` before `types` and no declaration beside the JavaScript:

```json
"exports": { "import": "./dist/index.mjs", "types": "./dist/index.d.ts" }
```

What was measured, each with a package's own types and under `@types`:

| `exports`                                                            | ES module | CommonJS | `bundler`                     |
| -------------------------------------------------------------------- | --------- | -------- | ----------------------------- |
| `"./*"` as above                                                     | no path   | no path  | no path                       |
| `types` names no file, then `default`                                | no path   | no path  | no path                       |
| a list, whose first file does not exist                              | no path   | no path  | no path                       |
| `import` names a file with no types, then `types`                    | no path   | as TS    | as TS; no path under `@types` |
| `import` with a `types` that names no file, then `default`           | no path   | as TS    | no path                       |
| `import` names JavaScript with a declaration beside it, then `types` | as TS     | as TS    | as TS                         |

The packages:

| asked from     | what was wrong | names | packages                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| -------------- | -------------- | ----: | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| an ES module   | no path        |    46 | `@chevrotain/regexp-to-ast`, `@eslint/eslintrc` (3), `@hapi/hoek`, `@iconify/vue` (3), `@isaacs/cliui`, `@mermaid-js/parser`, `@modelcontextprotocol/sdk` (3), `@petamoriken/float16`, `@upsetjs/venn.js`, `chevrotain`, `cjs-module-lexer`, `class-variance-authority`, `cliui`, `contentful`, `cytoscape`, `db0` (7), `eslint-visitor-keys` (3), `hookable`, `is-promise`, `pe-library`, `pg-protocol` (2), `properties-reader`, `react-i18next`, `resedit`, `stable-hash`, `svgo` (2), `type-level-regexp` (2), `uncrypto`, `yargs` |
| a CommonJS one | no path        |    12 | `@modelcontextprotocol/sdk` (3), `@upsetjs/venn.js`, `db0` (7), `react-i18next`                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| a CommonJS one | another file   |     2 | `@petamoriken/float16`, `uncrypto`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `bundler`      | no path        |    12 | `@modelcontextprotocol/sdk` (3), `cjs-module-lexer`, `db0` (7), `react-i18next`                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `bundler`      | another file   |     2 | `@petamoriken/float16`, `properties-reader`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

## Root cause

The resolver that the engine asks follows Node: the first condition that holds decides, and whether its file exists is asked after. TypeScript looks for a file at each condition that holds, and at each entry of a list, and goes on where there is none, also past a `null` (`loadModuleFromTargetExportOrImport`). In CommonJS and under `bundler` the engine asked a second time for `types` alone, which found most of them, and not where `types` itself names no file.

## Fix

`native/crates/eess-ts-native/src/project/exports.rs` walks `exports` and `imports` by TypeScript's rule. The conditions in the order written, each asked for a file; the key that fits best, alone; a target that leaves the package, never.

- From an ES module, the walk replaces what the resolver was asked.
- In CommonJS and under `bundler`, the walk is asked where the resolver found no declaration, or found one while an `@types` package of the name is there. A declaration it finds first is TypeScript's too. The second question for `types` alone is gone.
- A name that a package gives nothing is looked for in the next `node_modules` up, as TypeScript does.
- What a `package.json` says is read once for each load of a project (`native/crates/eess-ts-native/src/disk.rs`).

## Limits

- **A version in a condition.** `types@<=5.0` holds for no version here, as before: the engine does not ask which TypeScript the project has. Of 1,457 packages, `exports` say so 11 times, always `<=5.0`.
- **A nearer package without the subpath.** TypeScript goes on to a farther version of the package, and so does the engine now: `zod/v4` beside zod 3. The program fails in Node. 21 of 1,953 names in 228 pairs of versions are such.
- **A `#` name that leads to another `#` name** has no path, as in Node. TypeScript follows it, and does not end where one leads to itself.
- **JavaScript alone.** Where TypeScript finds JavaScript and no types, the engine may still give the package's own `index.d.ts`: [bug 1253](../1253-an-import-of-untyped-javascript-has-the-packages-root-declaration-as-its-path.md).
- **A file of a package** asked as a CommonJS file does, also where the package is an ES module: [bug 1254](./1254-an-import-inside-an-es-module-package-is-asked-as-a-commonjs-one.md), fixed after this.
- **Older faults that the review of this fix found**, in the same questions: `paths` that find no file end the search under `nodenext` ([bug 1255](./1255-under-nodenext-a-paths-pattern-that-finds-no-file-ends-the-search.md), fixed after this); with `outDir`, the project's own names lead to its build ([bug 1256](../1256-with-outdir-a-projects-own-names-lead-to-its-build.md)); `typesVersions` is not read ([bug 1257](../1257-the-typesversions-of-a-package-is-not-read.md)); and a path of thirty thousand parts ends the process ([bug 1258](../1258-a-name-of-thirty-thousand-parts-ends-the-process.md)).

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/exports-lead-where-typescript-says.test.ts`. The table above and more, each with a package's own types and under `@types`, from seven kinds of file, 21 of its 35 tests were red before. TypeScript's answer is asked in one place for this test and for [bug 1251](./1251-a-package-typed-under-at-types-is-not-found-from-an-es-module.md)'s: `packages/ts/tests/support/beside-typescript.ts`.
- [x] Among them: a list; conditions in conditions; a `null`; two patterns that fit; a folder key; a target outside the package; a name that is not exported; `#names` of the project, one that leads to a package; the project's own name, with and without `allowJs`; a name that `paths` lead to JavaScript; the same package again in a folder further up; a class whose base is two packages away.
- [x] A `#` name that leads to itself has no path. In the first draft of this fix it ended the process by a stack overflow.
- [x] The 8,792 names again: no name without a path where TypeScript 5.9 has one, and none with another file, from all three kinds of file. 74 answers changed, each to TypeScript's.
- [x] 52,627 imports in 108 configurations of 25 projects: the 5 of `@modelcontextprotocol/sdk` have a path now, and no other changed.
- [x] Eighteen breaks, each red against one of the two tests: the first condition alone; the first entry of a list alone; the wrong key; a star not replaced; a folder key; a target that leaves the package; `imports` with no package; `@types` not asked, asked first, or asked for more than declarations; a nearer package that ends the search; the own name not asked, or asked twice with `allowJs`; `paths` passed over; a slash at the end; a `#` name followed from another, which ends the process; CommonJS and `bundler` not asked; a file of a package asked with no `package.json`. Three of them turn [bug 1251](./1251-a-package-typed-under-at-types-is-not-found-from-an-es-module.md)'s test red: a star not replaced, `@types` not asked, and `@types` asked for more than declarations.
- [x] The load of the largest project at hand, 1,900 files with imports, takes as long as before: 2.8 to 3.4 s, and 2.9 to 3.7 s without the fix (five rounds each, an engine built without optimising). The first draft took 4.0 to 5.2 s, for it read a `package.json` anew for each import, and looked in folders with no `node_modules`. A read keeps both now, and a unit test holds it, against which three breaks of it are red.

Deferred: none
