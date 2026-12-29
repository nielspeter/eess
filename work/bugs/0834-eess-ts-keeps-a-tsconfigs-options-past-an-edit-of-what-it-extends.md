# Bug 0834: eess-ts keeps a tsconfig's options past an edit of what it extends

## Status

- **State:** Draft. Reproduced through `project().getCompilerOptions()`, 2026-12-29. After `resetProjectCache()` the options are read again since [bug 1172](./fixed/1172-a-reset-keeps-typescripts-program-so-types-are-judged-from-before-the-edit.md); without a reset they are kept as below.
- **Severity:** Medium. A long-lived process (vitest in watch mode, a held handle) can judge with compiler options a
  fresh process would not read.
- **Origin:** self-found. The architecture review of #399, its R1: the same kind of defect as eess-py's
  [bug 0797](./fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md), on eess-ts's host.
- **Reported:** 2026-12-19

## Symptom

`optionsByTsconfig` (`packages/ts/src/native-checker.ts`) is a process-wide map, cleared by `resetProjectCache()` alone, keyed by the primary
tsconfig's path and text. An edit to a tsconfig it `extends`, or to anything else the options are resolved from, leaves
the key as it was, so the process keeps the old options.

## Reproduction

Not yet: a held handle judges a rule whose verdict depends on a compiler option set in an `extends` base; the base is
edited; the held handle and a fresh process are compared.

## Root cause

The options are kept by the primary tsconfig's text alone, not by what they were derived from.

## Fix

Not designed. The question is eess-py's ("does what the host derived from still hold?"), and its answer is the
kernel's since [bug 0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md): eess-ts's
host stamps what the options were resolved from (`fs.statSync(path, { bigint: true })`, written in the kernel's
`derived` words) and asks the kernel's `derived` operation. eess-ts has that record since
[bug 1172](./fixed/1172-a-reset-keeps-typescripts-program-so-types-are-judged-from-before-the-edit.md) (`DiskRead`, `packages/ts/src/native-disk-read.ts`), and reads a tsconfig through it.

## Verification

- [ ] Red first through a held handle against a fresh process, after an edit of an `extends` base.
