# Bug 0812: a changed file whose name git quotes is never one of the run's

## Status

- **State:** Fixed — 2026-12-23, on `eess-ts-bugs-0812-0905-0638`: the kernel's filter asks git for
  each changed name as git holds it (`git diff --name-only -z`), never quoted.
- **Severity:** High — **false green.** `--changed` (and `check({ diff: diffAware() })`) dropped every
  finding in a changed file whose name has a byte outside printable ASCII (`café.ts`), a `"` or a
  `\`, and exited 0, from any folder.
- **Origin:** self-found · measured while fixing
  [bug 0811](./0811-changed-below-the-top-level-keeps-no-finding.md), on the same path; a
  separate root cause, so recorded here and not folded into that fix. The number is above 0800 for
  the reason that record gives.
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-23

## Symptom

eess-ts 1.0.4 (and 1.0.5), the workspace of [bug 0811](./0811-changed-below-the-top-level-keeps-no-finding.md),
a branch that adds `packages/app/src/café.ts`, which calls `eval`. From the repository's top level:

```
$ git diff --name-only main...HEAD
"packages/app/src/caf\303\251.ts"
$ eess-ts check packages/app/arch.rules.ts --changed --format terminal
[eess] Diff-aware mode suppressed 1 finding outside the 2 changed files (diffed against 'main'). …
✓ eess-ts — 1 rule across 1 file · 0 failing (409ms)
exit=0
```

A name that starts or ends with a space was lost too, where it was the first or the last git listed:
the whole output was trimmed.

## Reproduction

Red first, on 1.0.5's engine, each with `core.quotePath` set to git's default in the repository, so a
developer's own setting cannot hide it:

- the built CLI: `packages/ts/tests/cli/changed-file-git-quotes.test.ts`, a changed `café.ts`, `a"b.ts`
  and `a\b.ts`: each run printed the clean summary and exited 0;
- the kernel's filter: `native/crates/eess-kernel-native/src/diff_aware.rs` ·
  `a_changed_file_whose_name_git_quotes_is_held_by_its_own_name`: it held
  `…/"packages/app/src/caf\303\251.ts"`;
- through eess-md, whose documents reach the same filter:
  `packages/md/tests/changed-file-git-quotes.test.ts`.

**Workaround on 1.0.5 and before:** `git config core.quotePath false` keeps a name with bytes outside
ASCII unquoted. It does not help a name holding a `"`, a `\` or a control character, which git quotes
regardless: run without `--changed` where such names change.

## Root cause

`diff_aware` (`native/crates/eess-kernel-native/src/diff_aware.rs`) split git's `--name-only`
output on newlines and took each line as a path. git writes a name it must quote as a C-style
string in double quotes, with octal escapes, so the filter held a path no finding carries. Stock
eess 8595143 did the same.

## Fix

- **Names as git holds them.** The diff is asked with `-z`: each name is its own bytes, ended by a
  NUL, whatever `core.quotePath` says, and nothing is trimmed.
- **A name that is not UTF-8** is decoded as the paths the engines list are: a byte that does not
  decode is U+FFFD, on both sides, so a finding in such a file is kept. Two files that differ in such a
  byte alone then have one name, which keeps a finding too many and never drops one. No dialect
  reports in such a file today, with `--changed` or without: eess-md refuses to load a corpus that has
  one (`ENOENT`, naming it), and eess-ts passed over it and said nothing until
  [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md), and refuses it since.
- **The other call to git on this path** (`git rev-parse … --show-cdup`, the way up to the top level)
  prints no changed name: the way up is `../` repeated, and the repository's own path is compared only
  with itself.
- **The recorded case.** Stock's trimmed answer for the names with spaces (`10e198e6e130` in
  `native/conformance/cases/kernel/diffAware.json`) stays recorded; native's is pinned in
  `native/conformance/cases/kernel/decided.json` under this record.

**Every dialect is reached.** The filter is the kernel's one: eess-ts's `--changed`, and
`check({ diff: diffAware() })` in every dialect.

Not in this fix: a name whose letters are composed in one place and decomposed in the other (macOS) is
compared letter by letter, so it may still be missed:
[bug 0909](../0909-a-changed-file-whose-name-macos-composes-otherwise-is-not-one-of-the-runs.md).

## Verification

- [x] Red test written first: a changed `café.ts` with a finding, run with `--changed` through the
      built CLI, kept and exit 1; and a name with a `"`. Red on 1.0.5's engine, green after.
- [x] A name that is not UTF-8 is held as the walk that lists files names it
      (`a_changed_file_whose_name_is_not_utf_8_is_held_as_the_walk_names_it`).
- [x] The checks the change can move, run on their own (the kernel's tests with its recorded cases, the
      tests above, typecheck, lint, format, the corpus and release gates); `npm run validate` is CI's.

Deferred: none
