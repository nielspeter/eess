# Bug 1255: under `nodenext`, a `paths` pattern that finds no file ends the search

## Status

- **State:** Fixed — 2026-12-30, on `a-file-of-a-package-is-asked-in-its-own-mode`: a name that `paths` match and that leads to no file there is looked for in the packages, as TypeScript does. It was so in `@nielspeter/eess-ts` 1.4.0 (`eess-binding` 1.5.0) and before.
- **Severity:** High. **A false green, in released code**, for every rule that needs the path: with `"paths": { "*": ["./types/*"] }` no package has one, so `notImportFrom('**/node_modules/**')` passes over them all. `notImportFrom('zod')` is right, for it asks by the name that is written.
- **How often:** in none of the 108 configurations at hand: 31 of them are under `node16` or `nodenext`, and no one of these has `paths`.
- **Origin:** the review of [bug 1252](./1252-where-the-first-condition-of-exports-names-no-file-an-import-has-no-path.md)'s fix, 2026-12-30
- **Reported:** 2026-12-30 · **Fixed:** 2026-12-30

## Symptom

`"module": "nodenext"`, `"type": "module"`, and a package `q` that has types:

```jsonc
// tsconfig.json: types of the project's own, for packages that have none
{ "paths": { "*": ["./types/*"] } }
```

`import { x } from 'q'` leads TypeScript to `node_modules/q/index.d.ts`, for `types/q` is not there. The engine gave the import no path. A key for `q` alone, as `"q": ["./types/q.d.ts"]`, did the same where the file is not there.

It was so for each import that TypeScript asks in ES module mode under `node16` and `nodenext`: of an ES module, of a `.mts` file, and an `import()` anywhere. It was right from a CommonJS file, and under `bundler` and `node10`. It was wrong in the same way under `"moduleResolution": "classic"`, for a name that is found in a folder further up or under `@types`.

## Root cause

`Files::settings` (`native/crates/eess-ts-native/src/project/classic.rs`) said of a name that a pattern matches: settled, by this file or by none. TypeScript's `tryLoadModuleUsingPaths` does return a value where it finds nothing. But the caller, `tryLoadModuleUsingOptionalResolutionSettings`, returns what is in it, nothing, and the search goes on.

## Fix

`settings` says the file that it finds, or nothing, and the search goes on where it says nothing. `baseUrl` is not asked for a name that a pattern matches, as in TypeScript.

## Limits

- From a CommonJS file, and under `bundler` and `node10`, eess asks `baseUrl` for such a name before the packages: [bug 1259](../1259-a-name-that-paths-match-is-looked-for-from-baseurl-too.md).

## Verification

- [x] Red test written first, through `rule.violations()`: `packages/ts/tests/a-paths-pattern-that-finds-no-file-ends-no-search.test.ts`. Twelve names, among them a package with `exports`, one under `@types`, a key for one name, and a name that is found by `paths`; from seven kinds of file and under `classic`, each with and without `baseUrl`. TypeScript's own answer stands beside each. Ten of its 16 tests were red.
- [x] Four breaks, each red: the search ended by `paths` from an ES module (8 tests), and under `classic` (2); `baseUrl` asked for a name that `paths` match (5); `paths` not asked at all (8)

Deferred: none
