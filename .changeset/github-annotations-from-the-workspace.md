---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
'eess-py': patch
---

`--format github` names a file from the repository's folder, in every dialect's command line. In a GitHub Actions run a project in a subfolder of its repository, checked from its own folder, got annotations with `file=` written from that folder, which GitHub showed on no file. The path is now written from `GITHUB_WORKSPACE` where it is set and holds the file, so the annotation is shown on the pull request's file. Where the variable is not set, or does not hold the file, the path is from the folder the command runs in, as before; `formatViolationsGitHub()` called by your own code is unchanged. Two limits: a checkout that is not at the workspace (`actions/checkout` with a `path`) gets paths that begin with that `path`, and a Windows runner, whose workspace is a path of a drive, keeps the path from the working folder. GitHub's pages do not say what `file=` is read from, so this is inferred, and a step of this repository's own CI holds it.
