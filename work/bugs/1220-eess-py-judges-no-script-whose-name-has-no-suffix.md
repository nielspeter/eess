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
