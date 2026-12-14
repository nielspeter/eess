# Bug 0729: a file the engine sends no view of is handed from before it changed

## Status

- **State:** Draft — measured 2026-12-14 by the enforcement review of
  [bug 0722](./fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)'s fix, on
  `fix/0716-0705-project-fingerprint` at 3794400a.
- **Severity:** High — a caller reads a file's old text from a list whose other files are the disk's:
  [bug 0722](./fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)'s symptom on a file whose view the engine does not build.
- **Origin:** self-found · enforcement review of [bug 0722](./fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md).
- **Reported:** 2026-12-14

## Symptom

A project with `src/n.ts` of a form the engine's walk does not rebuild
(`export function outer() { namespace N { "use strict"; y; z } h(1) }`, the fixture of
`packages/ts/tests/native-listed-files.test.ts`). `p.getSourceFiles()` and each file's text; `n.ts`
edited (`h(2)`, an export added); 2.2 s; a new list: `n.ts` is its old text, where a fresh process
reads the new. (The reviewer's probe: `unviewed.mjs`.)

## Root cause

A file the engine sends no view of is handed as ts-morph's own `SourceFile`, from the ts-morph project
eess-ts keeps for the tsconfig until `resetProjectCache()` (`unviewedFile`,
`packages/ts/src/native-collect.ts`). [Bug 0722](./fixed/0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md)'s fix makes the list's record again for a new read
of the project, but that ts-morph project is not tied to a read.

## Fix

To decide: refresh the ts-morph `SourceFile` of each such path when the record is made again for a new
content (its text against the disk), or refuse it by name.

## Verification

- [ ] Red first, through `getSourceFiles()`: a file the walk does not rebuild, edited, its text in the
      next list as a fresh process's.
- [ ] `npm run validate` green.

Deferred: none
