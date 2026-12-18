---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
---

`--changed`, and `check({ diff: diffAware() })`, run from a folder below the repository's top level
now keep the findings in the files the branch changed (bug 0811). Up to 1.0.4 such a run kept **no
finding** and passed: git names each changed file from the top level wherever it runs, and the filter
read the names from the working directory, so from `packages/app` it looked for
`packages/app/packages/app/src/bad.ts`. It printed that the findings were "outside the N changed
files", and `eess-ts check --changed` exited 0.

**Who is affected:** a run with `--changed` (or a `diff` from `diffAware()`) whose working directory
was not the repository's top level: a workspace package's folder in a monorepo, a script started
from `src`. A run from the top level was right, and is unchanged.

**What to do now:** upgrade, then run the check once without `--changed` from that folder: a finding
it shows was hidden by every `--changed` run there before, in CI and in a pre-commit hook alike.

Where git diffs but no work tree holds the folder (inside `.git`), the filter now filters nothing and
says so, as it does where git fails:
`[eess] Could not run git diff against 'main' (the working directory is not inside a work tree). All violations will be reported.`
Outside any repository nothing changes.

A changed file whose name git quotes (a byte outside ASCII, such as `café.ts`) is still never one of
the run's, from any folder: bug 0812, not fixed in this release. Until it is, run without `--changed`
where such names change.
