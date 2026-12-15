---
'@nielspeter/eess-ts': patch
---

**ts-morph is now a peer dependency of eess-ts** (bug 0732), no longer a dependency. eess-ts's types
refer to ts-morph's (the nodes your own predicates and conditions receive are typed as ts-morph's), so
it is a package you and eess-ts share. The range is `^27.0.2`.

- **npm 7 and later install it for you: nothing to edit** (measured on two adopters' repositories: 0
  type errors, as on 1.0.2). A package manager or setting that does not install peers (Yarn, npm with
  `legacy-peer-deps`, pnpm with `auto-install-peers` off) leaves it out: add `ts-morph@^27.0.2` to your
  devDependencies. Without it, `tsc` reports `Cannot find module 'ts-morph'` in eess-ts's declarations,
  or, with `skipLibCheck` on, reads the node types as `any` and stays green (measured).
- **If your code imports ts-morph** (`SyntaxKind`, `Node`, its types), declare it in your own
  devDependencies anyway, as pnpm's isolated layout and Yarn PnP require. A ts-morph you pin outside
  `^27.0.2` makes npm refuse the install (`ERESOLVE`).
- **`npm audit` still reports** the advisories of `ts-morph` 27 → `@ts-morph/common` → `minimatch`.
  ts-morph 28, which clears them, is not admitted yet: its TypeScript (6.0) numbers a type's flags
  otherwise than TypeScript 5.9, and eess-ts answers `getFlags()` in your project's numbering (bug
  0734).
- **eess-ts loads no ts-morph to judge or to check** (bug 0725, in this release); it loads your own only
  for a ts-morph project you ask for (`project()._project`) or a file its engine builds no view of.
