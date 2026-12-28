# Bug 1087: a baseline written outside a git repository holds absolute paths

## Status

- **State:** Draft. Reproduced on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on an invented project; the cause read at the release's sources. No red test written.
- **Severity:** Medium. A false red, and no false green: a baseline written in a folder with no git repository above it, into another folder than the one the command runs in, matches nothing anywhere else, and every accepted finding is reported as new. Nothing says so when the file is written.
- **Origin:** inbound · the adoption of eess-py 1.0.0 in a second Python adopter's project, 2026-12-28; verified here on an invented project
- **Reported:** 2026-12-28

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

A baseline's paths and hashes are written from an identity root, and the root is looked for upward from the folder
the baseline file lies in (`generate_baseline_as`, `native/crates/eess-kernel-native/src/baseline.rs:1629`; the root at
`native/crates/eess-kernel-native/src/baseline.rs:1640`). `discover_identity_root`
(`native/crates/eess-kernel-native/src/baseline.rs:44`) stops at the first folder with a `.git`, one of five workspace
markers of Node's package managers (`WORKSPACE_MARKERS`, `native/crates/eess-kernel-native/src/baseline.rs:24`) or a
`package.json` that declares workspaces, and else answers the nearest `package.json`'s folder. Where it finds none of
them it answers the folder it started in (`native/crates/eess-kernel-native/src/baseline.rs:67`): here `tools/`.

A finding's file is then written from that root by taking the root off its front
(`to_portable_path`, `native/crates/eess-kernel-native/src/baseline.rs:71`). A file that does not lie under the root
keeps its whole path, and the hash is made of it.

A Python project has none of Node's markers. Without git its root is the baseline's own folder, whatever that is, and
every finding outside that folder is absolute. That the root is found from the baseline's folder and not from the
project's, and that no marker of a Python project (`pyproject.toml`) counts, is the kernel's as eess-ts made it; the
`eess` command took it over with the file ([plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md)).

## Fix

Not built; the direction only. Two things, either of which closes the symptom:

- A file that does not lie under the root is never written as it stands: it is written relative to the root (with
  `..`), or the command refuses to write a baseline that holds a path of this machine, and says which root it took and
  why.
- The root of a baseline written by `eess baseline` is found as the run finds the project: a marker a Python project
  has, or the folder the command runs in, before the baseline's own folder.

What moves an existing baseline's hashes is a break for whoever holds one, and is decided with it.

## Verification

- [ ] Red test written first: `eess baseline` in a folder with no repository above it, with `--output` in a subfolder, writes no absolute path; red today.
- [ ] That baseline matches every entry in a copy of the folder elsewhere.
- [ ] `git init` alone moves no entry, or the run says that it does and why.
- [ ] A baseline written inside a repository today still matches (the adopter's own did, in a copy without `.git`: 11 of 11, its figures).

Deferred: none
