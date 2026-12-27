# Bug 0945: a file only an import reaches is passed over when it cannot be read

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bugs-0812-0905-0638`: a project that holds a file which is
  there and cannot be read is refused, however the file is reached.
- **Severity:** High — **false green**, the one of
  [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) in a narrower
  case, and one the engine before 1.0 did not have. Uncommon: a source file outside the tsconfig's `files`
  and `include`, that the user of the run may not read.
- **Origin:** self-found · measured while fixing
  [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md), and left out of
  that fix's own commit: here TypeScript's compiler can accept the project.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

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

`all_read` (`native/crates/eess-ts-native/src/project/unread.rs`), as
[bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md)'s own commit left it, refused
a project for an unread file only where a tsconfig takes the file in. One that is only reached was read as a
file with no code, as every unread file was before.

## Fix

**The project is refused for such a file too**, with the words and by the way of
[bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md). That `tsc` accepts some of
these projects is no reason to pass: `tsc` never claims to have checked the file behind `import './x.js'`, and
"0 failing" does. Stock refused each of them
([ADR-009](../../../adr/009-agent-first-failure-surfaces.md)). The limits:

- **Only a file that is there.** An import that names nothing is as before, and so is a file that goes
  between its import's resolution and its read. A file in a folder that may not be entered cannot be seen to
  be there, so its import names nothing too, as for stock. `tsc` passes over it where the import is
  `import './x.js'` alone, and fails where a name of it is used (`TS2307`):
  [bug 0959](../0959-an-import-into-a-folder-that-may-not-be-entered-is-an-import-of-nothing.md).
- **Only a file the project holds**, which a rule can be asked of: a source file, a declaration or a `.json`
  that an import, a reference or a type root outside `node_modules` reaches. A package's file in `node_modules`
  is none; stock refused those too: [bug 0952](../0952-a-package-file-that-cannot-be-read-changes-resolution-in-silence.md).
- **Once.** The refusal is one finding for each rule. It names the first such file and counts the others
  ("and 2 more"); a file that three files import counts as one.

## Verification

- [x] Decided: refused.
- [x] Red test written first: `packages/ts/tests/cli/a-source-file-that-cannot-be-read.test.ts` ·
      `it('fails where only imports reach the file, and counts it once (bug 0945)')`, red on the engine of
      0910's own commit, green after; the same file has the absent import and the package's file, both green.
- [x] A test in the crate and a planted fault for each of the three limits.

Deferred: [bug 0952](../0952-a-package-file-that-cannot-be-read-changes-resolution-in-silence.md) and
[bug 0959](../0959-an-import-into-a-folder-that-may-not-be-entered-is-an-import-of-nothing.md).
