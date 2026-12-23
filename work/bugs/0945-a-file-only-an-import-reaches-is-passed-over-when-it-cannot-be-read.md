# Bug 0945: a file only an import reaches is passed over when it cannot be read

## Status

- **State:** Draft — reproduced on eess-ts 1.0.5's engine, 2026-12-23; no red test, not fixed.
- **Severity:** High — **false green**, the one of
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) in a narrower
  case, and one the engine before 1.0 did not have. Uncommon: a source file outside the tsconfig's `files`
  and `include`, that the user of the run may not read.
- **Origin:** self-found · measured while fixing
  [bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md), and left out of
  that fix: here TypeScript's compiler can accept the project.
- **Reported:** 2026-12-23

## Symptom

A file the tsconfig does not take in is the project's when a file of the project imports or references it,
and rules judge it. Where such a file may not be read (`chmod 000`), every rule passes over its code. The
file calls `eval`, and the rule is `functions(p).should().notContain(call('eval'))`:

| how the project reaches the file                           | eess-ts 1.0.5     | stock 8595143           | `tsc`            |
| ---------------------------------------------------------- | ----------------- | ----------------------- | ---------------- |
| `import { bad } from '../lib/bad.js'`                      | **green, exit 0** | `EACCES`, named, exit 1 | `TS2307`, exit 2 |
| `import '../lib/bad.js'`, nothing suppressed               | **green, exit 0** | `EACCES`, named, exit 1 | exit 0           |
| the first, under `// @ts-ignore` or `// @ts-nocheck`       | **green, exit 0** | `EACCES`, named, exit 1 | exit 0           |
| the first, in a `.js` file `allowJs` takes in, not checked | **green, exit 0** | `EACCES`, named, exit 1 | exit 0           |
| `/// <reference path="…" />`                               | **green, exit 0** | `EACCES`, named, exit 1 | `TS6053`, exit 2 |
| the same, under `// @ts-nocheck`                           | **green, exit 0** | `EACCES`, named, exit 1 | exit 0           |

## Reproduction

`{ "include": ["src"] }`, `src/good.ts` with the import, and `lib/bad.ts` with mode 000. Not as root, who
reads any file.

## Root cause

`all_read` (`native/crates/eess-ts-native/src/project/unread.rs`) refuses a project for an unread file only
where a tsconfig takes the file in. One that is only reached is read as a file with no code
(`reader::unread`), as every unread file was before
[bug 0910](./fixed/0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md).

## Fix

Not decided; it is a choice, not a repair to work out.

- **Refuse it too** (recommended): the arm `None` of `all_read` refuses as the arm above it. The file is the
  project's, a rule that judges it cannot, and stock refused it. A project that `tsc` accepts then fails.
- **Refuse it only where `tsc` does:** eess-ts would have to know whether the import's error is reported,
  which the compiler decides from its options and comments.

The test `a_file_only_an_import_reaches_refuses_nothing` pins today's answer and changes with the fix.

## Verification

- [ ] Decided which of the two.
- [ ] Red test written first: the table's rows, through the built CLI.
