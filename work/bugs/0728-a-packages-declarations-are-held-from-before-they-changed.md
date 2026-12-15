# Bug 0728: a package's declarations are held from before they changed

## Status

- **State:** Draft — measured 2026-12-14 by the enforcement review of
  [bug 0727](./fixed/0727-getexporteddeclarations-maps-the-disks-exports-onto-an-old-view.md)'s fix, on
  `fix/0716-0705-project-fingerprint` at 3794400a.
- **Severity:** High — an export named by a package's new declarations is handed with its old node,
  silently: [bug 0727](./fixed/0727-getexporteddeclarations-maps-the-disks-exports-onto-an-old-view.md)'s symptom on a file the read does not hold.
- **Origin:** self-found · enforcement review of [bug 0727](./fixed/0727-getexporteddeclarations-maps-the-disks-exports-onto-an-old-view.md).
- **Reported:** 2026-12-14

## Symptom

A project whose `src/a.ts` is `export * from 'pkg'`, `node_modules/pkg/index.d.ts` being
`export declare const x: 2`. `p.getSourceFiles()`, then `a.ts`'s `getExportedDeclarations()`; the
package's `index.d.ts` rewritten in place as `export declare const q: 2`; 2.2 s; a new list and the
exports again: `[["q", ["x: 2"]]]`. A fresh process answers `[["q", ["q: 2"]]]`. A workspace package
linked into `node_modules` and edited during development is the case met in practice. (The reviewer's
probe: `pkg-reexport.mjs`.)

## Root cause

The engine reads a file its project's read does not hold (a package's declarations) from the disk at
the moment of the call (`Reader::file`, `native/crates/eess-ts-native/src/exported.rs`), and the read's
content id ([spike 0726](../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md)) hashes the project's own files only (`project::name_by_content`). The host
holds the view of such a file under the project's content (`Views.fetchPaths`,
`packages/ts/src/native-view.ts`), so a change to it moves no content, the old view is kept, and the
new spans are mapped onto it.

## Fix

To decide. The exports answer could name, for each file outside the read, the hash of the text its
spans were computed from, and the host fetch the view again or refuse where its view's text differs;
or the content id could cover the declarations a read's resolution reached.

## Verification

- [ ] Red first, through `getExportedDeclarations()`: a package's declaration renamed in place, the
      new list's exports as a fresh process's.
- [ ] `npm run validate` green.

Deferred: none
