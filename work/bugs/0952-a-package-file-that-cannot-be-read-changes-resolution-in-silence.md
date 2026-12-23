# Bug 0952: a package's file that cannot be read changes resolution in silence

## Status

- **State:** Draft — reproduced on this branch's engine, 2026-12-23; no red test, not fixed.
- **Severity:** Medium — **false green**, and one the engine before 1.0 did not have: with a package's
  `package.json` unread, a rule that forbids the package by its path passes (measured, under Symptom). Not High:
  no file a rule judges is lost, the same rule written by name still reports, and `tsc` fails on the import
  (`TS2307`). Filed as Low, before the case was measured.
- **Origin:** self-found · measured while fixing [bug 0945](./fixed/0945-a-file-only-an-import-reaches-is-passed-over-when-it-cannot-be-read.md)
  and left out of it: a file in `node_modules` is none of the project's.
- **Reported:** 2026-12-23

## Symptom

Stock 8595143 refused a project (`EACCES`, named, exit 1) where one of these had mode 000. eess-ts passes over
it and says nothing:

- a package's declaration file, the one its `types` names or one that file imports;
- a package's `.ts`, where its `main` names it;
- a package's `package.json`;
- an `@types` package's declaration file, one TypeScript takes in by itself.

No rule judges these files. What can be lost is what is read from them: where an import leads, and types.

**A finding goes.** `src/good.ts` imports `dep`, and `node_modules/dep/package.json` is readable or has mode 000:

| the rule, and where the package's types are                                      | read                | unread, eess-ts             | unread, stock | unread, `tsc`    |
| -------------------------------------------------------------------------------- | ------------------- | --------------------------- | ------------- | ---------------- |
| `notImportFrom('**/node_modules/dep/**')`, `"types": "./dist/index.d.ts"`        | the finding, exit 1 | **`✓ … 0 failing`, exit 0** | `EACCES`      | `TS2307`, exit 2 |
| `notImportFrom('**/node_modules/dep/**')`, the same path in `"exports"`          | the finding, exit 1 | **`✓ … 0 failing`, exit 0** | `EACCES`      | `TS2307`, exit 2 |
| `notImportFrom('**/node_modules/dep/**')`, an `index.d.ts` beside `package.json` | the finding, exit 1 | the finding, exit 1         | `EACCES`      | exit 0           |
| `notImportFrom('dep')`, each of the three                                        | the finding, exit 1 | the finding, exit 1         | `EACCES`      | as above         |

The glob is held against the file the import leads to, and against the written name (`dep`) where it leads to
none (`target`, `native/crates/eess-ts-native/src/eval.rs`). In the first two rows only `package.json` says where
the types are, so the import leads to no file, and `dep` does not match the glob.

Not measured: a rule on a type, such as `haveReturnTypeMatching`, which may read `any` for what an unread
declaration file declares.

## Reproduction

A package `node_modules/dep` whose `package.json` says `"types": "./dist/index.d.ts"`, that file and no other
declaration, a file of the project that imports from `dep`, the first rule of the table, and `chmod 000` on the
`package.json`. Not as root, who reads any file.

## Root cause

The engine resolves through such a file and does not say where it could not read one. A project's own files are
refused in `native/crates/eess-ts-native/src/project/unread.rs`, which no file in `node_modules` reaches.

## Fix

Not decided. Two ways:

- refuse the project where resolution asked for such a file and could not read it, as stock did;
- decline by name the rules that ask where that import leads
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)), and judge the others.

To settle: that nothing is said of a package no file of the project imports.

## Verification

- [x] The case measured, with the file read and unread: the finding goes.
- [ ] Red test written first, through the built CLI: the two bold rows. As root it says so and does not pass by it.
- [ ] A rule on a type measured, with the declaration file unread.
