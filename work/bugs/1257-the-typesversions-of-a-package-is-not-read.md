# Bug 1257: the `typesVersions` of a package is not read

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) and on today's engine, TypeScript 5.9, Node 24. No red test is written.
- **Severity:** Low, but for `node10`. There **a false green, in released code**: a subpath that `typesVersions` alone names has no path, so a ban by path passes over it. A ban by name is right.
- **How often:** 67 of 1,457 installed packages have the field, 46 by name. Of all 3,029 at hand, 87 and 53. Most have `exports` too, and TypeScript reads `typesVersions` for no name that `exports` answer.
- **Origin:** the review of [bug 1252](./fixed/1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md)'s fix, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

273 names of the 53 packages, asked by TypeScript and by the engine:

| from            | the same | another file | no path, where TypeScript has one |
| --------------- | -------- | ------------ | --------------------------------- |
| an ES module    | 267      | 4            | 0                                 |
| a CommonJS file | 266      | 4            | 0                                 |
| `bundler`       | 266      | 4            | 0                                 |
| `node10`        | 90       | 14           | 167, of 25 packages               |

- **Another file:** `@babel/types`, `type-fest` 0.21 and `web-streams-polyfill` have other types for an older TypeScript, and say by `typesVersions` which are today's. eess says the older file, of the same package.
- **No path:** `hono/client`, and such. `node10` does not read `exports`, so these packages name their subpaths once more in `typesVersions`.

Two names more have no path from any of the four, `vite/client` and `@types/node`: a file that is no module has none. And one name has a path from a CommonJS file and under `bundler` where TypeScript has none: [bug 1253](./1253-an-import-of-untyped-javascript-has-the-packages-root-declaration-as-its-path.md).

## Root cause

By reading. TypeScript's `getVersionPathsOfPackageJsonInfo` picks the first range of `typesVersions` that holds for its own version, and leads the subpath, or the package's `types`, by the patterns under it. Nothing in the engine reads the field, nor does the resolver.

## Fix

Not designed. It needs the version of the project's TypeScript, which the engine does not ask for, as for `types@<=5.0` in `exports`. The ranges that packages write today hold for every TypeScript that eess supports, or for none, so an answer may be had without it. Count before that is relied on.

## Verification

- [ ] Red test written first, through the public door: a subpath under `node10`, and a package's own types from every kind of file, beside TypeScript's own answer.
