# Bug 1091: the github format's annotations name files from the working folder

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, from PyPI, Python 3.13), on an invented project; the cause read at the release's sources. No red test written. What GitHub does with such an annotation is as its documentation says and as the adopter saw; it was not run on GitHub here.
- **Severity:** Low. No verdict moves: the run exits 1 and the finding is in the log. The annotation, which is what the format is for, names a file the repository does not have, so nothing is shown on the pull request's diff.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28, whose Python lies in a subfolder of its repository; verified here on an invented project
- **Reported:** 2026-12-28
- **Scope:** the kernel's report, so `eess check --format github` and, by reading, `eess-ts check --format github`; eess-ts was not run here.

## Symptom

A repository whose Python project lies in a subfolder, `service/`. The README says to run "From the project's root"
(`packages/py/README.md:67`), so the command is run in `service/`:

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

The github format writes each finding's file as its path from the folder the command runs in
(`format_shown_github`, given the session's working folder: `native/crates/eess-kernel-native/src/report.rs:280`).
Nothing asks where the repository's root is, though the kernel finds it for a baseline
(`discover_identity_root`, `native/crates/eess-kernel-native/src/baseline.rs:44`), and GitHub gives it to every step as
`GITHUB_WORKSPACE`.

## Fix

Not built; the direction only. In the github format a file is named from the repository's root: `GITHUB_WORKSPACE`
where it is set and holds the file, else the path as today. What an adopter can do until then is run the command from
the repository's root with `project()` given the project's folder, which the README says for an editor and not for
this ([bug 1090](./fixed/1090-six-things-the-python-pages-do-not-say-or-say-wrongly.md) is the pages' other gaps).

## Verification

- [ ] Red test written first: with `GITHUB_WORKSPACE` set to the repository's root and the command run in a subfolder, the annotation's `file=` is the path from the root; red today.
- [ ] Run outside GitHub (`GITHUB_WORKSPACE` not set), the path is as today.
- [ ] `eess-ts check --format github` is run for the same and says the same, or its difference is recorded.
- [ ] The README says, beside `--format github`, where the annotations' paths are read from.

Deferred: none
