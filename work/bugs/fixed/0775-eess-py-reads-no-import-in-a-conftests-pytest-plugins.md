# Bug 0775: eess-py reads no import in a conftest's `pytest_plugins`

## Status

- **State:** Fixed — 2026-12-30, on the branch `an-import-in-pytest-plugins-is-seen`: a module that a text in `pytest_plugins` names is imported, to `not_import`, `only_import` and `be_free_of_cycles` alike. A list that is computed names none, as [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3 has it of every import by a computed name.
- **Severity:** Medium. A forbidden import passes as green: pytest imports each module a `conftest.py` names in
  `pytest_plugins`, and eess-py sees no import there. Tests are judged from tasks 50 and 51 on, so this lies on the
  path of real rules.
- **Origin:** review · the enforcement review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 50 and 51 (its record R1), reproduced with the generated builder of task 81
- **Reported:** 2026-12-18 · **Fixed:** 2026-12-30

## Symptom

`b/tests/conftest.py` says `pytest_plugins = ["a.fixtures"]`, which makes pytest import `a.fixtures`. The rule
`modules(project()).that().reside_in("b/**").should().not_import(files("a/**"))` examines 2 modules and finds
nothing. Write `import a.fixtures` in the same file and the rule is red.

## Reproduction

A project folder with `a/__init__.py`, `a/fixtures.py` (`VALUE = 1`), `b/tests/conftest.py`
(`pytest_plugins = ["a.fixtures"]`) and `b/tests/test_b.py`, nothing installing it. The script runs in that folder,
with `eess-py` and `eess-binding` installed:

```python
from eess_py import files, modules, project

modules(project()).that().reside_in("b/**").should().not_import(files("a/**")).check()  # passes, where pytest imports a.fixtures
```

Run again on 2026-12-30 with the released eess-py 1.1.2: `check()` passes, and `eess check` exits 0.

## Root cause

The facts read an import from import statements, and from `import_module` or `__import__` given one literal
([ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3). A `pytest_plugins` list in a `conftest.py`, or in the module pytest runs
from, is a list of module names that pytest imports. It is neither, so nothing reads it.

## What pytest does

Run on pytest 9.2.0, 38 small projects, each plugin writing its name as it is imported:

| written                                                                        | what pytest imports                                                    |
| ------------------------------------------------------------------------------ | ---------------------------------------------------------------------- |
| `["a.one", "a.two"]`, or a tuple, annotated or not, or under an `if`           | each                                                                   |
| `"a.one,a.two"`                                                                | each: a text is parted at its commas, and a space after one is not cut |
| `+=`, `.append()`, `.extend()`                                                 | what the list then holds                                               |
| `None`, `""`                                                                   | nothing                                                                |
| a set, a name that begins with a dot, a module that is not there               | the run stops                                                          |
| `["pytester"]`                                                                 | `_pytest.pytester`, whatever the project has by that name              |
| a name that an installed plugin gives itself (an entry point), and no module's | that plugin                                                            |
| in a class                                                                     | nothing                                                                |

It is read in every `conftest.py` (one that is not at the top stops a run from above), in a test module, in the `__init__.py` of a
package of tests, and in a module that another plugin names. It is read once the module is imported: a plugin may import a name of the
conftest that names it, which `import` in its place could not.

## What was counted

23 of 314 real projects say it, 90 times: 65 in a test module, 22 in a `conftest.py`, 3 in a plugin that another names. 88 are written as
texts (5 as one text), always by one `=` in the module's own code. 2 are computed. Of the 118 names, 106 are a module's with a dot in it, 10 are pytest's own
short names (`pytester`), and 2, in one project, are an installed plugin's entry point.

**Four rules over these projects**, with the released package and with this branch: 14 of the 23 can be judged as they lie (9 give their packages' folders in a
`setup.py`), and 11 of the 14 get new findings. A rule that forbids the project's own test folders finds 47 more imports, in 5 projects. 23 names
are "not known", in 7: nothing these projects need is installed where this was run, and some give no source folder. A rule against cycles gets one "not known" in each of 3. No rule
that was green turned red, for each had findings already. Apart from packages that only the second environment held, no other finding moves.

## Fix

- A new fact, `pytest_plugins`, beside `lazy_modules`: each change of the list in the module's own code, with the names where they
  are texts. It is left out where there is none, so no recorded fact file moves.
- Each name is an import of that module, at the line of its statement (`imports.rs`, `plugins`), whatever the file is called: which
  files are plugins only pytest's configuration says, and the name means nothing to anyone else. A finding shows it as `pytest_plugins = ["a.fixtures"]`.
- pytest's own short names are the module that pytest imports, `_pytest.pytester`: `builtin_plugins` of pytest 7.0 to 9.2.
- To a rule against cycles it is an import made later, so `ignoring="deferred-imports"` leaves it out.
- **A list that is computed is passed over.** This record asked for a cause. Clause 3 has decided otherwise since, of every import by a computed name. A list of which any part is computed is one of them: pytest imports the text in `["a.fixtures", *MORE]`, and eess-py passes the whole list over. Neither of the two computed lists that were counted has a text beside the computed part.
- **That a text in `pytest_plugins` is an import is a decision of its own**, since no function of Python's imports it, but pytest: [ADR-026](../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3, amended with this fix.
- **A name that no module bears is a cause**, as of any import. An entry point's name is one, since eess-py reads no installed
  package's entry points. Its `Fix:` says what else helps: to take it out of the list where pytest loads each installed plugin by itself, and to write the plugin's module there where the project turns that off. Run on pytest 9.2.0, a test that needs the plugin's fixture:

  | `pytest_plugins` holds | pytest loads plugins by itself                  | `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1` or `--disable-plugin-autoload` | `-p no:<name>`     |
  | ---------------------- | ----------------------------------------------- | ----------------------------------------------------------------- | ------------------ |
  | the plugin's name      | passes                                          | passes                                                            | the plugin is gone |
  | nothing                | passes                                          | the plugin is gone                                                | the plugin is gone |
  | the plugin's module    | pytest stops: it has the module by another name | passes                                                            | passes             |

  With `-p no:<name>` the name in the list does nothing, so to take it out changes nothing.

## Verification

- [x] Red first, on the released eess-py 1.1.2: the reproduction passes by `check()` and by `eess check`. On this branch both are red, naming `a.fixtures` and the line (`packages/py/tests/test_pytest_plugins.py`, `test_what_a_conftest_names_for_pytest_is_an_import`).
- [x] Recorded by the reference evaluator on CPython 3.12 to 3.15: the eleven rules of `native/conformance/cases/py-rules/plugins`, each with a verdict written by hand, and the forms a module may write it in (`native/conformance/cases/py-facts/facts/inputs/pytest_plugins.py`). No other recorded answer moves.
- [x] 10 sabotage rows, each red: beside their neighbours in `facts: …`, `imports: …` and `cycles: …`.
