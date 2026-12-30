# Bug 1259: a name that `paths` match is looked for from `baseUrl` too

## Status

- **State:** Draft. Reproduced on the engine before and after the fix of [bug 1255](./fixed/1255-under-nodenext-a-paths-pattern-that-finds-no-file-ends-the-search.md), TypeScript 5.9, Node 24. No red test is written.
- **Severity:** Low. The path of the wrong file, where a file of the project has the name of a package. Else a path where TypeScript has none, and does not compile the import.
- **How often:** not counted. Of 108 configurations at hand 5 have a `baseUrl`, and 4 have a pattern in `paths` that may take the name of a package.
- **Origin:** self-found · the test of [bug 1255](./fixed/1255-under-nodenext-a-paths-pattern-that-finds-no-file-ends-the-search.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`"baseUrl": "."`, `"paths": { "*": ["./types/*"] }`, a file `nowhere.d.ts` in the project's folder, and no `types/nowhere`. `import 'nowhere'` has no file in TypeScript: `baseUrl` is asked only for a name that no pattern matches. eess says `nowhere.d.ts`. It is so from a CommonJS file, under `bundler` and under `node10`. It is right from an ES module under `node16` and `nodenext`, and under `classic`.

## Root cause

By reading. The resolver asks `paths`, and then `baseUrl`, for every name.

## Fix

Not designed.

## Verification

- [ ] Red test written first: `packages/ts/tests/a-paths-pattern-that-finds-no-file-ends-no-search.test.ts` names the three kinds of file that it leaves out, in `ASKS_BASE_URL_TOO`. Take the set away.
