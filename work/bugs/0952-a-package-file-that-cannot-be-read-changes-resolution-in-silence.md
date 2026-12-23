# Bug 0952: a package's file that cannot be read changes resolution in silence

## Status

- **State:** Draft — that eess-ts passes over the file is measured, 2026-12-23; that a verdict changes by it is
  read from the code and not measured. No red test, not fixed.
- **Severity:** Low — no file a rule judges is lost. If the example under Symptom holds, a rule can pass that
  should fail, and Low is too low.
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

**An example, from reading:** `modules(p).should().notImportFrom('**/node_modules/dep/**')`. The glob is held
against the file the import leads to, and against the written name (`dep`) where it leads to none (`target`,
`native/crates/eess-ts-native/src/eval.rs`). If `package.json` cannot be read and only it says where the types
are (`"types": "./dist/index.d.ts"`), the import leads to no file, `dep` does not match the glob, and the
finding is gone. A rule on a type, such as `haveReturnTypeMatching`, would read `any` for what an unread
declaration file declares.

## Reproduction

A package `node_modules/dep` with a `package.json` and an `index.d.ts`, a file of the project that imports from
`dep`, and `chmod 000` on one of the two. Not as root, who reads any file.

## Root cause

The engine resolves through such a file and does not say where it could not read one. A project's own files are
refused in `native/crates/eess-ts-native/src/project/unread.rs`, which no file in `node_modules` reaches.

## Fix

Not decided. First the example, measured: it says whether this is Low.

## Verification

- [ ] The example measured, with the file read and unread.
- [ ] Red test written first, for what it shows.
