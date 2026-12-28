---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

`eess baseline` no longer writes a path of your machine into a baseline. Outside a git repository, a baseline kept in a subfolder of the project (`--output tools/baseline.json`) held each finding's file as an absolute path, so the same project in another folder matched none of its entries and reported every accepted finding as new, and `git init` alone changed every entry. The baseline's root is now, where no repository or workspace is above the baseline, the nearest folder that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`: each file is written from there, the project copied elsewhere still matches, and `git init` in the project's folder moves no entry.

Where the root does not hold a file the rules found, whatever the root was found by, the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took and what to do, and nothing is written; before, it was written with your machine's paths and `eess baseline` exited 0. That is so inside a repository too: a `project()` that names a folder outside the repository, or a baseline under a nested `.git`, is refused where it was written. A file spelled through another folder (`tools/../app/m.py`), with `./`, a doubled `/` or a trailing one is read as the file it names before it is tested, written and known: it is one text with its plain spelling. A file spelled plainly, which is every file eess-py reports, is known by the hash 1.0.0 gave it.

A baseline inside a repository is written exactly as before where the repository holds every file found, and `eess check --baseline` reads every baseline 1.0.0 wrote as it did: the root a file records is read first. Outside a repository, the next `eess baseline` of a baseline that lies in a subfolder, or under a `package.json` further up than the project's own file, writes new entries once (`No entry survived`). `eess-ts baseline` and `withBaseline()` do not change.
