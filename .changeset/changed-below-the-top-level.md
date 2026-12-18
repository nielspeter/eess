---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
---

`--changed`, and `check({ diff: diffAware() })`, run from a folder below the repository's top level
now keep the findings in the files the branch changed (bug 0811). Up to eess-ts 1.0.4 (the kernel
`@nielspeter/eess` and `@nielspeter/eess-binding` 1.0.3), such a run kept **no finding** and passed.
git names each changed file from the top level wherever it runs, and the filter read the names from
the working directory, so from `packages/app` it looked for `packages/app/packages/app/src/bad.ts`.
It printed that the findings were "outside the N changed files", and `eess-ts check --changed`
exited 0.

**Who is affected:** a run with `--changed` (or a `diff` from `diffAware()`) whose working directory
was not the repository's top level: a workspace package's folder in a monorepo, a script started from
`src`, and a pre-commit hook that changes into a package's folder first, in the main work tree or in
a linked worktree (where git gives every hook `GIT_DIR`). A run from the top level was right, and is
unchanged.

**What to do now:** upgrade, then run the check once without `--changed` from that folder: a finding
it shows was hidden by every `--changed` run there before, in CI and in a pre-commit hook alike.

The filter now reads git's changed names the same way whatever your git configuration says:
`diff.relative` set no longer changes which files count as changed. Where it cannot tell the work
tree's top level, it filters nothing and says why, as it does where git fails:

- inside `.git`:
  `[eess] Could not read git's changed names against 'main' (the working directory is not inside a work tree). All violations will be reported.`
- with `GIT_DIR` set and no `GIT_WORK_TREE`, from a folder whose own repository is another one (or
  none): the same line, naming that cause. Set `GIT_WORK_TREE` there.

Outside any repository nothing changes.

A changed file whose name git quotes (a byte outside ASCII, such as `café.ts`) is still never one of
the run's, from any folder: bug 0812, not fixed in this release. Until it is,
`git config core.quotePath false` keeps such names unquoted; a name holding a `"`, a `\` or a control
character is quoted regardless, so run without `--changed` where such names change.
