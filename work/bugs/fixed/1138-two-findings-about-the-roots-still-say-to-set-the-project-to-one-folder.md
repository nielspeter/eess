# Bug 1138: two findings about the roots still say to set the project to one folder

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-py-roots-are-said`: each `Fix:` keeps the half that is right however the code is run, and says no more to set `project(root=…)`. Reproduced first on eess-py 1.0.0 as released (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.13), on two invented projects.
- **Severity:** Medium. No verdict is wrong: both findings are right, red and unsuppressable. But each `Fix:` offered a remedy that, done as it was written, was a green here while Python still does what the rule forbids or the file that does it is no longer read. The other half of each `Fix:` was right. Both shapes are rare: three names each held by two roots, or a folder that is no regular package shadowed by one that is.
- **Origin:** self-found · the second review of the pull request that fixed [bug 1080](./1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md) and [bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md), which dropped the same words from a third finding; fixed in the same pull request
- **Reported:** 2026-12-29

## Symptom

**1. Too many roots** (`TOO_MANY`, `native/crates/eess-py-native/src/imports.rs:1034`), said of an import and of a cycle's:

```
  what `from m0 import f` imports is not known: too many roots hold modules of one name to try every order of them, and the first decides
  Fix: Give the modules names of their own, or set project(root=…) to a folder that holds fewer. No waiver applies to this.
```

- "Too many roots … and the first decides" is true, and so is "give the modules names of their own".
- "Or set project(root=…) to a folder that holds fewer" is not true of this case. Set to `r0`, the run goes from exit 1 to exit 0
  and reads 2 Python files in the place of 8. Python, with the six folders on its path in the order the rule file gives them,
  imports `sqlite3` by that line, which the rule forbids.

**2. No order of the roots** (`native/crates/eess-py-native/src/modules.rs:1029`):

```
  what `from . import y` imports is not known: no order of the roots loads this file as the module it is, for another of its name is found first
  Fix: Give its package a name of its own, or set project(root=…) to a folder that holds one of them. No waiver applies to this.
```

- That no order loads the file is true: with both folders on the path, in either order, `import shade.x` is a
  `ModuleNotFoundError`. So is "give its package a name of its own".
- "Or set project(root=…) to a folder that holds one of them" is right only where the two folders are never on one path, which
  eess-py does not know; it had just derived that they are. Set to `services/a`, the run goes from exit 1 with two findings to
  exit 0: `services/b`, whose `import sqlite3` was the other finding, is no longer read.

In both, where pytest's configuration lies in the project's folder, the smaller root is refused by name ("reads its
configuration from …, above the project folder"), so there the remedy cannot be done at all.

## Reproduction

Each in a new folder, with eess-py 1.0.0 installed in its environment. The first:

```bash
mkdir -p r0 r1 r2 r3 r4 r5
printf 'def f(): ...\n' > r0/m0.py; printf 'from m1 import *\n' > r1/m0.py
printf 'def f(): ...\n' > r2/m1.py; printf 'from m2 import *\n' > r3/m1.py
printf 'def f(): ...\n' > r4/m2.py; printf 'import sqlite3 as f\n' > r5/m2.py
printf 'from m0 import f\n\nprint(f.__name__)\n' > r0/u.py
printf '[project]\nname = "many"\nversion = "0"\n' > pyproject.toml
cat > rules.py <<'RULES'
from eess_py import modules, modules_named, project

p = project(".", script_dirs=["r1", "r3", "r5", "r0", "r2", "r4"])
RULES = [
    modules(p).that().reside_in("**/u.py").should().not_import(modules_named("sqlite3"))
    .rule(id="no-database", because="nothing here uses a database"),
]
RULES
.venv/bin/eess check rules.py
```

Then `p = project("r0")`, as the `Fix:` says. What Python does:
`PYTHONPATH=r1:r3:r5:r0:r2:r4 python -c "import u"` prints `sqlite3`. The second:

```bash
mkdir -p services/a/shade services/b/shade
printf 'from . import y\n' > services/a/shade/x.py; printf 'n = 1\n' > services/a/shade/y.py
: > services/b/shade/__init__.py; printf 'import sqlite3\n' > services/b/shade/store.py
printf '[project]\nname = "shades"\nversion = "0"\n' > pyproject.toml
cat > rules.py <<'RULES'
from eess_py import modules, modules_named, project

p = project(".", script_dirs=["services/a", "services/b"])
RULES = [
    modules(p).should().not_import(modules_named("sqlite3"))
    .rule(id="no-database", because="nothing here uses a database"),
]
RULES
.venv/bin/eess check rules.py
```

Then `p = project("services/a")`.

## Root cause

Each message wrote the remedy into its reason, whatever made the folders roots. `project(root=…)` does not take a root away: it
names another project, whose files are other files. The evaluator of the recorded cases wrote the second message too.

## Fix

The wrong half is taken out of both messages, and of the evaluator's (`native/conformance/record/py/rules.py`): "give the
modules names of their own" and "give its package a name of its own" are left. As
[bug 1081](./1081-the-fix-of-an-import-that-turns-on-the-roots-names-a-remedy-no-option-gives.md) decided of an import that
turns on two roots, what is right depends on how the code is run, and what does not hold however that is, is not said.

A third message keeps its `project(root=…)`: a module reached through a link to what the walk does not read says to set it to a
folder that holds both. That folder is a larger one, so nothing goes unread.

The recorded cases of the set `identity` were recorded again by their oracle on CPython 3.12 to 3.15, none by hand: 8 answers
moved, two rules on each Python, in `suggestion` alone.

## Verification

- [x] Red test written first, through `eess check`, for each project above: `test_too_many_roots_to_try_are_never_undone_by_setting_the_project_to_one` and `test_a_file_no_order_of_the_roots_loads_is_never_judged_by_setting_the_project_to_its_folder` in `packages/py/tests/test_roots_said.py`; both red on eess-py 1.0.0 as released, on the words of the `Fix:`, green on a wheel of this branch.
- [x] What each `Fix:` still says, done, clears the finding, in the same tests: the module and the package given names of their own; in the second the violation in the other folder is still found.
- [x] The engine alone: `no_finding_about_the_roots_says_to_set_the_project_to_one_folder` in `native/crates/eess-py-native/tests/rests.rs`, and a row of the sabotage matrix for each of the two messages, each red.
- [x] The recorded cases whose words moved are re-recorded by their oracle, none by hand, in `suggestion` alone.

Deferred: none
