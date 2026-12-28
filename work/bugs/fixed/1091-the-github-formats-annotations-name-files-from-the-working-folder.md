# Bug 1091: the github format's annotations name files from the working folder

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-what-a-run-says`. Reproduced first on eess-py 1.0.0 as released (`eess` 1.0.6, from PyPI, Python 3.13), on the invented project below; the test through `python -m eess` red on that release, green on a wheel of the branch. What GitHub reads an annotation's file from is not documented and was inferred (Fix); GitHub's own record of this pull request's run shows the annotation on the file two folders down (Verification).
- **Severity:** Low. No verdict moves: the run exits 1 and the finding is in the log. The annotation, which is what the format is for, names a file the repository does not have, so nothing is shown on the pull request's diff.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28, whose Python lies in a subfolder of its repository; verified here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28
- **Scope:** the kernel's report, so `eess check --format github` and `eess-ts check --format github`, and each dialect's command that ends in it.

## Symptom

A repository whose Python project lies in a subfolder, `service/`. The README says to run "From the project's root"
(`packages/py/README.md:93`), so the command is run in `service/`:

```
$ cd service && eess check rules.py --format github
::error file=lending/loans.py,line=3,title=Architecture Violation%3A lending/one-desk::`os.getenv` is used here, …
```

GitHub reads `file=` from the repository's root, where the file is `service/lending/loans.py`. The annotation points
at no file.

## Reproduction

In a new, empty folder:

```bash
uv venv -q --python 3.13 && uv pip install -q eess-py==1.0.0
git init -q .
mkdir -p service/lending
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > service/pyproject.toml
: > service/lending/__init__.py
printf 'import os\n\nBRANCH = os.getenv("BRANCH")\n' > service/lending/loans.py
cat > service/rules.py <<'EOF'
from eess_py import project, references

p = project(".")
RULES = [
    references(p).that().reside_in("lending/**").should().not_read("os.environ", "os.getenv")
    .rule(id="lending/one-desk", because="settings are read in one place"),
]
EOF
cd service && ../.venv/bin/eess check rules.py --format github; echo "exit $?"
```

## Root cause

The pointers are to the code as fixed; the sentences say what it did before.

The github format wrote each finding's file as its path from the folder the command runs in
(`native/crates/eess-kernel-native/src/report.rs:281`, given the session's working folder).
Nothing asked where the repository's root is, though GitHub gives it to every step as `GITHUB_WORKSPACE`.

## Fix

In the github format a file is named from the repository's folder, which the run's environment gives as
`GITHUB_WORKSPACE`: where it is set, is a whole path and holds the file, the path is from there; else it is from the
working folder, as it was (`Folders::of`, `native/crates/eess-kernel-native/src/format_github.rs:57`). The session reads
the variable with the run's other ones (`native/crates/eess-kernel-native/src/session.rs:217`), and it joins the names a
host sends an engine (`ENV_READ`, `native/crates/eess-seam/src/lib.rs:95`), which the seam's test of every variable an
engine reads holds to the sources.

**What GitHub's pages say, and what they do not** (read 2026-12-28, as served):

- The page of workflow commands, under each of "Setting a notice message", "Setting a warning message" and "Setting an
  error message": "This message will create an annotation, which can associate the message with a particular file in
  your repository." Its table gives `file` as "Filename", with the default `.github`.
- The page of variables, of `GITHUB_WORKSPACE`: "The default working directory on the runner for steps, and the default
  location of your repository when using the [`checkout`](https://github.com/actions/checkout) action."
- **Neither says what an annotation's `file` is read from.** The only sentence of the first page that names
  `GITHUB_WORKSPACE` beside "relative" is about another thing (the file of workflow artifacts).

So that `file` is a path from the repository's folder is inferred: an annotation is on "a particular file in your
repository", and the adopter's, named from a subfolder, was shown on none. What GitHub attached an annotation of this repository's own CI to settled it: the file, at its path from the repository's root (Verification).

Decided, and why:

- **`GITHUB_WORKSPACE`, and not the nearest `.git` above the working folder** (the root a baseline is written from,
  [bug 1087](./1087-a-baseline-written-outside-a-git-repository-holds-absolute-paths.md)). A baseline's root must be
  the same on every machine, so it is found on the disk. An annotation is read by one reader, GitHub, in one place, a
  run of its own, and the variable is what that run says of where the repository lies; a folder with a `.git` of its
  own inside the checkout (a submodule, a fixture) would name the file from the wrong place. Outside a GitHub Actions
  run nobody reads an annotation, and the path is as it was.
- **Where the workspace does not hold the file, as it was.** A path that climbs out of the workspace is on no file of
  the repository either way.
- **The function `formatViolationsGitHub()` is stock's**, and is given no run: a caller that formats findings itself
  names the files from the working folder, as before. A finding whose `file` an eess-ts caller's own object holds is
  written by that object, as before.
- **Every dialect's command line**, for the report is the kernel's: `eess check`, `eess-ts check`, `eess-mermaid
check`, and a terminal's `.warn()` in a host's own run.

What an adopter with a project in a subfolder does: runs the command from the project's folder, as the README says;
nothing else. Two limits, neither met, said here:

- A checkout that is not at `GITHUB_WORKSPACE` (`actions/checkout` given a `path`) gets paths from the workspace,
  which begin with that `path`.
- On a Windows runner the workspace is a path of a drive (`D:\a\…`) and not one from `/`, so it is not taken, and the
  annotation's path is from the working folder, as before. The engine has no library for Windows (the README's "Run
  the job on Linux … or on macOS"), so no run of eess's there writes an annotation today.

## Verification

- [x] Red test written first: with `GITHUB_WORKSPACE` set to the repository's root and the command run in a subfolder, the annotation's `file=` is the path from the root; red on eess-py 1.0.0 as released (`packages/py/tests/test_cli.py`, `test_a_github_annotation_names_its_file_from_the_repository_and_not_from_the_working_folder`), green on a wheel of the branch.
- [x] Run outside GitHub (`GITHUB_WORKSPACE` not set), the path is as today (the same test; the kernel's `an_annotation_names_its_file_from_the_repository_s_folder`; every recorded case, unchanged).
- [x] `eess-ts check --format github` is run for the same and says the same: the seam's `a_github_annotation_names_its_file_from_the_workspace_for_either_command` runs both commands' ends before and after, and `packages/ts/tests/cli/what-a-run-says.test.ts` runs `eess-ts check` through `runCheck`: on the library of before the change the file was named `src/service.ts` whatever the workspace, and on the branch's it is named from the workspace that holds it. Each of its tests sets or unsets `GITHUB_WORKSPACE` itself.
- [x] The README says, beside `--format github`, where the annotations' paths are read from (`packages/py/README.md:125`; `docs/cli.md` for eess-ts).
- [x] Shown on GitHub, 2026-12-28: GitHub attached the annotation to the file two folders down. The pull request that added the step "An annotation of a run in a subfolder names its file from the repository" (`native/ci/annotation.py`, over the project in `native/ci/annotated`) wrote the annotation once, as a notice, at 99f48644. Read back from GitHub's own record of that run and not from a page (`gh api repos/nielspeter/eess/check-runs/161919115054/annotations`): the job `py-tests (3.12, 3.15)`, concluded success, <https://github.com/nielspeter/eess/actions/runs/52351181648/job/161919115054>, holds a `notice` with `path=native/ci/annotated/lending/loans.py`, `start_line=3` and the title "Architecture Violation: annotated/one-desk". (Its one other annotation is a runner's own `warning` at `.github`, line 2, with no title.) So `file=` is read from the repository's root, and the inference holds. The step stays and fails where the annotation does not begin `::error file=native/ci/annotated/lending/loans.py,line=3,`; it no longer writes the notice.

Deferred: none
