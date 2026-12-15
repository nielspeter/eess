---
'@nielspeter/eess-ts': patch
---

**ts-morph is now a peer dependency of eess-ts** (bug 0732), which npm 7+ and pnpm 8+ install for you.
Nothing to edit. eess-ts's types refer to ts-morph's (the nodes your own predicates and conditions
receive are typed as ts-morph's), so it is a package you and eess-ts share, at the version you choose:
the range is `^27.0.2 || ^28.0.0`. A package manager that does not install peers (Yarn 1,
pnpm before 8) leaves it to you: add `ts-morph` to your devDependencies.

- **ts-morph 28 brings no `minimatch` advisory.** A fresh install picks 28; a lockfile that holds 27
  keeps it until you run `npm update ts-morph`. Under 27, `npm audit` reports the `ts-morph` →
  `@ts-morph/common` → `minimatch` advisories; under 28 (`@ts-morph/common` 0.29.1, `minimatch`
  11.0.13) it does not.
- **eess-ts no longer loads ts-morph at run time**, and a type read follows your project's own
  TypeScript (bug 0725, in this release). ts-morph is loaded only when your code asks for a ts-morph
  project (`project()._project`).

Measured on two adopters' repositories, with the peer at 28: `tsc` over every file that imports an
eess package, 0 errors as on 1.0.2, in the same time; one adopter's 958 architecture tests pass; the
other's `npm audit` goes from 4 moderate advisories to none after `npm update ts-morph` or a fresh
install.
