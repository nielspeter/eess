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
  rule that reads a type, by name, with the remedy; a rule that reads only nodes still runs where your
  ts-morph or that `typescript` numbers the kinds. With neither (TypeScript 7's package, which exports
  only its version, and no ts-morph installed) it is refused by name: add `ts-morph` to your
  devDependencies.
- **ts-morph is no longer loaded** to judge, to scan comments or to check types. ts-morph itself is
  loaded only when your code asks for a ts-morph project (`project()._project`), or for a file the
  engine builds no view of (its nodes are ts-morph's own); where none resolves, that is refused, and
  the remedy is to add `ts-morph` to your devDependencies.
- **Every number the view hands you is in your ts-morph's numbering, exactly as in 1.0.2** (bug
  0734): a node's `getKind()`, a type's `getFlags()` and `getObjectFlags()`, a symbol's `getFlags()`,
  a comment's kind and the program's numbered compiler options, and the flags you pass to
  `hasFlags()` and `getText()`. Nothing to edit: keep comparing with the enums you import from
  `ts-morph`. The ts-morph is the one your rule's project resolves (in a monorepo, the package's, not
  the root's; where the project installs none, the one the working directory resolves), and where it carries your project's TypeScript version nothing is translated. A
  project made for `project()._project` is made by that ts-morph too. If your packages install
  different ts-morph versions, keep each package's rule file in the package: a root rule file over
  such a package is answered in the package's numbering, and nothing refuses it yet (bug 0736). A value
  your ts-morph's TypeScript has no name for (a TypeScript 6 project's `target: es2025` with ts-morph 27) is refused by name with the remedy; the named checks (`type.isUnion()`, `Node.isClassDeclaration()`)
  never depend on numbering.
- **ts-morph is a peer dependency now**: see the changeset of bug 0732 in this release.
