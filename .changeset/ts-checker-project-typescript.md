---
'@nielspeter/eess-ts': patch
---

A rule's type read is answered by TypeScript's checker built with the `typescript` package your
project resolves, as ADR-025 decided (bug 0725). Before, every project was checked with the TypeScript
ts-morph bundles (5.9.2). What you may notice:

- **Which `typescript`.** The checker resolves `typescript` from the folder of the rule's tsconfig
  (for `workspace([...])`, from the alphabetically first one, whose options it reads). Where that
  resolves none, eess-ts's own, which it now depends on (`~5.9.3`): if your project is on another
  TypeScript, npm installs this one under eess-ts. `EESS_VIEW_CHECKER_LOG=1` writes which TypeScript
  each checker used.
- **Type answers follow your TypeScript.** On TypeScript 5.9 nothing changes but the lib files (below).
  On another version, a type's text, a lib declaration and a tsconfig's options are that version's. A
  message that holds a type text, or (on 5.9 too) a lib declaration's file, text or line, may differ,
  and a `withBaseline` entry for it then reads as new: regenerate the baseline.
- **Lib files are your TypeScript's.** A declaration your function reads from a lib file names the
  real file: `<your project>/node_modules/typescript/lib/lib.es5.d.ts`, its text as written, at its
  line (`push` at 1347 in TypeScript 5.9.3; another version, another line), where it named ts-morph's copy in memory,
  `/node_modules/typescript/lib/lib.es5.d.ts` (compacted, `push` at line 4). A check written against
  that path (`getFilePath().startsWith('/node_modules/typescript/lib')`) matches nothing now: use
  `getSourceFile().isDeclarationFile()` and the file's name (`lib.es5.d.ts`).
- **A `typescript` eess-ts cannot read** (one without TypeScript's JavaScript compiler API) refuses each
  rule that reads a type, by name, with the remedy; a rule that reads only nodes still runs.
- **ts-morph is no longer loaded** to number kinds, to scan comments or to check types: `getKind()`
  answers the numbers of the TypeScript your ts-morph carries, read without loading it (or your
  `typescript`'s where no ts-morph resolves from the working directory). It is loaded only when your
  code asks for a ts-morph project (`project()._project`), or for a file the engine builds no view of
  (its nodes are ts-morph's own); where none resolves, that is refused, and the remedy is to add
  `ts-morph` to your devDependencies.
- **ts-morph is still installed with eess-ts**, so `npm audit` still reports the advisories it brings
  (`ts-morph` → `@ts-morph/common` → `minimatch`); they are no longer on any path eess-ts runs unless
  you ask for a ts-morph project. If your rule files import from `ts-morph` (`SyntaxKind`, `Node`, its
  types), add it to your own devDependencies now: eess-ts may stop installing it.
