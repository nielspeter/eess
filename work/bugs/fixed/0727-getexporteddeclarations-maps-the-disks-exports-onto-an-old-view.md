# Bug 0727: getExportedDeclarations() maps the disk's exports onto an old view

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`, by the design
  [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) decided: a file
  the read holds is answered as the read holds it, its exports and its view alike, and the host maps
  an answer only onto views of the same read. A file the read does not hold (a package's
  declarations) is still answered from the disk onto a view the host may hold from before: [bug 0728](../0728-a-packages-declarations-are-held-from-before-they-changed.md).
- **Severity:** High — a declaration named by one text and read from another: `export q` whose node
  reads `b = 2`, with no error. A rule over exports judges code that is not there.
- **Origin:** self-found · [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)
  finding 2; present in 1.0.1.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

One process, one handle, a project of `src/a.ts` and `src/b.ts` (`export const b = 2`). A rule over
`a.ts` whose condition reads `b.ts` through `getProject().getSourceFiles()` and calls its
`getExportedDeclarations()`, then `b.ts` rewritten in place as `export const q = 2` (the same spans),
then the rule again: the second run answers the export `q` whose declaration's text is `b = 2`. A fresh
process answers `q` with `q = 2`. The same outside a rule: a new `getSourceFiles()` after the rename
handed `b.ts`'s old view, and its exports were `q` with `b = 2`. Where the spans differ (`b2` added),
the host refused instead ("the engine named a VariableDeclaration … that has no node in its view"):
luck of spans, not a guard.

## Root cause

`exportedDeclarations` read each file from the disk at the moment of the call
(`Reader::file`, `native/crates/eess-ts-native/src/exported.rs`), and the host mapped each declaration
span onto the view it held of the file (`nativeExportedDeclarations`,
`packages/ts/src/native-view.ts`), a view kept for the handle's life whatever the engine read since:
two texts of one file in one answer. It is the second path of the holding
[bug 0720](./0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md) and
[bug 0722](./0722-getsourcefiles-hands-out-a-files-old-view-after-it-changed.md) describe.

## Fix

- **The engine answers exports from the read.** `exported::of_project` hands its reader the texts the
  project's read holds; a file the read holds is read from them, any other (a package's declarations)
  from the disk as before. The answer names the read's content (`"content"`, [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)'s id).
- **The host maps an answer only onto views of that read.** `nativeExportedDeclarations` refuses an
  answer of another read than the views in hand are of (`Views.sameRead`) and asks again for any view
  it holds of another read (`Views.fetchPaths`), which the engine serves from the same read.

## Verification

- [x] Red first, through `@nielspeter/eess-ts`, on 1.0.1's engine and on this branch's engine before
      the fix (`expected [ [ 'q', [ 'b = 2' ] ] ] to deeply equal [ [ 'q', [ 'q = 2' ] ] ]`):
      `packages/ts/tests/native-view-follows-the-read.test.ts`, the export renamed in place outside a
      rule and the in-rule row "b renamed q in place, the rule reading b.ts exports"; green on the fix.
- [x] The engine half alone: `native/crates/eess-ts-native/src/serve.rs`
      `a_files_exports_are_the_reads_not_the_disks` (a file renamed on the disk after the
      read: the read's export), red with the reader made to read the disk.
- [x] The host guard broken by hand and seen red: `Views.sameRead` in `nativeExportedDeclarations`
      removed, `it('an export renamed in place by the rule\'s own condition, then read, is refused')`
      in `packages/ts/tests/native-view-follows-the-read.test.ts` (added after the testing and
      enforcement reviews found the guard could be removed with every test green).
- [x] Recorded cases unchanged; the gates as recorded in the build report.

Deferred: a package's declarations changed after a view of them was held → [bug 0728](../0728-a-packages-declarations-are-held-from-before-they-changed.md) (the
enforcement review).
