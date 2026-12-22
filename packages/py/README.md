# eess-py

Rules about Python code, written in Python and judged by eess's native engine: the Python
dialect of [eess](../../README.md), built by
[plan 0686](../../work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).

**In the making, and not on PyPI.** What is here today:

- The builder: `project()`, the subjects (`functions`, `modules`, `calls`, `references`,
  `except_handlers`, `variables`, `comments`), `that()`, the filters, `should()`, the conditions,
  `because()`, `rule(id=…)`, `excluding()`, and what a target is made of (`files`, `modules_named`,
  `stdlib`, `third_party`). It is generated from eess-py's description
  (`native/api/eess-py.json`) and typed: a chain with no condition is no rule, and has no terminal, and
  mypy `--strict` or pyright refuses a chain written in the wrong order, or a step given nothing where it
  takes a name.
- The terminals, on a rule: `.check()` raises `ArchRuleError`, an `AssertionError` whose message is
  the kernel's report, where the rule fails, so a failing rule reads as a failed pytest test;
  `.warn()` warns its report (an `ArchWarning`, shown in pytest's warnings summary) and raises only
  for what no warning may pass; `.violations()` returns the findings with what was examined beside
  them (`.examined`). They mean what eess-ts's mean: a
  rule that examines nothing, a subject eess-py cannot judge and `expect_empty()` are the kernel's
  findings. A rule is judged
  only by a terminal. Where the text around a rule shows that nothing can judge it, eess-py raises a
  `TypeError` on that line, so a forgotten `.check()` fails the test. That is a help and no proof: a rule
  given a second name, put in a list or returned, and then never judged, passes in silence. So does
  `rule.check` without its parentheses where the rule was made elsewhere, as in a parametrized test you write
  yourself; and `.violations()` fails nothing, so a test that does not read what it returned passes.
  `rules_test(RULES)` in pytest and `eess check` judge all of `RULES` and have no terminal to forget. A name that starts
  with `_` says that its rule is not to be judged. `assert <rule>` raises too, for any object is true in
  Python. A rule eess-py cannot judge is
  refused by name (`ArchConfigError`, its `reason`: `Refused` for the engine's, `RootsNotRead`, `EnvironmentNotRead`), never passed.
- The command: `eess check <rules.py>…`, which judges the rules each file holds in `RULES` and
  exits 1 where a finding is left (the report and the summary line are the kernel's, as
  `eess-ts check` writes them). Until eess's own Python distribution ships it (plan 0686, task 89),
  the command comes with this package, as the console script `eess` (`python -m eess_py` runs it
  too).

## A rule file, and the two ways to run it

A rule file holds its rules in `RULES`, a list (or a function that returns one), as an eess-ts rule
file's default export holds its builders. Only `RULES` is read: a chain a helper names on the way is
never judged by being named. A file with no `RULES`, an entry that is no rule, and an empty `RULES`
are each a finding of the file's: **no way of collecting rules passes when it collected none**, for a
green would then mean every rule passed where there were none.

```python
# tools/eess/arch_rules.py
from eess_py import modules, modules_named, project

p = project(".", runs="members")  # a uv workspace whose members' tests run apart
RULES = [
    # Write your own folders and names: a glob that matches no file, and a name nothing installs, are
    # each a finding. A name the project means never to install is declared: `.expect_missing("psycopg")`.
    modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
    .should().not_import(modules_named("psycopg")).rule(id="db/one-driver"),
]
```

This repository's own is [`arch_rules.py`](../../arch_rules.py), one rule over eess-py's package.

From the project's root, in its own environment (the rules read what its interpreter has installed:
in an environment that lacks the project's packages, every import of one is a line eess-py cannot
judge):

```sh
eess check tools/eess/arch_rules.py
```

or in its tests, beside the rule file so that `pytest tools/eess` finds both. eess-py makes the test:

```python
# tools/eess/test_arch_rules.py
from arch_rules import RULES

from eess_py import rules_test

test_architecture = rules_test(RULES)
```

Each rule is a pytest test of its own, named by its id (`test_architecture[db/one-driver]`), which pytest chooses and
stops as any other (`-k`, `--lf`, `-x`). An empty `RULES`, or an entry that is no rule, fails the run. Give it a
name pytest collects (`test_…`): under another name, or none, pytest makes no test of it, and says so (`no tests ran`)
only where it ran no other. In a class, write `staticmethod(rules_test(RULES))`.

To do more than judge in the test, write it yourself. Take the rules through `rules_of`, for pytest passes a
`parametrize` over an empty list, and `rules_of` refuses one. The `.check()` is then yours to forget: without its
parentheses this test passes over every rule there is.

```python
import pytest
from arch_rules import RULES

from eess_py import rules_of


@pytest.mark.parametrize("rule", rules_of(RULES), ids=lambda rule: rule.id or repr(rule))
def test_architecture(rule):
    rule.check()
```

`rules_test` is pytest's alone, and imports it where it is called. Under unittest, run `eess check`, or loop over
`rules_of(RULES)` in a test, with a `self.subTest(rule=rule.id)` around each `rule.check()`.

`project(".")` is the folder the rules are run from, and `project("src")` its `src`, as in eess-ts: run them from
the project's root. A uv workspace
of more than one member says how its tests run (`runs="members"`, each member's tests in a run of
pytest of their own, or `runs="together"`): each file is then judged with the roots of each run that
collects it, in one receipt. Where the project's configuration says otherwise than `runs=`, the run
says so beside a green: a `DeclarationContradicted` warning in pytest; in `eess check` a line beside
the summary, a `notes` list in `--format json` and a warning annotation in `--format github`.

What else to know:

- Two rule folders that each have a helper of one name (`common.py`), run in one pytest process, share
  the one pytest imports first: pytest puts each test folder on the path and imports a module once by its
  name. Give each folder's helpers a name of its own. `eess check` keeps each rule file's helpers apart.
- A project's rules share one engine handle, which reads the project's files once and keeps them while
  they are unchanged: before each rule the engine checks every file and folder it read against the disk
  (a file changed less than two seconds before the read is never kept), and reads again what changed.
  A file changed while a rule is being judged may be seen as it was for part of that rule and as it is
  for the rest; the next rule reads it again. The project's roots, which eess-py derives in Python from
  `pyproject.toml`, the pytest configuration and the test folders, are held to the disk the same way: eess-py
  stamps each path before it reads it, and before each rule (and for every `Rule.request()`) the engine
  compares those stamps with the disk by the same rule
  ([bug 0797](../../work/bugs/fixed/0797-the-python-hosts-derived-roots-and-runs-are-kept-unchecked.md),
  [bug 0832](../../work/bugs/fixed/0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)).
  They are derived again where one of those paths changed, where the project's folder (the folder the rules
  run in, or a root that is a link) names another, where the engine cannot be asked (a path whose name is not
  UTF-8), and for every rule where a `testpaths` `**` glob crosses a link, which pytest's glob follows and no
  stamp bounds. The interpreter's environment is never held across rules: reading it runs code no stamp can
  bound (`site`, `sitecustomize.py`, what a `.pth` import line imports, the standard library), so it is read
  again for each rule, but once in a run of `eess check`. `project.clear()` forgets all of it.
- `.excluding("…")` waives the findings whose element, file or message is exactly that text, as
  eess-ts's does: a module by its dotted name (`app.db`), a file by the absolute path a finding names
  (patterns are task 80 of [plan 0686](../../work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)),
  or an element that is a path, which is written from the folder the rules run in, so it holds only when
  they are run from there. A line eess-py cannot judge is no finding to waive: nothing suppresses it. An
  exclusion that waives nothing is the kernel's notice, `[eess] Unused exclusion …`, and the rule's
  verdict stands, as in every dialect: in pytest an `ArchWarning`, which its warnings summary shows
  beside a passing test, and in `eess check` a line on stderr. Whether it should fail is a question for
  the whole family.
- A line eess-py cannot judge fails the rule; most often an import by a computed name
  (`importlib.import_module(name)`). Write an import statement where you can; where you cannot, move
  the call into a module of its own and leave that module out of the rule (`.and_().do_not_reside_in(
"…/that_module.py")`), so the rule still judges every other import. A narrower waiver, of one line,
  is task 96 of [plan 0686](../../work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- Not read, and so not judged: code run by `exec()` or `eval()` with a text.

- `eess_py._environment`: what only the interpreter knows (its path as `python -I` gives it, its
  standard library's and builtins' names, the finders and `.pth` lines that run code, and what the
  standard library's modules that a rule names hold), read from the interpreter that runs the rules
  and sent with a rule's request ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md)
  clause 1). It is not public API.
- `eess_py._roots`: the project's source roots, each with its reason
  ([ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 2): what its
  build backend's editable install puts on the path, for the project and each member of a uv
  workspace; what pytest puts there in each run of it (`pythonpath`, and the prepend rule); and the
  folders scripts are run from, which you name. Not public API either.
- Its pin on `eess-binding`, eess's native engines for Python, which judges the request. A project's
  rules share one engine handle, whose read of the project is checked against the disk before each rule;
  `project.clear()` forgets it, and the roots and environment eess-py derived.

The package needs Python 3.12 to 3.15 and the standard library; `eess-binding` ships its
library for CPython with the GIL, on Linux on x64 and arm64 (glibc 2.28 or later) and macOS on arm64,
and refuses every request by name anywhere else, a free-threaded CPython and PyPy among them.

## Installing it in a uv workspace, until it is on PyPI

Keep the wheels in the repository and let uv find them there, so `uv sync`, `uv sync --locked` (CI, and
any script that syncs) and `uv run` keep eess installed:

1. **Get the wheels.** A pull request into eess's `eess-py` branch builds them in CI: the workflow run's
   artifacts `native-linux-x64-gnu`, `native-linux-arm64-gnu` and `native-darwin-arm64` each hold the
   platform's `eess_binding` wheel (`out/wheel/`) and `eess_py`'s (`out/py/`), built as a release builds
   them (glibc 2.28, macOS 11). `gh run download <run id> --repo nielspeter/eess -n native-darwin-arm64 -D eess-wheels` fetches
   one platform's (`-n` again for each other); the `-D` folder is needed, for `gh` refuses to unpack an artifact
   that holds two folders into the current one ("would result in path traversal"). The wheels are then under
   `eess-wheels/out/wheel/` and `eess-wheels/out/py/`. Or build this machine's from a checkout; it needs the Rust toolchain
   `native/rust-toolchain.toml` pins and maturin, and took from 34 s (Rust's build cache warm) to 211 s
   (cold, on a loaded machine):

   ```sh
   python3 native/crates/eess-seam-python/wheels.py --profile binding-quick --only platform --only py --preview --out dist/py
   ```

   A wheel built so is for this machine's glibc only. Either way the build is a preview: both wheels'
   versions end in `+<commit time>.g<commit>` (`eess_py-1.0.0+1797595091.g06dbded7-py3-none-any.whl`), so
   a newer build is a newer version, and `uv run eess --version` says which build runs.

2. **Put them in a folder of the repository**, every platform's together: `vendor/eess/`.
3. **Name the folder to uv:** add this key to the `[tool.uv]` table of the workspace's `pyproject.toml`
   (and the table, `[tool.uv]`, if it has none):

   ```toml
   find-links = ["vendor/eess"]
   ```

4. **Add eess-py as a development dependency:** `uv add --dev eess-py`. The lock records the wheels of
   every platform in the folder, so a Mac and a Linux machine install from the same lock.

Then, from the workspace's root: `uv sync --all-packages` (the rules need every member installed), and
`uv run eess check tools/eess/arch_rules.py` or `uv run pytest tools/eess`. Commit `vendor/eess/` and
`uv.lock`: a teammate's `uv sync --locked` installs the same build.

**Taking a newer build.** Put its wheels in the folder in place of the old ones, then

```sh
uv lock --upgrade-package eess-py --upgrade-package eess-binding
uv sync --all-packages
uv run eess --version   # eess-py 1.0.0+<the new build>, eess-binding 1.0.3+<the new build>
```

Without the first line every `uv sync` keeps the build the lock names, even with its wheels gone from
the folder, and a teammate's `uv sync --locked` then fails, naming the missing file. A wheel built
without `--preview` has the same version as the one before it, and uv takes that version from its cache
whatever the folder holds: after replacing such wheels, run
`uv sync --all-packages --reinstall-package eess-py --reinstall-package eess-binding`.

## License

MIT
