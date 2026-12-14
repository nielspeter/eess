# Bug 0711: rules/ledger's findState fails when the subpath is imported alone

## Status

- **State:** Fixed — 2026-12-14, on `bugs/after-1.0.1`: `@nielspeter/eess-md/rules/ledger` loads the
  package root, which registers the engine's call.
- **Severity:** Medium — the call throws, so nothing passes falsely; but a caller that imports only the
  documented subpath cannot use `findState` at all.
- **Origin:** self-found · the trial upgrade before v1.0.1, on an adopter repository whose board script
  imports only this subpath; present in 1.0.0.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

```js
const { findState } = await import('@nielspeter/eess-md/rules/ledger')
findState('# A\n\n**State:** Done\n')
// TypeError: eess-md: findState() was called before eess-md's seam loaded
```

The same call answers `{ raw: 'Done', line: 3 }` once `@nielspeter/eess-md` itself has been imported.

## Reproduction

The test below, in a Node process of its own so nothing else has loaded the root.

## Root cause

eess-md's functions called outside a rule are answered through the engine call `native-collect.ts`
registers when it loads (`registerNativeCall`, `packages/md/src/native-call.ts`); only the package root
imports `native-collect.ts`. `packages/md/src/rules/ledger.ts` imports the root for its types alone
(`import type`, erased when compiled), so the subpath loaded alone never loads the root, and
`findState`, its one export that takes no corpus, finds no call registered. `honestyAtClose` and
`ledgerStats` take a corpus, which a caller makes through the root, so they were not hit.

## Fix

`rules/ledger.ts` imports the root itself (`import '../index.js'`), the one edge its architecture rule
allows (`md/rules-import-only-the-root`, [ADR-022](../../../adr/022-eess-mds-root-fixes-no-documents-shape.md): a preset is built from the root's public blocks).

## Verification

- [x] Red first, in a fresh Node process through the package's own export:
      `packages/md/tests/rules-subpath-alone.test.ts` · `it("rules/ledger's findState answers without the package root imported first")`
      (it threw before the fix).
- [x] `check:arch` green: the import is the root.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
