# Bug 0745: two copies of eess-ts in one process lose a file's view

## Status

- **State:** Draft — reproduced on 1.0.3 from npm; the cause is not looked into.
- **Severity:** Medium — a right rule fails with an error that names no cause its author can act on. It is
  loud, never a wrong answer, and needs two copies of eess-ts in one process over one project.
- **Origin:** self-found · the architecture re-check of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

In a pnpm workspace whose root installs ts-morph 27 and whose `packages/b` installs 28, pnpm installs
eess-ts twice, once for each peer. Under `vitest run --no-isolate` the second test file to run over the
same project fails:

```
EessViewError: the engine named a file it sent no view of: …/packages/b/src/a.ts
```

## Reproduction

Two test files, at the root (27) and in `packages/b` (28), each with a condition of its own over
`packages/b/tsconfig.json`, run with `--no-isolate --no-file-parallelism`. `packages/b`'s fails, on 1.0.3
from npm and on [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)'s
branch. With isolation on, both run.

**Not only under Vitest.** `eess-ts check a.rules.mjs packages/x/b.rules.mjs`, where each rule file resolves its own copy of
eess-ts and both read one project, fails the same way (enforcement review of
[bug 0748](./fixed/0748-a-view-of-a-node-is-no-instance-of-ts-morphs-class.md), the same on 1.0.3's source). pnpm installs a
copy for each ts-morph version, so rule files of two versions over one shared project hit it.

## Root cause

Not looked into. A guess to check first: the two copies share the kernel and its native handle, the
engine sends a handle each file's view once, and each copy of eess-ts keeps the views it was sent, so a
view sent to the first copy is named to the second, which does not hold it.

## Fix

Not decided.

## Verification

- [ ] The cause found, and the guess above confirmed or replaced.
- [ ] Red test written first: two copies of eess-ts in one process, over one project.
- [ ] `npm run validate` green.

Deferred: none
