---
'@nielspeter/eess-ts': patch
---

**ts-morph is now a peer dependency of eess-ts** (bug 0732), no longer a dependency, with the range
`^27.0.2 || ^28.0.0`. eess-ts's types refer to ts-morph's (the nodes your own predicates and conditions
receive are typed as ts-morph's), so it is a package you and eess-ts share, at the version you choose.
Nothing to edit.

- **npm 7 and later install it for you.** A fresh install picks 28; a lockfile that holds 27 keeps it
  until you run `npm update ts-morph`. A package manager or setting that does not install peers (Yarn,
  npm with `legacy-peer-deps`, pnpm with `auto-install-peers` off) leaves it out: add `ts-morph` to your
  devDependencies. Without it, `tsc` reports `Cannot find module 'ts-morph'` in eess-ts's declarations,
  or, with `skipLibCheck` on, reads the node types as `any` and stays green (measured).
- **ts-morph 28 clears the `npm audit` advisories** of ts-morph 27 → `@ts-morph/common` → `minimatch`:
  28 brings `@ts-morph/common` 0.29.1 and `minimatch` 11.0.13, outside their range. On 27 they stay.
- **ts-morph 28 carries TypeScript 6.0**, whose numbers differ from 5.9's for a type's flags; the view
  writes every number in your ts-morph's numbering (bug 0734), so a 28 on a TypeScript 5.9 project, or a
  27 on a TypeScript 6 project, answers as your imports expect.
- **If your code imports ts-morph** (`SyntaxKind`, `Node`, its types), declare it in your own
  devDependencies anyway, as pnpm's isolated layout and Yarn PnP require. A ts-morph you pin outside the
  range makes npm refuse the install (`ERESOLVE`).

Measured on two adopters' repositories with the peer at 28: `tsc` over every file that imports an eess
package, 0 errors as on 1.0.2, in the same time (2.5 s); one adopter's 958 architecture tests pass; the
other's `npm audit` goes from 4 moderate advisories to none after `npm update ts-morph`.
