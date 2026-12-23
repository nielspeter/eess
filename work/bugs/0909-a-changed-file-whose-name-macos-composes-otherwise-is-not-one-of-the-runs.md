# Bug 0909: a changed file whose name macOS composes otherwise is not one of the run's

## Status

- **State:** Draft — from reading, 2026-12-23; not measured, for it needs a Mac. The first box below
  settles whether it happens.
- **Severity:** High if it happens — **false green**: `--changed` and `check({ diff: diffAware() })`
  would drop every finding in such a file and exit 0. It needs a file whose name was written with
  decomposed letters, which most editors and tools do not write.
- **Origin:** self-found · asked while fixing
  [bug 0812](./fixed/0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md), on the same path; a
  separate cause, so recorded here and not folded into that fix.
- **Reported:** 2026-12-23

## Symptom

A letter with an accent has two spellings in Unicode: one code point (`é`, composed) or two (`e` and a
combining accent, decomposed). macOS opens a file by either, and lists it as it was made. git on macOS
sets `core.precomposeunicode`, and then lists every name composed. So for a file made as decomposed
`café.ts`, git names the composed one, a finding carries the decomposed one the folder lists, and the
filter finds the file in no list of changed ones.

On Linux the two spellings are two files, git lists the name as it is stored, and nothing is lost.

**A name in another case is the same question.** macOS's disk ignores case too. A file renamed from
`Foo.ts` to `foo.ts` without `git mv` stays `Foo.ts` in git's index and is listed as `foo.ts`, so git
names the one and a finding carries the other. From reading as well (the review of [bug 0812](./fixed/0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md)'s fix).

## Reproduction

On a Mac, in a repository with git's default configuration for macOS:

1. make `src/café.ts` with a decomposed name, holding a violation:
   `node -e "fs.writeFileSync('src/cafe\u0301.ts', …)"`;
2. commit it on a branch, and see what git names: `git diff --name-only -z main...HEAD | xxd`;
3. run `eess-ts check --changed` and, beside it, without `--changed`.

If the finding is in the second run and not in the first, this record is confirmed. The same three steps
with a committed `src/Foo.ts`, renamed by `mv src/Foo.ts src/foo.ts` and then changed and committed,
settle the other case.

## Root cause

`filter_to_changed` (`native/crates/eess-kernel-native/src/diff_aware.rs`) compares a finding's path
with git's names character for character.

## Fix

Not decided. Comparing both sides composed (Unicode's NFC) would keep the finding on macOS; on Linux,
where the two spellings are two files, it could keep a finding too many and never drop one, which is
the safe side for this filter. The same holds for comparing without case where the disk ignores it
(git's `core.ignorecase` says so). eess-md has the same question about headings and links:
[bug 0523](./0523-a-heading-in-nfd-form-misses-a-name-written-in-nfc.md) and
[bug 0560](./0560-a-link-that-differs-only-in-unicode-normalization-is-only-called-broken.md).

## Verification

- [ ] Measured on a Mac by the steps above; rejected if the finding is kept.
- [ ] Red test written first, in CI's macOS job, if it is confirmed.
