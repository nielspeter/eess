# Bug 0916: a changed file behind a symbolic link is not one of the run's

## Status

- **State:** Draft — reproduced on eess-ts 1.0.5 from npm, 2026-12-23; no red test, not fixed.
- **Severity:** High — **false green**: `--changed` drops every finding in such a file and exits 0. It
  needs a source file, or a folder of them, that the project reaches through a link kept in the
  repository.
- **Origin:** self-found · the review of
  [bug 0812](./fixed/0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md), on the same path; a
  separate cause, so recorded here and not folded into that fix.
- **Reported:** 2026-12-23

## Symptom

The project's `src` holds a link, the branch changes the file behind it, and the link itself is
unchanged. Over a rule that forbids `eval`:

| the link                       | `git diff --name-only` | without `--changed` | with `--changed`      |
| ------------------------------ | ---------------------- | ------------------- | --------------------- |
| `src/link.ts` → `../real/x.ts` | `real/x.ts`            | 1 finding, exit 1   | 0 failing, **exit 0** |
| `src/linked` → `../real`       | `real/x.ts`            | 1 finding, exit 1   | 0 failing, **exit 0** |

stderr says the finding is "outside the 1 changed file". The fix of
[bug 0812](./fixed/0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md) does not change it. Every
dialect asks the same filter.

## Reproduction

1. In a repository with `real/x.ts` and the link, both committed on `main`, and `{ "include": ["src"] }`;
2. on a branch, make `real/x.ts` call `eval`, and commit;
3. run `eess-ts check arch.rules.ts --changed --base main`, and the same without `--changed`.

## Root cause

A finding carries the path the project was walked by, the link's. git names a file by its own path. The
filter (`filter_to_changed` in `native/crates/eess-kernel-native/src/diff_aware.rs`) compares the two as
texts and resolves neither.

## Fix

Not decided. The likely shape: where a finding's path is not among the changed files, compare the file it
resolves to as well, so that a link adds a way to be kept and never one to be dropped. A link that is
itself changed is kept today, by its own name, and must stay so.

A check that is green today can then turn red, so its changeset says so.

## Verification

- [ ] Red test written first: both rows of the table through the built CLI, in a repository made for the
      test.
- [ ] A finding in an unchanged file behind a link is still dropped.
