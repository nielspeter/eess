---
'@nielspeter/eess-ts': patch
---

eess-ts no longer loads ts-morph (bug 0725). A rule's type read is answered by TypeScript's checker
over a program of the rule's tsconfig, built with the `typescript` package your project resolves, as
ADR-025 decided; where your project resolves none, eess-ts's own `typescript`, which it now depends on.
Before, every project was checked with the TypeScript ts-morph bundles (5.9.2). The program reads your
TypeScript's own lib files, so a declaration your function reads from a lib file names that file.
`EESS_VIEW_CHECKER_LOG=1` names which TypeScript each checker used. The kind numbers `getKind()`
answers are still your own ts-morph's where you have one. `ts-morph` is still installed with eess-ts.
