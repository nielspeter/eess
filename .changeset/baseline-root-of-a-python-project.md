---
'@nielspeter/eess-binding': patch
'eess-py': patch
---

`eess baseline` no longer writes a path of your machine into a baseline. Outside a git repository, a baseline kept in a subfolder of the project (`--output tools/baseline.json`) held each finding's file as an absolute path, so the same project in another folder matched none of its entries and reported every accepted finding as new, and `git init` alone changed every entry. The baseline's root is now, where no repository or workspace is above the baseline, the nearest folder that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`: each file is written from there, the project copied elsewhere still matches, and `git init` in the project's folder moves no entry.

Where the root does not hold a file the rules found (no repository and no project file above the baseline, and the files beside its folder), the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took and what to do, and nothing is written; before, it was written with your machine's paths.

A baseline inside a repository is written exactly as before, and `eess check --baseline` reads every baseline 1.0.0 wrote as it did: the root a file records is read first. Outside a repository, the next `eess baseline` of a baseline that lies in a subfolder, or under a `package.json` further up than the project's own file, writes new entries once (`No entry survived`). `eess-ts baseline` and `withBaseline()` do not change.
