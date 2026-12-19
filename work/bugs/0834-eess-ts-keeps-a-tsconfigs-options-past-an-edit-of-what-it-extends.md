# Bug 0834: eess-ts keeps a tsconfig's options past an edit of what it extends

## Status

- **State:** Draft. Found by reading; not reproduced.
- **Severity:** Medium. A long-lived process (vitest in watch mode, a held handle) can judge with compiler options a
  fresh process would not read.
- **Origin:** self-found. The architecture review of #399, its R1: the same kind of defect as eess-py's
  [bug 0797](./fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md), on eess-ts's host.
- **Reported:** 2026-12-19

## Symptom

`optionsByTsconfig` (`packages/ts/src/native-checker.ts`) is a process-wide map, never cleared, keyed by the primary
tsconfig's path and text. An edit to a tsconfig it `extends`, or to anything else the options are resolved from, leaves
the key as it was, so the process keeps the old options.

## Reproduction

Not yet: a held handle judges a rule whose verdict depends on a compiler option set in an `extends` base; the base is
edited; the held handle and a fresh process are compared.

## Root cause

The options are kept by the primary tsconfig's text alone, not by what they were derived from.

## Fix

Not designed. The question is eess-py's ("does what the host derived from still hold?"): stamp what the options were
resolved from, and ask the engine by the kernel's rule, as eess-py's host does since
[bug 0832](./fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md). When it is built, the
`derived` operation and its holder move to the kernel, with one schema definition the dialects share.

## Verification

- [ ] Red first through a held handle against a fresh process, after an edit of an `extends` base.
