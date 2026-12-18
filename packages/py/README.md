# eess-py

Rules about Python code, written in Python and judged by eess's native engine: the Python
dialect of [eess](../../README.md), built by
[plan 0686](../../work/plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).

**In the making, and not on PyPI.** What is here today:

- The builder: `project()`, the subjects (`functions`, `modules`, `calls`, `references`,
  `except_handlers`, `variables`, `comments`), `that()`, the filters, `should()`, the conditions,
  `because()`, `rule(id=…)`, `excluding()`, and what a target is made of (`files`, `modules_named`,
  `stdlib`, `third_party`). It is generated from eess-py's description
  (`native/api/eess-py.json`) and typed: a chain with no condition is no rule, and has no terminal.
- The terminals, on a rule: `.check()` raises `ArchRuleError`, an `AssertionError` whose message is
  the kernel's report, where the rule fails, so a failing rule reads as a failed pytest test;
  `.warn()` writes the report and raises only for what no warning may pass; `.violations()` returns
  the findings with what was examined beside them (`.examined`). They mean what eess-ts's mean: a
  rule that examines nothing, a subject eess-py cannot judge and `expect_empty()` are the kernel's
  findings. A rule eess-py cannot judge is refused by name (`ArchConfigError`, its `reason`:
  `Refused` for the engine's, `RootsNotRead`, `EnvironmentNotRead`), never passed.
- The command: `eess check <rules.py>…`, which judges the rules each file holds in `RULES` and
  exits 1 where a finding is left (the report and the summary line are the kernel's, as
  `eess-ts check` writes them). Until eess's own Python distribution ships it (plan 0686, task 89),
  the command comes with this package, as the console script `eess` (`python -m eess_py` runs it
  too).

## A rule file, and the two ways to run it

A rule file holds its rules in `RULES`, a list (or a function that returns one), as an eess-ts rule
file's default export holds its builders. Only `RULES` is read: a chain a helper names on the way is
never judged by being named, and a file with no `RULES`, or an entry that is no rule, is a finding of
the file's.

```python
# tools/arch_rules.py
from eess_py import modules, modules_named, project

p = project(".", runs="members")  # a uv workspace whose members' tests run apart
RULES = [
    modules(p).that().reside_in("app/**").and_().do_not_reside_in("app/db.py")
    .should().not_import(modules_named("psycopg")).rule(id="db/one-driver"),
]
```

From the project's folder, in its environment (the rules read what its interpreter has installed):

```sh
eess check tools/arch_rules.py
```

or in its tests, one pytest test per rule:

```python
# tests/test_architecture.py
import pytest

from tools.arch_rules import RULES


@pytest.mark.parametrize("rule", RULES, ids=lambda rule: rule.id or "")
def test_architecture(rule):
    rule.check()
```

`project(".")` is the folder the rules are run from. A uv workspace of more than one member says how
its tests run (`runs="members"`, each member's tests in a run of pytest of their own, or
`runs="together"`): each file is then judged with the roots of its own run, in one receipt. Where the
project's configuration says otherwise than `runs=`, the run says so beside a green (a
`DeclarationContradicted` warning in pytest, a line beside the summary in `eess check`).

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
  rules share one engine handle, which reads the project once; `project.clear()` forgets it.

The package needs Python 3.12 to 3.15 and the standard library; `eess-binding` ships its
library for CPython with the GIL, on Linux on x64 and arm64 (glibc 2.28 or later) and macOS on arm64,
and refuses every request by name anywhere else, a free-threaded CPython and PyPy among them.

## Trying it from the branch

Build the wheels from the repository, then install them from their files. Building needs the Rust
toolchain `native/rust-toolchain.toml` pins, maturin (or `MATURIN` naming it), Python 3.11 or later to
run `wheels.py`, uv or pip, and the network for hatchling.

```sh
python native/crates/eess-seam-python/wheels.py --out dist/py
uv build --wheel --out-dir dist/py packages/py
python -m venv .venv
.venv/bin/pip install --no-index --find-links dist/py eess-py
```

`uv add ./dist/py/eess_binding-<version>-cp312-abi3-<platform>.whl ./dist/py/eess_py-<version>-py3-none-any.whl`
does the same in a uv project.

## License

MIT
