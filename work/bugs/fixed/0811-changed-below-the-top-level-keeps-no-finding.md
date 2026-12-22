# Bug 0811: `--changed` run below the repository's top level keeps no finding

## Status

- **State:** Fixed — 2026-12-18, on `fix/diff-aware-subfolder`: the kernel's filter reads git's
  names from the top level of the work tree, whatever `diff.relative` says and in a linked
  worktree's hook too, and refuses by name where it cannot tell that top level.
- **Severity:** High — **false green.** `eess-ts check --changed` and `check({ diff: diffAware() })`
  run from a folder below the repository's top level (a workspace package, the ordinary place in a
  monorepo) kept no finding and exited 0, over a violation in the file the branch changed. The note
  it printed said the finding was "outside the 1 changed file", which it was not.
- **Origin:** self-found · a reviewer's reading of the kernel's filter, reproduced here on the
  released build. **Number:** `npm run next-number` gave 0759; numbers up to 0797 are held on
  unmerged branches, and other agents were told to take numbers above 0800 at the same time, so this
  record takes 0811 and the record it filed beside it takes
  [0812](../0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md).
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-18

## Symptom

eess-ts 1.0.4 from npm, an npm workspace with `packages/app` holding the rule file
(`functions(p).should().notContain(call('eval'))`), a branch `feature` that adds
`packages/app/src/bad.ts`, which calls `eval`. `git diff --name-only main...HEAD` names
`packages/app/src/bad.ts`, from either folder.

| run from       | command                                              | 1.0.4                                              |
| -------------- | ---------------------------------------------------- | -------------------------------------------------- |
| top level      | `eess-ts check packages/app/arch.rules.ts --changed` | the finding at `packages/app/src/bad.ts:1`, exit 1 |
| `packages/app` | `eess-ts check arch.rules.ts`                        | the finding at `src/bad.ts:1`, exit 1              |
| `packages/app` | `eess-ts check arch.rules.ts --changed`              | **`✓ … 0 failing`, exit 0**                        |
| top level      | `check({ diff: diffAware('main') })` in a script     | throws `ArchRuleError`, 1 violation                |
| `packages/app` | the same script                                      | **does not throw**                                 |

The `packages/app` run with `--changed` printed:

```
[eess] Diff-aware mode suppressed 1 finding outside the 1 changed file (diffed against 'main'). Those findings are real and still present — this run did not check them. Re-run without diff-aware mode to see every finding.

✓ eess-ts — 1 rule across 1 file · 0 failing (297ms)
```

The same defect on 1.0.4 through a hook: a pre-commit hook in a **linked worktree** that runs
`cd packages/app && eess-ts check arch.rules.ts --changed` printed `✓ … 0 failing` and let the commit
through (the same hook in the main work tree failed it, as it should). git runs every hook of a
linked worktree with `GIT_DIR` set and no `GIT_WORK_TREE`, and then reads the working directory as
the top level, so `cd packages/app` moved git's top along with it. Measured by the review of the
pull request; this record first claimed the case was handled, which was wrong.

eess-md has no command line and eess-mermaid's has no `--changed`; both reach the filter only
through the kernel's `diffAware()` handed to `check({ diff })`, which is the one filter measured
above.

## Reproduction

Red first, through both public doors:

- the built CLI in an npm workspace, from `packages/app`:
  `packages/ts/tests/cli/changed-below-the-top-level.test.ts` ·
  `it('reports the finding in a changed file when run from a workspace package folder')` — on 1.0.4's
  engine it printed the clean summary and exited 0;
- the kernel's filter: `native/crates/eess-kernel-native/src/diff_aware.rs` ·
  `a_changed_file_is_named_from_the_top_level_wherever_git_runs` — on 1.0.4's engine the filter held
  `…/packages/app/packages/app/src/b.ts`;
- the hook, as git runs it: `it('a pre-commit hook in a linked worktree that checks from a package folder refuses the commit')`,
  a real hook in a real linked worktree, and in the kernel
  `a_hook_s_git_dir_does_not_make_the_working_directory_the_top_level` — both red on the first fix's
  engine, which left this path as 1.0.4 had it.

## Root cause

`diff_aware` (`native/crates/eess-kernel-native/src/diff_aware.rs`) runs
`git diff --name-only <base>...HEAD` in the session's working directory and resolved each name
against that directory. git prints each name relative to the top level of the work tree, wherever
it runs, so from `packages/app` the filter held `packages/app/packages/app/src/bad.ts`, a file that
does not exist, and every finding was "outside" it.

Stock eess 8595143 did the same: the lab recorded it as a case, "from a folder below the
repository's root, git's paths are read from the working directory"
(`native/conformance/cases/kernel/diffAware.json`, key `f415d4adecd5`), so the native engine copied
the defect faithfully and its suite pinned it.

## Fix

- **Read git's names from the top level.** After a diff that names files, the filter asks git, in
  the same folder, `git rev-parse --is-inside-work-tree --show-cdup` and resolves each name against
  the working directory joined with that way up. `--show-cdup` and not `--show-toplevel`: the way up
  keeps the working directory's own spelling, so a folder reached through a link (macOS's `/tmp`)
  gives the same paths as before, where `--show-toplevel` answers with links resolved. `--relative`
  was not taken: it drops every changed file outside the working directory, and a finding's
  `relatedFiles` ([bug 0239](./0239-a-cluster-finding-carries-one-file-so-diff-aware-drops-the-rest.md))
  may lie there.
- **Names that are never relative.** The diff is asked as `git -c diff.relative=false diff …`. With
  `diff.relative` set in the user's configuration, git names each file from the working directory and
  leaves out every file outside it; the first version of this fix then resolved `src/bad.ts` against
  the top level and kept no finding, a false green it made (1.0.4 was right there). The `-c` form and
  not `--no-relative`: a git older than the option ignores the unknown key.
- **A hook's `GIT_DIR`.** Told the repository (`GIT_DIR`) and not its work tree (`GIT_WORK_TREE`),
  git reads the working directory as the top level, and `--show-toplevel` answers the working
  directory too (measured, so it is no help here). There the filter asks again with neither set
  (`git rev-parse --absolute-git-dir --is-inside-work-tree --show-cdup`, as git finds the repository
  from the folder itself) and takes that way up only where it finds the same repository. Where it
  finds another, or none, it refuses by name: `GIT_DIR is set without GIT_WORK_TREE, so git reads the
working directory as the top level, and the repository found from it is not GIT_DIR's`. That
  refuses, rather than passes, a `GIT_DIR` that names a repository whose work tree is not above the
  folder (a dotfiles repository run without `GIT_WORK_TREE`), where only the user knows the top.
- **Refuse where no work tree holds the folder.** Inside `.git` git still diffs, and `--show-cdup`
  answers nothing; `--is-inside-work-tree` answers `false` there. The filter then filters nothing and
  says why: `[eess] Could not read git's changed names against 'main' (the working directory is not inside a work tree). All violations will be reported.`
  Outside any repository nothing changes: git's diff fails first, and stock's line names it
  (`Could not run git diff against 'main' (…)`).
- **Measured layouts:** the top level, a folder below it, a linked worktree's folder, a submodule's
  folder, a hook in a linked worktree (from its top and from a folder below) and `diff.relative`
  set (from the top and from a folder below) each name the changed file by its own path.
  Where neither the repository nor the work tree is named, git finds both from the folder, as
  before.
- **The recorded case.** Stock's answer for `f415d4adecd5` is the defect, and stays recorded; native's
  answer is pinned in `native/conformance/cases/kernel/decided.json` under this record. The Rust
  runners took only a lab finding as a pin's record; they now also read a `bug NNNN` of this
  repository, as `replay/decided.mjs` has since
  [bug 0725](./0725-eess-ts-loads-and-installs-ts-morph-its-checker-does-not-need.md)
  (`native/conformance/replay/decided.rs`, `native/conformance/SCHEMA.md`).

Not in this fix: a changed file whose name git quotes (any byte outside ASCII, under git's default
`core.quotePath`) is never one of the run's either, from any folder. Its own record is
[bug 0812](../0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md). An empty diff is still
taken as "nothing changed" before the top level is asked, inside `.git` too: whether an empty diff
can be trusted is [bug 0221](../0221-diffaware-cannot-tell-no-changes-from-wrong-base.md)'s question.
From a superproject, a changed submodule is one name (its folder), so no file inside it is kept;
nothing here changes that.

## Verification

- [x] Red test written first: the two above, red on 1.0.4's engine for the reason in Root cause,
      green after.
- [x] Beside them, green before and after: from the top level the same finding is kept
      (`it('reports the same finding when run from the repository top level')`); outside any
      repository every finding is reported with the named line
      (`it('outside any repository reports every finding and says git could not answer')`).
- [x] The kernel: a linked worktree and a submodule (`a_worktree_and_a_submodule_are_each_their_own_top_level`),
      and a folder inside `.git` refused by name (`a_folder_no_work_tree_holds_filters_nothing_and_says_why`).
- [x] The review's two false greens, each red first on the first fix's engine and green after:
      `diff.relative` (`it('keeps the finding from a package folder when git is configured to diff relative to it')`,
      and `a_relative_diff_configuration_does_not_move_the_names`, with a changed file outside the
      folder too), and the linked worktree's hook (the two tests under Reproduction; the kernel's
      also refuses a `GIT_DIR` whose repository is not found from the folder).
- [x] The recorded case's new answer pinned under this record; the Rust runner's test of a pin's
      record covers a `bug NNNN` with a record and one without.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's head.

Deferred: none — the quoted names are [bug 0812](../0812-a-changed-file-git-quotes-is-never-one-of-the-runs.md)'s,
a separate root cause found on the same path.
