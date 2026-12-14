# Bug 0725: eess-ts loads and installs ts-morph its checker does not need

## Status

- **State:** Ready — 2026-12-14, on `fix/0725-eess-ts-without-ts-morph`: the red tests are written and
  the runtime half is built (eess-ts loads no ts-morph; a type read is answered by the project's own
  `typescript`). It stops at a decision: one recorded host case answers otherwise, because the
  project's TypeScript reads its own lib files where ts-morph served copies of its own (Fix, "Stopped
  at"). The types half (ts-morph out of `dependencies`) is not built.
- **Severity:** Medium — an honesty gap between a binding decision and the code; no answer is wrong
  today, and an adopter's `npm audit` reports advisories from a package eess-ts no longer needs.
- **Origin:** an adopter, on 1.0.2 (2026-12-14): `npm audit` reported 4 moderate advisories, all from
  `ts-morph@27` → `@ts-morph/common@0.28.1` → `minimatch@10.2.6` (GHSA-g3hv-75wg-m249,
  GHSA-c859-jr93-m5j4). Confirmed against this repository's source and lockfile.
- **Reported:** 2026-12-14

## Symptom

`npm audit --omit=dev` on this repository's lockfile (`main`, b8c47376) reports 3 moderate and 1 high
advisory, every one reached through eess-ts's only path to them:

```text
@nielspeter/eess-ts → ts-morph@27.0.2 → @ts-morph/common@0.28.1 → minimatch@10.2.4 → brace-expansion@5.0.5
```

An adopter's tree resolves `minimatch@10.2.6` there and sees the 4 moderate ones. eess-ts does not
judge with ts-morph since the cutover release
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 10),
yet every adopter installs it, and with it a second copy of TypeScript (ts-morph 27 bundles 5.9.2).

## Reproduction

- `packages/ts/package.json` lists `ts-morph ^27.0.2` in `dependencies`, and `typescript` nowhere.
- `packages/ts/src/native-checker.ts` builds the checker's program with ts-morph's bundled TypeScript
  (`loadedTsMorph().ts`) and `@ts-morph/common`'s `TransactionalFileSystem`, `TsConfigResolver`,
  `DocumentRegistry` and `createHosts`, resolved from ts-morph's own folder.
- `packages/ts/src/native-view.ts` numbers kinds by ts-morph's `SyntaxKind` and reads which members a
  node of each kind has from ts-morph's classes (`createWrappedNode`); `models/arch-function.ts`,
  `arch-call.ts`, `arch-jsx-element.ts`, `native-element-reads.ts`, `native-stranger.ts` and
  `helpers/callback-extractor.ts` call `loadedTsMorph().Node.isX()`; `core/project.ts` makes a
  ts-morph `Project` for `_project`.
- Red through the public entry, before the fix (the built command line, `tests/cli/`):
  `checker-typescript.test.ts` reported `TypeScript 5.9.2` for a project whose own `typescript` is
  `5.9.3-eess-0725`, and for a project with none; in `ts-morph-unresolvable.test.ts` a rule whose
  condition reads nodes and types answered two refusals, and `project()._project` threw ts-morph's
  "Cannot find module".

## Root cause

[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) says, and
the code did not do:

- Clause 6: type reads "are answered by TypeScript's own checker: a `Program` built from the rule's
  tsconfig, with the `typescript` package that project resolves". The code used ts-morph's bundled
  TypeScript for every project.
- Clause 10: "ts-morph stays a dependency of eess-ts for that runtime only, never for judging". The
  runtime it names is the callbacks, the views and the checker; the code loaded ts-morph for all three.
- "What this replaces": "TypeScript pinned to ts-morph's range — Superseded: the checker uses the
  project's own `typescript`".

The runtime was ported from stock eess-ts, whose checker was ts-morph's, and kept ts-morph's program
recipe so the recorded type answers would replay identically (finding 5572). Nothing then removed the
recipe's dependency on ts-morph itself.

## Fix

**Built (the runtime half).** Nothing in eess-ts loads ts-morph:

- `native-typescript.ts` loads `typescript`: the package Node resolves from the rule's tsconfig's
  folder, as the project's own code would import it; eess-ts's own `typescript` (now a dependency,
  `~5.9.3`) where the project resolves none. Each is loaded on its first read, never at import, and a
  package that lacks the compiler API the checker reads is refused by name. `EESS_VIEW_CHECKER_LOG`
  names which TypeScript each checker read with: `TypeScript 5.9.3 (the project's, <folder>)`.
- `native-checker.ts` builds the program as ts-morph 27 built it, with that TypeScript: the
  tsconfig read as `TsConfigResolver` reads it (`parseJsonConfigFileContent`, its globs matched
  without letter case through TypeScript's `matchFiles`), each file read once and parsed as
  `DocumentRegistry` parses it (`createLanguageServiceSourceFile`, the options' `target`), a compiler
  host over the disk as `createHosts` makes it, and the same roots in the same order. The lib files are
  the project's TypeScript's own, where it finds them, as `tsc` reads them.
- The view's kind numbers are the adopter's own ts-morph's `SyntaxKind` where one resolves from the
  working directory ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  clause 6: "`getKind()` returns the `SyntaxKind` number the adopter imports"; read for that table
  only), else the project's `typescript`'s, else eess-ts's own.
- Which members ts-morph's node of each kind has is data: `src/ts-morph-shape.ts`, generated from
  ts-morph by `packages/ts/scripts/ts-morph-shape.mjs` (ts-morph is a devDependency of eess-ts's
  tests), and compared with ts-morph on every test run.
- ts-morph's `Node.isX()` guards are `src/node-kinds.ts`, by kind name; a walk of a caller's own
  ts-morph nodes uses their own `forEachChild` and kind names, so a node another TypeScript numbered
  is never taken for another kind.
- `project()`'s `_project` (internal) and an element of a file the engine builds no view of are made
  with the adopter's own ts-morph, and refused by name, with the remedy, where none resolves.

**Stopped at (a decision for the owner).** With the project's own TypeScript, one recorded host case
answers otherwise: `native/conformance/cases/host/eess-ts.json#a-lib-declaration-read-by-hand` (a
caller's function reads the declaration of `Array.push` and `Error.message` through the checker). Stock
recorded ts-morph's in-memory copies of the lib files; the project's TypeScript reads its own:

| field            | recorded (ts-morph 27's lib copies)         | replayed (the project's `typescript` 5.9.3)           |
| ---------------- | ------------------------------------------- | ----------------------------------------------------- |
| declaration file | `/node_modules/typescript/lib/lib.es5.d.ts` | `<checkout>/node_modules/typescript/lib/lib.es5.d.ts` |
| text             | `push(...items:T[]):number;`                | `push(...items: T[]): number;`                        |
| line             | 4                                           | 1347 (`message: string;`: 1077)                       |

That is the only difference measured: the host replay compared 367 cases, 366 identical (10 known, 5
decided, as before); the rule-file replay compared 1,469, every one identical or decided as before;
eess-ts's own suite gave every one of its 9,735 type answers as before. A spike served ts-morph's lib
copies at its path through the same program, with the project's TypeScript, and the host replay was
then identical (367 of 367): the lib files are the whole of the difference. The record does not edit
the recorded answer, and pins no decided one. The choice:

1. The project's lib files (built): pin the case's new answer as decided (`cases/host/decided.json`,
   naming this record), with the checkout's path normalised in the replay. Type reads of lib declarations
   then name the file the adopter's own TypeScript reads.
2. ts-morph 27's lib copies, generated into eess-ts as data (2.4 MB) and served at
   `/node_modules/typescript/lib`, as the spike did: every recorded answer as before, and a project on
   another TypeScript is checked against 5.9's libs.
3. Keep ts-morph's TypeScript and lib files, as on `main`: the advisories stay.

**Not built: the types half.** eess-ts still imports ts-morph's types in 62 source files and keeps
`ts-morph` in `dependencies`. Shipping view types of its own, and measuring what that does to the
adopters' custom conditions, waits for the choice above.

## Verification

- [x] Red first, through the built command line: `packages/ts/tests/cli/checker-typescript.test.ts`,
      `it('a type read is answered by the typescript package the rule's project resolves')` (a project
      whose `typescript` reports `5.9.3-eess-0725`) and
      `it('a project that resolves no typescript is answered by eess-ts its own')`: both reported
      5.9.2, ts-morph's, before the fix. Sabotaged by hand once (the checker always eess-ts's own):
      the first went red.
- [x] eess-ts works with ts-morph unresolvable: `packages/ts/tests/cli/ts-morph-unresolvable.test.ts`
      runs the built package under a preload that makes `ts-morph` and `@ts-morph/*` unresolvable to
      `import` and `require` and records any of their modules that loads.
      `it('the preload leaves ts-morph unresolvable to import and require')` proves the block;
      `it('every exports entry of eess-ts loads with ts-morph unresolvable')` imports all 12 entries
      but `./cli`, which runs the command line;
      `it('the command line judges a rule that reads nodes and types with ts-morph unresolvable')`
      runs the bin over a condition reading nodes and `getType()` and a `haveReturnType` rule, red
      before the fix; `it("project()'s ts-morph project is refused by name where ts-morph does not resolve")`.
      Sabotaged by hand once (the view's kinds read from eess-ts's own ts-morph): the rule test went red.
- [x] TypeScript is loaded on first use, ts-morph never:
      `packages/ts/tests/cli/ts-morph-unloaded.test.ts` (finding 6150's test), now asserting both;
      `it("a run that reads a file's nodes loads TypeScript and no ts-morph")` was `loads it` (ts-morph)
      before. Sabotaged by hand once (TypeScript loaded at import): the judged-whole test went red.
- [x] The shape is ts-morph's: `packages/ts/tests/core/ts-morph-shape.test.ts`,
      `it('the shape file is the one ts-morph gives')`. Sabotaged by hand once (one member removed
      from the file): red.
- [x] Every type answer as before: the answers the checker gave eess-ts's suite (a temporary trace,
      not committed, of every `Type`/`Symbol` read and every `typeReads` answer) were compared whole
      before and after: 9,735 each, 307 distinct, the same but two whose node numbers are of
      `native-checker.ts` and `native-view.ts`, which this change edits, and one temporary folder's
      name. 3,601 tests passed before; the same tests pass after. The four dogfood rule files'
      `--format json` reports are the same (they read no type).
- [x] The recorded cases: `node native/conformance/replay/ts-host-cases.mjs packages/ts` 366 of 367
      identical, the one above different (60 s); `node native/conformance/replay/ts-rule-files.mjs`
      no difference (1,469 compared, 488 s of runs). Nothing under `native/` changed, so the
      eess-ts-native tests (whose checker is stock's ts-morph) were not run.
- [ ] `npm run validate`: validation-owed, after the decision.

Deferred: the choice of lib files and the types half → this record, by the owner's decision above.
