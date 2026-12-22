# Bug 0812: a changed file whose name git quotes is never one of the run's

## Status

- **State:** Draft — reproduced on eess-ts 1.0.4 from npm, 2026-12-18; no red test, not fixed.
- **Severity:** High — **false green.** `--changed` (and `check({ diff: diffAware() })`) drops every
  finding in a changed file whose name has a byte outside printable ASCII (`café.ts`), a `"` or a
  `\`, and exits 0, from any folder.
- **Origin:** self-found · measured while fixing
  [bug 0811](./fixed/0811-changed-below-the-top-level-keeps-no-finding.md), on the same path; a
  separate root cause, so recorded here and not folded into that fix. The number is above 0800 for
  the reason that record gives.
- **Reported:** 2026-12-18

## Symptom

eess-ts 1.0.4, the workspace of [bug 0811](./fixed/0811-changed-below-the-top-level-keeps-no-finding.md),
a branch that adds `packages/app/src/café.ts`, which calls `eval`. From the repository's top level:

```
$ git diff --name-only main...HEAD
"packages/app/src/caf\303\251.ts"
$ eess-ts check packages/app/arch.rules.ts --changed --format terminal
[eess] Diff-aware mode suppressed 1 finding outside the 2 changed files (diffed against 'main'). …
✓ eess-ts — 1 rule across 1 file · 0 failing (409ms)
exit=0
```

## Reproduction

The commands above, with git's default configuration (`core.quotePath` unset, so `true`). With
`git -c core.quotePath=false` git prints `packages/app/src/café.ts`, but a name holding a newline,
a tab, a `"` or a `\` is still quoted.

**Workaround until it is fixed:** `git config core.quotePath false` keeps a name with bytes outside
ASCII unquoted, and its finding is kept (measured by the review of
[bug 0811](./fixed/0811-changed-below-the-top-level-keeps-no-finding.md)'s pull request). It does not
help a name holding a `"`, a `\` or a control character, which git quotes regardless: run without
`--changed` where such names change.

## Root cause

`diff_aware` (`native/crates/eess-kernel-native/src/diff_aware.rs`) splits git's `--name-only`
output on newlines and takes each line as a path. git writes a name it must quote as a C-style
string in double quotes, with octal escapes, so the filter holds a path no finding carries. Stock
eess 8595143 did the same.

## Fix

Not decided. The likely shape is `git diff --name-only -z`, which writes each name as its bytes,
separated by NUL and never quoted, so the filter reads names as git holds them; a name that is not
UTF-8 then needs the same answer the engine gives such a name elsewhere. The recorded stock cases
that read git's output (`native/conformance/cases/kernel/diffAware.json`) record the arguments git
was given, so the change meets them and their staging (`stage_git` in
`native/crates/eess-kernel-native/tests/kernel_cases.rs`).

## Verification

- [ ] Red test written first: a changed `café.ts` with a finding, run with `--changed` through the
      built CLI, kept and exit 1; and a name with a `"`.
- [ ] `npm run validate` green.

Deferred: none
