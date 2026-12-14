# Bug 0725: eess-ts loads and installs ts-morph its checker does not need

## Status

- **State:** Ready — 2026-12-14, on `fix/0725-eess-ts-without-ts-morph`: the red tests are written and
  the runtime half is built (a type read is answered by the project's own `typescript`; eess-ts loads
  ts-morph only for a caller who asks for a ts-morph project). It stops at two decisions for the
  owner (Fix, "Stopped at"): one recorded host case answers otherwise, because the project's
  TypeScript reads its own lib files where ts-morph served copies of its own; and taking ts-morph out
  of `dependencies` (the types half, not built) reverses a clause of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md).
- **Severity:** Medium — an honesty gap between a binding decision and the code; an adopter's
  `npm audit` reports advisories from a package eess-ts installs and, on `main`, loads.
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

An adopter's tree resolves `minimatch@10.2.6` there and sees the 4 moderate ones. On `main`, eess-ts
loads that path on the first node or type a rule's function reads, and checks every project's types
with the TypeScript ts-morph bundles (5.9.2), whatever TypeScript the project is on.

## Reproduction

- `packages/ts/package.json` lists `ts-morph ^27.0.2` in `dependencies`, and `typescript` nowhere.
- `packages/ts/src/native-checker.ts` builds the checker's program with ts-morph's bundled TypeScript
  (`loadedTsMorph().ts`) and `@ts-morph/common`'s `TransactionalFileSystem`, `TsConfigResolver`,
  `DocumentRegistry` and `createHosts`, resolved from ts-morph's own folder.
- `packages/ts/src/native-view.ts` numbers kinds by a ts-morph's `SyntaxKind` and reads which members a
  node of each kind has from ts-morph's classes (`createWrappedNode`); `models/arch-function.ts`,
  `arch-call.ts`, `arch-jsx-element.ts`, `native-element-reads.ts`, `native-stranger.ts` and
  `helpers/callback-extractor.ts` call `loadedTsMorph().Node.isX()`.
- Red through the public entry, before the fix (the built command line, `tests/cli/`):
  `checker-typescript.test.ts` reported `TypeScript 5.9.2` for a project whose own `typescript` is
  `5.9.3-eess-0725`, and for a project with none; in `ts-morph-unresolvable.test.ts` a rule whose
  condition reads nodes and types answered two refusals; in `ts-morph-unloaded.test.ts`, with
  ts-morph where npm puts it (hoisted beside eess-ts), a run that reads nodes loaded ts-morph,
  `@ts-morph/common` and `minimatch`.

## Root cause

[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) says, and
the code did not do:

- Clause 6: type reads "are answered by TypeScript's own checker: a `Program` built from the rule's
  tsconfig, with the `typescript` package that project resolves". The code used ts-morph's bundled
  TypeScript for every project.
- "What this replaces": "TypeScript pinned to ts-morph's range — Superseded: the checker uses the
  project's own `typescript`".

Clause 10 was kept: "ts-morph stays a dependency of eess-ts for that runtime only, never for judging",
the runtime being the callbacks, the views, "handing a caller its own ts-morph nodes", and the checker.
Loading ts-morph for that runtime broke no clause; checking types with its TypeScript broke clause 6.

The runtime was ported from stock eess-ts, whose checker was ts-morph's, and kept ts-morph's program
recipe so the recorded type answers would replay identically (finding 5572). Nothing then moved the
recipe onto the project's TypeScript.

## Fix

**Built (the runtime half).**

- `native-typescript.ts` loads `typescript`: the package Node resolves from the rule's tsconfig's
  folder (for a workspace, its first tsconfig's), as the project's own code would import it; eess-ts's
  own `typescript` (now a dependency, `~5.9.3`) where the project resolves none. Each is loaded on its
  first read, never at import. A package without the compiler API the checker reads refuses each type
  read by name, with the remedy (`EessViewError`, the rule declined); the view's kinds and comment
  scan then read eess-ts's own, so a rule that reads only nodes still runs. `EESS_VIEW_CHECKER_LOG`
  names which TypeScript each checker read with: `TypeScript 5.9.3 (the project's, <folder>)`.
- `native-checker.ts` builds the program with ts-morph 27's recipe and the project's compiler: the
  tsconfig read as `TsConfigResolver` reads it (`parseJsonConfigFileContent`, its globs matched without
  letter case through TypeScript's `matchFiles`), each file read once and parsed as `DocumentRegistry`
  parses it (`createLanguageServiceSourceFile`, the options' `target`, no `impliedNodeFormat`), a
  compiler host over the disk as `createHosts` makes it (a folder it cannot read is thrown, as ts-morph
  throws it), and the same roots in the same order. It is ts-morph's program, not `tsc`'s, as on
  `main`; only its compiler and its lib files are the project's TypeScript's.
- The view's kind numbers ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  clause 6: "`getKind()` returns the `SyntaxKind` number the adopter imports") are those of the
  TypeScript the ts-morph that resolves from the working directory carries, read without loading
  ts-morph: where the version its `@ts-morph/common` was built with has the major and minor of the
  project's `typescript` (or eess-ts's own), that one's table, else `@ts-morph/common`'s own
  `typescript.js` alone. With no ts-morph, the project's `typescript`'s, else eess-ts's own.
- Which members ts-morph's node of each kind has is data: `src/ts-morph-shape.ts`, generated from
  ts-morph by `packages/ts/scripts/ts-morph-shape.mjs` (ts-morph is a devDependency of eess-ts's
  tests), and compared with ts-morph on every test run.
- ts-morph's `Node.isX()` guards are `src/node-kinds.ts`, by kind name; a walk of a caller's own
  ts-morph nodes uses their own `forEachChild` and reads kinds back by name.
- ts-morph is loaded only for a ts-morph project: `project()`'s `_project` (internal), or an element
  of a file the engine builds no view of (finding 4923), both made with the ts-morph that resolves
  from the working directory, and refused by name, with the remedy, where none does. The checker
  shares such a project's program only once the caller holds it (`_project`, read outside a rule): a
  project eess-ts made for itself carries ts-morph's TypeScript and lib copies, and must not change a
  later type read (the architecture review measured `Error.message` move from the real
  `lib.es5.d.ts`, line 1077, to ts-morph's copy, line 4, once one was made). A caller who holds the project
  reads ts-morph's world, as its nodes are ts-morph's.

**Stopped at (decisions for the owner).**

1. **The lib files.** With the project's own TypeScript, one recorded host case answers otherwise:
   `native/conformance/cases/host/eess-ts.json#a-lib-declaration-read-by-hand` (a caller's function
   reads the declaration of `Array.push` and `Error.message` through the checker). Stock recorded
   ts-morph's in-memory copies of the lib files; the project's TypeScript reads its own:

   | field            | recorded (ts-morph 27's lib copies)         | replayed (the project's `typescript` 5.9.3)           |
   | ---------------- | ------------------------------------------- | ----------------------------------------------------- |
   | declaration file | `/node_modules/typescript/lib/lib.es5.d.ts` | `<checkout>/node_modules/typescript/lib/lib.es5.d.ts` |
   | text             | `push(...items:T[]):number;`                | `push(...items: T[]): number;`                        |
   | line             | 4                                           | 1347 (`message: string;`: 1077)                       |

   That is the only difference measured: the host replay compared 367 cases, 366 identical (10
   known, 5 decided, as before); the rule-file replay compared 1,469, every one identical or decided
   as before; eess-ts's own suite gave every one of its 9,735 type answers as before. A spike served
   ts-morph's lib copies at its path through the same program, with the project's TypeScript, and
   the host replay was then identical (367 of 367): the lib files are the whole of the difference.
   This record edits no recorded answer and pins no decided one. The options:
   - **A. The project's lib files (built).** Pin the case's new answer as decided
     (`cases/host/decided.json`, naming this record), normalising only the resolved `typescript`
     package's `lib/` prefix in the replay, the answer pinned to the repository's TypeScript version
     (a lockfile bump of `typescript` moves its lines). Both reviews favour it: clause 6's package
     includes its lib files.
   - **B. ts-morph 27's lib copies**, generated into eess-ts as data (2.4 MB) and served at
     `/node_modules/typescript/lib`, as the spike did: every recorded answer as before, and a
     project on another TypeScript checked against 5.9's libs.
   - **C. Keep ts-morph's TypeScript and lib files**, as on `main`: clause 6 stays unmet.

   And with it, the bump: a type answer now follows the adopter's TypeScript. The two adopters
   measured are on 5.9 (one pins `typescript ^5.9.3`, locked at 5.9.3; the other has none, so eess-ts's
   own 5.9.3 answers), where only the lib files change; an adopter on another version can see a type
   text, and so a message and its baseline entry, change. The changeset declares `patch` and says so;
   whether that is a break under RELEASING.md's "from 1.0 every break is a major" is the owner's.

2. **The types half.** eess-ts still imports ts-morph's types in 62 source files and keeps `ts-morph`
   in `dependencies`. Removing it reverses clause 10 ("ts-morph stays a dependency of eess-ts for that
   runtime only") and [ADR-002](../../adr/002-ts-morph-ast-engine.md)'s status line, so it needs an
   amendment of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) before it is built; its measurement on the adopters' custom conditions is
   not made. Until then `npm audit` still reports the advisories: the change takes them off every
   path eess-ts runs unless a caller asks for a ts-morph project, not out of the install.

**Left as they are** (residual, each a decision or pre-existing): no supported range of `typescript`
is declared (a project on a TypeScript older than a kind the view names refuses that kind by name; a
TypeScript without the JavaScript API, as TypeScript 7's may be, refuses every type read); the kind
numbers come from the working directory, not the rule file's folder, as on `main`; a project the
caller built by hand from a ts-morph of another TypeScript is numbered by the working directory's
(nodes missed, not misread, as on `main`); `isTypescript` checks ten functions and then reads the
whole API. The rule that should confine the raw API cannot see a `require`:
[bug 0731](./0731-the-raw-typescript-rule-cannot-see-a-typescript-loaded-by-require.md).

## Verification

- [x] Red first, through the built command line: `packages/ts/tests/cli/checker-typescript.test.ts`,
      `it('a type read is answered by the typescript package the rule's project resolves')` (a project
      whose `typescript` reports `5.9.3-eess-0725`) and
      `it('a project that resolves no typescript is answered by eess-ts its own')`: both reported
      5.9.2, ts-morph's, before the fix. Sabotaged by hand once (the checker always eess-ts's own):
      the first went red.
- [x] A `typescript` the checker cannot read: in the same file,
      `it('a project typescript the checker cannot read refuses the type read by name, with its remedy')`
      and `it("a rule that reads only nodes runs where the project's typescript cannot be read")`, both
      red on the first commit (the whole rule file refused, with no remedy).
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
- [x] ts-morph is not loaded, TypeScript only on first use:
      `packages/ts/tests/cli/ts-morph-unloaded.test.ts` (finding 6150's test), now asserting ts-morph,
      `minimatch` and TypeScript; `it('with ts-morph hoisted beside it, as npm installs it, a run that reads nodes loads no ts-morph')`
      also checks `getKind()` against ts-morph's `SyntaxKind`, and was red on the first commit (both
      reviews measured that layout). Sabotaged by hand once (TypeScript loaded at import): the
      judged-whole test went red.
- [x] A ts-morph project eess-ts made does not change a type read:
      `packages/ts/tests/core/checker-shares-only-a-held-project.test.ts`,
      `it("a type read is the project TypeScript's after eess-ts made a ts-morph project of its own")`;
      sabotaged by hand once (the held program shared again): red.
- [x] The shape is ts-morph's: `packages/ts/tests/core/ts-morph-shape.test.ts`,
      `it('the shape file is the one ts-morph gives')`. Sabotaged by hand once (one member removed
      from the file): red.
- [x] Every type answer as before: the answers the checker gave eess-ts's suite (a temporary trace,
      not committed, of every `Type`/`Symbol` read and every `typeReads` answer) were compared whole
      before and after the first commit: 9,735 each, 307 distinct, the same but two whose node numbers
      are of `native-checker.ts` and `native-view.ts`, which this change edits, and one temporary
      folder's name. The four dogfood rule files' `--format json` reports are the same (they read no
      type).
- [x] The recorded cases: `node native/conformance/replay/ts-host-cases.mjs packages/ts` 366 of 367
      identical, the one above different (60 s); `node native/conformance/replay/ts-rule-files.mjs`
      no difference (1,469 compared, 488 s of runs). Nothing under `native/` changed, so the
      eess-ts-native tests (whose checker is stock's ts-morph) were not run.
- [ ] `npm run validate`: validation-owed, after the decisions.

Deferred: the choice of lib files, the bump, and the types half → this record, by the owner's
decisions above; the confining rule →
[bug 0731](./0731-the-raw-typescript-rule-cannot-see-a-typescript-loaded-by-require.md).
