# eess-py

## 1.1.3

### Patch Changes

- adba488: eess-py asks for the `eess` of this release, the one it is tested with. Nothing else changes.
- Updated dependencies [7d8a8f2]
- Updated dependencies [b7fb019]
- Updated dependencies [94f965f]
- Updated dependencies [e92453f]
- Updated dependencies [d1addf3]
- Updated dependencies [56f6174]
  - @nielspeter/eess@1.3.0

## 1.1.2

### Patch Changes

- ad2abfa: eess-py asks for the `eess` of this release, the one it is tested with. Nothing else changes.
- Updated dependencies [4a0f468]
- Updated dependencies [5cf0a98]
- Updated dependencies [4891913]
- Updated dependencies [16c7cea]
- Updated dependencies [6fae4ab]
  - @nielspeter/eess@1.2.0

## 1.1.1

### Patch Changes

- d8a2e62: **`eess-ts baseline` and `eess baseline` no longer empty your baseline when a run could not judge** (bug 1163). With one source file half written, eess-ts judges no rule, and eess-py none of those that select the file, so the findings you had accepted there are not found. The command took that for "all mended" and wrote the file without them: `Baseline updated: 1 → 0 entries`. The next `check --baseline` then failed on every one of them, and the list was gone unless git had it.

  Now the file is left as it is, the command says so and exits 1, as it did:

  ```
  Baseline NOT written: arch-baseline.json is as it was, 12 entries. No rule was judged, so nobody knows what there is to accept. Fix what is listed here, then write the baseline again:
  ```

  The same where only some of the rules could not be judged and the file would lose entries: they may be missing for that alone. That is a rule refused for a file it cannot read, one that examined nothing or could not tell of something it examined, and a rule file that did not load. Where the file would lose none, what the other rules found is written, as before, and so it is where the command only has a waiver without a reason to complain of. A finding that is mended leaves the file at the next run in which everything was judged.

  Who is affected: a script that runs `baseline` over a project with something that cannot be judged, and reads the file after exit 1. A file that would have lost entries is as it was. Where there was no file, there is none if every rule was refused; if only some were, or a rule file did not load, there is one of what the other rules found, which can be 0 entries. It accepts nothing but those.

- Updated dependencies [a32982b]
  - @nielspeter/eess@1.1.1

## 1.1.0

### Minor Changes

- d1a1ad4: eess-py: `and_()`, `or_()` and `not_()` over predicates of your own (`define_predicate()`), imported from `eess_py`. The kernel judges each combination: a "no" decides `and_()` and a "yes" decides `or_()`, whatever another function could not judge (`CannotJudge`); where none decides, what could not be judged fails the rule at that element, under `not_()` too. Each function is asked in the order written, once of an element, and none after the one that decided. A rule that took the three from `eess` was refused before (``satisfy() was given a function with `chain` ``).

  `eess` for Python gains `eess.internal.Combining`, the plan writer of a dialect whose engine reads no combination, which eess-py now needs: the two are installed together. Nothing an npm consumer of `@nielspeter/eess` can observe changes.

### Patch Changes

- ec417c4: `eess baseline` counts entries in the `(+, −)` it prints, as the numbers around its arrow do. Before, it counted each text of a file once, however many entries held it. So a new finding of a text the file already held was written into the baseline as `Baseline updated: 1 → 2 entries (+0, −0)`, with no word that the file now accepts it, and two of a file's three findings mended read `4 → 2 entries (+0, −0)`. They now read `(+1, −0). The +1 are findings this file now accepts that it did not before.` and `(+0, −2)`. Read the `+` before you commit a baseline written again: if you committed one after 1.0.0 printed `+0` beside an arrow that went up, it took in that many findings. `eess check --baseline` was right throughout and failed on the new finding. `eess-ts baseline` does not change.
- 1e72719: `eess baseline` no longer writes a path of your machine into a baseline. Outside a git repository, a baseline kept in a subfolder of the project (`--output tools/baseline.json`) held each finding's file as an absolute path, so the same project in another folder matched none of its entries and reported every accepted finding as new, and `git init` alone changed every entry. The baseline's root is now, where no repository or workspace is above the baseline, the nearest folder that holds the project's `pyproject.toml`, `setup.py` or `setup.cfg`: each file is written from there, the project copied elsewhere still matches, and `git init` in the project's folder moves no entry.

  Where the root does not hold a file the rules found, whatever the root was found by, the baseline is refused by the name `baseline-root-holds-not-every-file`, with the root it took and what to do, and nothing is written; before, it was written with your machine's paths and `eess baseline` exited 0. That is so inside a repository too: a `project()` that names a folder outside the repository, or a baseline under a nested `.git`, is refused where it was written. A file spelled through another folder (`tools/../app/m.py`), with `./`, a doubled `/` or a trailing one is read as the file it names before it is tested, written and known: it is one text with its plain spelling. A file spelled plainly, which is every file eess-py reports, is known by the hash 1.0.0 gave it.

  A baseline inside a repository is written exactly as before where the repository holds every file found, and `eess check --baseline` reads every baseline 1.0.0 wrote as it did: the root a file records is read first. Outside a repository, the next `eess baseline` of a baseline that lies in a subfolder, or under a `package.json` further up than the project's own file, writes new entries once (`No entry survived`). `eess-ts baseline` and `withBaseline()` do not change.

- e4d7370: `--format github` names a file from the repository's folder, in every dialect's command line. In a GitHub Actions run a project in a subfolder of its repository, checked from its own folder, got annotations with `file=` written from that folder, which GitHub showed on no file. The path is now written from `GITHUB_WORKSPACE` where it is set and holds the file, so the annotation is shown on the pull request's file. Where the variable is not set, or does not hold the file, the path is from the folder the command runs in, as before; `formatViolationsGitHub()` called by your own code is unchanged. Two limits: a checkout that is not at the workspace (`actions/checkout` with a `path`) gets paths that begin with that `path`, and a Windows runner, whose workspace is a path of a drive, keeps the path from the working folder. GitHub's pages do not say what `file=` is read from, so this is inferred, and a step of this repository's own CI holds it.
- f8b3e80: One `eess check` reads a project once, however many rule files name it (bug 1083). Each rule file's `project()` made a
  handle of its own, so two rule files cost twice one, and a helper module that held the one `p` did not help. Within a run
  every project is now judged on the run's one handle, which keeps a read by the folder, `script_dirs`, `ignore`, the roots
  and the runs it was made with: rule files that name the same project share its read, and projects that are read otherwise
  do not. Nothing is kept after the run. Within two seconds of a change to the project each rule still reads it again, as
  before. `clear()` of one project in a run forgets the read of every project of that run.
- 846b76b: eess-py's README says what an adopter of 1.0.0 needed and did not find: which command installs it in a project that uv keeps from a lock (`uv add --dev eess-py`, or `uv add --group test eess-py` where CI installs that group; the next `uv sync` removes what `uv pip install` put there), that `.rule()` takes `docs=` and where it is shown, that a glob takes alternatives in braces (`do_not_reside_in("app/{db,migrations}.py")`), what the line "the rule that looked at least" is for, and what a waiver with no reason and a waiver left over a clean line do. The package's code is unchanged. It is a `patch` and not `none` because the README is the page PyPI shows, and it is the page that misled the first adopter: with `none` it would stay up until something else shipped.

  The Python packages say what "Beta" promises, where they said "in the making: what a rule says may still change": a fix can turn a run that was wrongly green red in any release, and each such change is named in the changelog; anything else that changes what a rule says is a major version. That is on the pages PyPI shows for `eess-py`, `eess-md`, `eess-gherkin`, `eess-mermaid` and `eess-crossvalidate`, and each one's summary line says "Beta". Nothing an npm consumer of the four `@nielspeter` packages can observe changes: the bump is for their Python pages.

- 9d2f971: eess-py: `eess check` now says which folders the project's modules are imported from, and why each is one. A line under the summary names the first eight that every run of pytest shares and the first three that single runs add, each with its reason (the project's folder, a `src` layout its build backend installs, what a bare `pytest` would collect, pytest's `pythonpath`, a folder in `script_dirs`), and counts the rest; in `--format json` it is one of the `notes`. A folder nobody named can be a root, because a file in it has a name pytest collects, and nothing in the report said so before.

  An import that is one file or another "by which root comes first" now names the two roots, each with its reason. Its `Fix:` is now "Give the modules names of their own". It no longer says to "leave the other folders out of the roots", which no option does, nor to judge one folder alone, which judges another project. What does undo a root, and when that is wrong, depends on how your code is run: "Which folders an import is looked up in" in `docs/python.md` says it, and the `Fix:` names that page.

  Two other findings about the roots no longer say to set `project(root=…)` to one of the folders: of an import where too many roots hold modules of one name to try every order of them, and of a file that no order of the roots loads as the module it is. Done, it judged another project, and a run could pass with the violation still there. Each still says what is right: give the modules, or the package, names of their own.

  The words of these findings and of their `Fix:` change, and every report has one more line. In `--format json` the new note stands before the notes of the single rules, so anything that reads `notes` by position finds those one place later. No verdict changes.

- bf306a6: The summary of `check` counts as failing only a rule that has a finding left, in every dialect's command line. With `--baseline` (and with `--changed`), a rule whose every finding was held back was still counted: three rules, two of them with an accepted finding each and one new finding of the third, read `3 of 3 rules failing · 1 violation`. It now reads `1 of 3 rules failing · 1 violation`. The findings shown and the exit code were right and do not change; a run with no baseline and no `--changed` says what it said.
- Updated dependencies [3bb8523]
- Updated dependencies [6ed8b5d]
- Updated dependencies [06cc653]
- Updated dependencies [d1a1ad4]
  - @nielspeter/eess@1.1.0
