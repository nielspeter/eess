# Bug 1220: eess-py judges no script whose name has no suffix

## Status

- **State:** Draft. A limit that `docs/python.md` states ("Which files it reads") and that every run names since [bug 0931](./fixed/0931-what-is-python-and-no-py-file-is-neither-read-nor-said-to-be-left-out.md). How a caller asks for such a file is not decided.
- **Severity:** Low. The run says which scripts it did not read, and a rule about them alone fails. A rule over a whole project still passes over what they do, and 24 of 314 real projects have one.
- **Origin:** self-found · what the fix of [bug 0931](./fixed/0931-what-is-python-and-no-py-file-is-neither-read-nor-said-to-be-left-out.md) leaves
- **Reported:** 2026-12-30
- **Scope:** eess-py, `project()` and the walk.

## Symptom

`bin/import-orders` begins with `#!/usr/bin/env python3` and calls `os.system`. `calls(project(".")).should().not_call("os.system")` passes, and the
run says beside it "not read, for eess-py reads only `.py` files: 1 script whose first line names Python (`bin/import-orders`)". There is no way to
have it judged but to rename it.

## What naming them does not get right

Found by the review of [bug 0931](./fixed/0931-what-is-python-and-no-py-file-is-neither-read-nor-said-to-be-left-out.md)'s fix. None of them was counted over the real projects.

- **A script in a folder that the walk leaves out** (`.other/run`) is not named, and `calls(p).that().reside_in(".other/r*").should().not_exist()` passes, where a
  `.py` file there makes the glob at fault. A folder left out is said with how many `.py` files it holds.
- **`python` anywhere in the `#!` line** makes a script one of Python's: `#!/bin/sh /opt/python/run`, `#!/opt/python-tools/bin/node`. The error is on the red side: the file
  is named, and a rule of absence about it alone fails.
- **A link with no suffix to a `.py` file that is read** (`bin/tool` to `../a.py`) is said not to be read, though its text is, by its other name. To leave
  it unsaid would turn a rule that nothing is in `bin/` green over it, so it stays.
- **The count beside an `ignore` glob** says "Python files" of a notebook too.

## Why it is not read unasked

Tried on the 24 projects that have such scripts, 185 of them, with six rules over the whole project
([bug 0931](./fixed/0931-what-is-python-and-no-py-file-is-neither-read-nor-said-to-be-left-out.md), "What was counted"): four scripts do not parse on
the Python that runs the rules, which reds every rule there, and the others add more "not known" than violations. A script is run with its own
folder first on the path, and often by another Python than the project's: which, only its caller knows.

## What a decision needs

An option by which the caller names them, as he names the folders scripts are run from (`script_dirs`), is a new one of `project()`, so a proposal.
Beside it: what such a file is called in a finding, since it has no module name, and whether its folder is then a root.

## Verification

- [ ] A proposal, or a decision that the limit stays.
