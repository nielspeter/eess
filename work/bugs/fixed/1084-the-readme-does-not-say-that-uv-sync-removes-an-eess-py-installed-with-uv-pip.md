# Bug 1084: the README does not say that `uv sync` removes an eess-py installed with `uv pip`

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-eess-py-pages`: the README's first section says which command installs eess-py by who keeps the environment, and that the next `uv sync` removes what `uv pip install` put there; `docs/python.md` says the same where it installs the other dialects. Reproduced first with uv 0.13.1 and eess-py 1.0.0 from PyPI, in an invented project.
- **Severity:** Low. Documentation only: nothing eess-py does is wrong, and what uv does is uv's own, documented behaviour. The first outside user lost the command a minute after the first rule ran.
- **Origin:** inbound · the trial of eess-py 1.0.0 on a second Python adopter, 2026-12-28; verified here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

`packages/py/README.md:11` opens its first section with "`pip install eess-py` (or `uv add --dev eess-py`) is all of this
section". In a project that uv manages, a reader who takes the first of the two writes it as uv spells pip:

```
$ uv pip install eess-py==1.0.0
 + eess==1.0.6
 + eess-binding==1.1.0
 + eess-py==1.0.0
$ uv sync
Uninstalled 3 packages in 0.51ms
 - eess==1.0.6
 - eess-binding==1.1.0
 - eess-py==1.0.0
```

`uv sync` makes the environment what the lock says, and the lock does not hold eess-py. The `eess` command is gone, with
no word of eess's. `uv add --dev eess-py` is the way that lasts (it writes a `dev` group and the lock), and the README
names it, as the second of two that read as equal.

## Reproduction

```bash
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\ndependencies = []\n' > pyproject.toml
uv sync && uv pip install eess-py==1.0.0 && ls .venv/bin | grep eess   # eess
uv sync && ls .venv/bin | grep -c eess                                  # 0
uv add --dev eess-py==1.0.0 && uv sync && ls .venv/bin | grep eess      # eess
```

## Root cause

The sentence names two commands as one choice. They are a choice by who manages the environment: pip where the
environment is the reader's own, `uv add --dev` where uv keeps it from a lock. The rest of the section describes uv's
way only, for a build newer than the last release.

## Fix

Written, as three cases where the sentence was (uv with a lock, CI that installs named groups, an environment of the reader's own). As first proposed, one line under the sentence: in a project uv manages, `uv add --dev eess-py`, for `uv sync` removes what
`uv pip install` put there. `docs/python.md` says the same where it installs the other dialects (its lines of
`pip install` and `uv add --dev`).

## Verification

- [x] `packages/py/README.md` says which of the two commands a uv project takes, and why the other does not last. The reproduction above was run again as written (uv 0.13.1): `uv sync` after `uv pip install` uninstalls the three packages, and after `uv add --dev` keeps them.
- [x] `docs/python.md`'s install lines say the same, and name the README's section.

Deferred: none
