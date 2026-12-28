# Bug 1087: a baseline written outside a git repository holds absolute paths

## Status

- **State:** Fixed — 2026-12-28, on the branch `fix-what-a-run-says`. Reproduced first on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on the invented project below; red tests through `python -m eess` on that release, green on a wheel of the branch, where the reproduction below writes `"root": ".."` and `lending/loans.py`, matches 1 of 1 in the copy, and `git init` gives `(+0, −0)`.
- **Severity:** Medium. A false red, and no false green: a baseline written in a folder with no git repository above it, into another folder than the one the command runs in, matches nothing anywhere else, and every accepted finding is reported as new. Nothing says so when the file is written.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; verified here on an invented project
- **Reported:** 2026-12-28 · **Fixed:** 2026-12-28

## Symptom

A project folder that is no git repository and lies under none (an unpacked archive, a copy made for a trial, a build
context). The rule file and the baseline are kept in `tools/`, and the command is run from the project's folder:

```
$ eess baseline tools/rules.py --output tools/baseline.json
Baseline created: 1 entry accepted (no previous baseline).
$ cat tools/baseline.json
  "root": ".",
      "file": "/home/…/one/lending/loans.py",
      "hash": "f0646744eea5179a",
      "subject": "1f4e51834f90e93a"
```

The path is the machine's, and the hash is made of it: the same project in another folder gives another hash. The same files copied to another folder:

```
$ eess check tools/rules.py --baseline tools/baseline.json
  Baseline at …/moved/tools/baseline.json matched 0 of its 1 entry against 1 finding(s) in this run, so every one of them is being reported as new. …
✗ eess — 1 rule across 1 file · 1 of 1 rule failing · 2 violations · 0 held back by the baseline
```

The message is fair (its third likely cause is "a different repository root"). The file is what is wrong.

Two things beside it, in the first folder:

- `--output baseline-here.json`, in the folder the command runs in: `"root": "."`, `"file": "lending/loans.py"`, another
  hash (`6230eaf552e90c06`). Relative, and what a reader expects.
- `git init` and nothing else, then the first command again: `Baseline updated: 1 → 1 entry (+1, −1). No entry survived`,
  with `"root": ".."`, `"file": "lending/loans.py"` and that second hash. What a finding is known by turns on whether a
  `.git` lies above it.

The adopter met it by mending one finding in a scratch copy to see what the baseline would say: the answer was
`(+4, −5)` where `(+0, −1)` was true (its figures).

## Reproduction

In a new, empty folder with no git repository above it:

```bash
uv venv -q --python 3.13 ../venv-1087 && uv pip install -q --python ../venv-1087/bin/python eess-py==1.0.0
eess=$(realpath ../venv-1087/bin/eess)
mkdir -p lending tools
printf '[project]\nname = "library"\nversion = "0.1.0"\nrequires-python = ">=3.12"\n' > pyproject.toml
: > lending/__init__.py
printf 'import os\n\nHOME = os.environ["HOME"]\n' > lending/desk.py
printf 'import os\n\nBRANCH = os.getenv("BRANCH")\n' > lending/loans.py
cat > tools/rules.py <<'EOF'
from pathlib import Path

from eess_py import project, references

p = project(str(Path(__file__).resolve().parents[1]))
RULES = [
    references(p).that().reside_in("lending/**").and_().do_not_reside_in("lending/desk.py")
    .should().not_read("os.environ", "os.getenv")
    .rule(id="lending/one-desk", because="settings are read in one place"),
]
EOF
$eess baseline tools/rules.py --output tools/baseline.json
grep -E '"root"|"file"|"hash"' tools/baseline.json     # "root": ".", and an absolute path
here=$PWD && cp -r "$here" "$here-moved" && cd "$here-moved"
$eess check tools/rules.py --baseline tools/baseline.json --format terminal   # matched 0 of its 1 entry; exit 1
cd "$here"
$eess baseline tools/rules.py --output baseline-here.json
grep -E '"root"|"file"|"hash"' baseline-here.json      # "root": ".", a relative path, another hash
git init -q . && $eess baseline tools/rules.py --output tools/baseline.json    # (+1, −1). No entry survived
grep -E '"root"|"file"|"hash"' tools/baseline.json     # "root": "..", the relative path
```

The environment is made beside the folder and not in it, so that the copy holds the project alone.

## Root cause

The pointers are to the code as fixed; the sentences say what it did before.

A baseline's paths and hashes are written from an identity root, and the root is looked for upward from the folder
the baseline file lies in (`generate_baseline_as`, `native/crates/eess-kernel-native/src/baseline.rs:1767`; the root at
`native/crates/eess-kernel-native/src/baseline.rs:1781`). The walk (`discover`, `native/crates/eess-kernel-native/src/baseline.rs:62`) stops at the first
folder with a `.git`, one of five workspace markers of Node's package managers (`WORKSPACE_MARKERS`,
`native/crates/eess-kernel-native/src/baseline.rs:24`) or a `package.json` that declares workspaces, and else answers the nearest
`package.json`'s folder. Where it found none of them it answered the folder it started in
(`native/crates/eess-kernel-native/src/baseline.rs:97`): here `tools/`.

A finding's file is then written from that root by taking the root off its front
(`to_portable_path`, `native/crates/eess-kernel-native/src/baseline.rs:121`). A file that does not lie under the root
keeps its whole path, and the hash is made of it.

A Python project has none of Node's markers. Without git its root was the baseline's own folder, whatever that is, and
every finding outside that folder was absolute. That the root is found from the baseline's folder and not from the
project's, and that no marker of a Python project (`pyproject.toml`) counted, is the kernel's as eess-ts made it; the
`eess` command took it over with the file ([plan 1063](../../plans/completed/1063-a-baseline-for-rules-written-in-python.md)).

## Fix

Both directions the record named, for the baseline `eess baseline` writes (`"identity": "file-and-count"`, the one
whose hash holds the file) and for no other:

- **A Python project's own file marks the root** (`PYTHON_PROJECTS`, `native/crates/eess-kernel-native/src/baseline.rs:46`;
  `Identity::root_above`, `native/crates/eess-kernel-native/src/baseline.rs:951`): `pyproject.toml`, `setup.py` or `setup.cfg` counts
  as a package's file, as `package.json` does in the same walk. The order is the family's: a repository or a workspace
  above the baseline is the root, as it was; where none is, the nearest folder that holds a package's file; where none
  is either, the baseline's own folder. The root is still looked for from the baseline's folder and still recorded in
  the file, from that folder.
- **No path of this machine is written** (`Identity::outside`, `native/crates/eess-kernel-native/src/baseline.rs:961`): a finding
  whose file the root does not hold refuses the whole baseline by the name `baseline-root-holds-not-every-file`, before
  anything is written and with a file that was there left as it was. The message names the file, the root taken and
  what it was found by (or that nothing was found), and says to write the baseline into the folder that holds the
  files, or one above it.

What was decided, and why:

- **The root is not the folder the command runs in, and not the folder `project()` names.** The first makes what a
  finding is known by turn on where a person stood; the second is not the kernel's to know
  ([ADR-013](../../../adr/013-the-kernel-takes-the-fact-not-the-project.md)), and one run may hold rules of several
  projects. The family already answers "the repository, the workspace, or the nearest package": a Python project's
  package file is the same answer in Python's words.
- **Refused, not written with `..`.** A path that climbs out of the root is relative, but which folder it climbs from
  is the baseline's own, an accident of where the file was put; and a file on another drive has no such path. The
  refusal says what to do and costs one `--output`.
- **A file is read as the file it names before it is tested, written and hashed** (`from_root`,
  `native/crates/eess-kernel-native/src/baseline.rs:113`): `tools/../app/m.py` under the root `tools` is `app/m.py`
  beside it and refused, and a path that still climbs (`../app/m.py`) is refused as one from the disk's root is. "Never
  `..`" is the kernel's promise, and does not rest on what a host sends (eess-py's `project()` resolves its folder, so no such file came from it). A file spelled with `./`, a doubled `/` or a trailing one is one text with its plain spelling too. A file spelled plainly is hashed as it was: the kernel's test holds the hash and the subject that eess-py 1.0.0 as released wrote for one finding (`6230eaf552e90c06`, `cceb08ba8c7cecd7`, read from the file it wrote), and a change to the hash's text is red there.
- **eess-ts's root and file do not move.** `discoverIdentityRoot` reads no file of Python's, and a baseline that knows
  a finding by its rule and text alone writes each file as it always did. Its recorded cases are unchanged.

What moves for a baseline `eess baseline` wrote with 1.0.0:

- **Nothing where a repository or a workspace is above the baseline and holds every file found**, which a committed
  baseline has unless its rules read a folder outside the repository: the walk stops there before a package's file is
  asked.
- **Refused under any root**, where it was written with this machine's paths and exited 0: a baseline whose root,
  found by a `.git`, a workspace's file or a package's, does not hold a file the rules found (a `project()` naming a
  folder outside the repository; a baseline under a nested `.git` or `nx.json`).
- **Nothing on `eess check`**, anywhere: a file's recorded `root` is read before any walk, so a baseline written by
  1.0.0 matches as it did (one with this machine's paths in it still matches on this machine only).
- **On the next `eess baseline`, outside any repository:** a baseline beside the project's `pyproject.toml` is written
  as before; one in a subfolder is now written from the project (its entries were this machine's paths, the defect);
  one in a folder tree with a `package.json` further up than the project's own file is now rooted at the project
  where it was rooted at that `package.json`, and its delta says `No entry survived` once. One with no package file
  above it, whose findings lie outside its folder, is refused where it was written with this machine's paths.

Not done, and said: with no repository, the root of a project in a subfolder of an unmarked folder is the project's
folder, and after `git init` in the folder above it is that folder. `git init` in the project's own folder, which is
what the record met, moves nothing.

## Verification

- [x] Red test written first: `eess baseline` in a folder with no repository above it, with `--output` in a subfolder, writes no absolute path; red on eess-py 1.0.0 as released (`packages/py/tests/test_baseline.py`, `test_a_baseline_in_a_subfolder_of_a_project_no_repository_holds_names_no_folder_of_this_machine`, for a project marked by `pyproject.toml` and one by `setup.cfg`, and `test_a_baseline_whose_root_does_not_hold_a_finding_s_file_is_refused_and_not_written`: 3 failed), green on a wheel of the branch. A `setup.py` marks the root too, which the kernel's test shows: eess-py judges no project whose layout a `setup.py` alone may state.
- [x] That baseline matches every entry in a copy of the folder elsewhere (the first of those tests; the reproduction above: `0 failing · 1 held back by the baseline` in the copy).
- [x] `git init` alone moves no entry (the same test: `Baseline updated: 3 → 3 entries (+0, −0).`; the kernel's `a_counted_baseline_is_rooted_at_a_python_project_and_holds_no_path_of_this_machine`).
- [x] A baseline written inside a repository today still matches: the walk is unchanged where a `.git` is above the baseline (the kernel's test above, and `test_a_baseline_goes_with_the_project_to_another_folder`, unchanged and green); eess-ts's recorded baseline cases and its pool are unchanged and green.

Deferred: none
