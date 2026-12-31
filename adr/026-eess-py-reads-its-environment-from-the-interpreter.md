# ADR-026: eess-py reads its environment from the interpreter, and declines what it cannot read

- **Status:** Accepted (2026-12-12), by the owner, with
  [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) ("merge #359
  and start the build"). Proposed the same day, drafted with that plan.
- **Amendment proposed (2026-12-12), not yet accepted:** clause 6, a source whose tree is deeper
  than the engine can hold is declined by name, as clause 5's encodings are, from
  [spike 0687](../work/spikes/0687-how-eess-py-survives-deeply-nested-python.md) and
  [bug 0688](../work/bugs/fixed/0688-a-long-python-chain-aborts-eess-py-native.md). The owner
  accepts or rejects it at the merge of eess-py into `main`, when
  [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) is done, as
  [ADR-020](./020-a-package-supports-a-runtime-only-where-ci-checks-it-there.md) and
  [ADR-027](./027-every-host-language-writes-every-dialect.md) were accepted; that merge rewrites this line and the clause's mark.
- **Amendment proposed (2026-12-16), not yet accepted:** clause 1 carries two things more, and clause 3 reads a literal `import_module`, from
  [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks 22, 38 and 39 and
  their reviews: the builtins' names, and what the standard library's modules that a rule names hold. The owner
  accepts or rejects it at the merge of eess-py into `main`, with clause 6's; that merge rewrites this line and the marks.
- **Amended:** 2026-12-25, by the owner's ruling of 2026-12-23 and 2026-12-24, on the count of every reason
  eess-py says "not known" over 314 real projects: eess-py judges a project as its source is written (clause 7).
  It does not follow code that changes what a name or an import means while it runs, as eess-ts does not for
  TypeScript, and code that Python cannot import is not its to judge. Clause 3 no longer declines an import by a
  computed name, nor a package that changes its own `__path__` otherwise than by the two documented namespace
  forms. What the environment's data cannot show is declined by name as before.
- **Amended:** 2026-12-30, by the ruling of the session that leads the eess-py work, on the review of [bug 0775](../work/bugs/fixed/0775-eess-py-reads-no-import-in-a-conftests-pytest-plugins.md) (the owner has not ruled on it, and may overrule it at the merge):
  a module that a text in `pytest_plugins` names is an import (clause 3). pytest imports it, so a rule that forbids the import has to see it.
- **Amendment proposed (2026-12-31), not yet accepted:** clause 1 carries one thing more, for a rule that asks what a class extends: what the interpreter says of its builtin and compiled classes, from
  task 7 of [plan 1235](../work/plans/1235-eess-py-a-class-is-a-subject-of-its-own.md). The owner accepts or rejects it before that task's pull request merges; the answer rewrites this line and the mark in clause 1.
- **Extends:** [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  (clause 6, what a host may answer, and clause 10's target, what a host may hold) to eess-py.
- **Applies:** [ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md) and
  [ADR-009](./009-agent-first-failure-surfaces.md), to what a Python engine cannot read. The relation
  is prose, since the corpus gate reads only `**Extends:**`.
- **Context:** the eess-py spike, lab finding 4125 (the eess-rust lab, where the native engines are
  built: its records are cited as "finding NNNN", as [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  cites them), and the three records it left for decision: findings 4128 (encodings), 4129 (the
  standard library) and 4130 (source roots); also 4136 (meta-path finders). The Python adopter it
  measured is not named here.

## The question

eess-py is the Python dialect: rules written in Python about Python code, judged by a native engine,
`eess-py-native`, on the native kernel
([ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)). Reading a Python
file and resolving its imports need things no source file says:

- **The interpreter's environment.** `import x` means what `sys.path` and the import system of one
  interpreter make of it: its standard library, its installed packages, its `.pth` files, its
  version (which grammar and which Unicode names it reads).
- **The runner.** The same file means different modules under different runners. Under pytest's
  default import mode `tests/unit/world.py` is `world`; under `python -m` it is `tests.unit.world`;
  a script run as `python scripts/x.py` has `scripts/` first on its path.
- **The encoding.** A PEP 263 coding cookie can name any codec Python has.

[ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) puts reading and
judging in the engine and lets a host hold only the rule language, the calls to the caller's own
functions, and the outside tools whose exact answers eess promises ("anything else left in a host is
a defect", clause 10). So the question is where each of these is answered, and what eess-py does
where nothing can answer it.

## What was measured

All in lab finding 4125, on CPython 3.14.4, over six corpora: a Python adopter's backend (a FastAPI
service, 68 files at the time), FastAPI 0.165.0, pydantic 2.14.4, Django 6.1.3, attrs 26.1.0 and
Ruff 0.17.6's test fixtures, 8,636 files in all.

- **Resolution against importlib.** The native resolver is importlib's path-based search run over
  data: `BuiltinImporter`, `FrozenImporter`, then `PathFinder` with `FileFinder`'s order. Two
  oracles ran in each project's own virtual environment: importlib's finders without executing
  anything, and `importlib.util.find_spec`, which imports every parent package. Of 33,151 imports,
  every disagreement had one of three named causes, listed below.
- **Roots (finding 4130).** With the project folder as the only root, 32 of the adopter's 525
  imports did not resolve: pytest's prepend mode puts `tests/unit` on the path, and scripts import
  their neighbours. With the roots read from the project (the folder; a `src` layout its build
  backend names; pytest's `pythonpath` and prepend rule; the script folders it names), only the 13
  imports of optional dependency groups that were not installed stayed unresolved, and native
  agreed with both oracles on all 525. On the five public projects, the derived roots gave the same
  agreement as roots set by hand.
- **The standard library (finding 4129).** `os.path` exists because `os` puts it in `sys.modules`,
  and in 3.14 `collections.abc` because `collections` does; Windows-only modules (`msvcrt`,
  `winreg`) have no file on Linux. No folder holds them, so a resolver that runs nothing finds no
  file, and importlib's own non-executing finders do not either. 337 imports of the first two and 2
  of the last in the corpus. Classified by the interpreter's `sys.stdlib_module_names`, they agree
  with `find_spec` except the 2 Windows-only ones, which no Linux interpreter can import. Applying
  the same fallback to whether `from m import x` names a submodule made over 1,000 wrong answers in
  a first try; that question stays a file question.
- **Encodings (finding 4128).** Of the 8,636 files, one is not UTF-8: a Ruff fixture written to test
  a `latin` cookie. Counted again for this ADR on 2026-12-12 over the five projects' installed
  packages and the CPython 3.14 standard library of the lab's machine: 9,791 files, 138 with a UTF-8
  cookie, none with another cookie, none whose bytes are not UTF-8.
- **What the environment cannot show (finding 4136).** Code that changes importing at start-up: a
  `.pth` line that starts with `import`, a meta-path finder (setuptools' strict editable mode
  installs one per project), a package that rewrites its `__path__`. None of the six projects'
  imports depended on one, but an adopter with a strict editable install would see its own package
  as not found.

## Decision

**What only the interpreter and the runner know, the host reads and hands over as data; the engine
resolves over that data and reads nothing else. Where the data cannot answer, the engine declines by
name, and a decline is never a pass.**

1. **The host reads the interpreter.** At plan time, eess-py's Python builder reads from the
   interpreter that runs the rules, and sends in the request: `sys.path` as `python -I` gives it
   (no `PYTHONPATH`, no script folder, no user site, so a request never depends on the caller's
   shell), `sys.builtin_module_names`, the frozen module names, `sys.stdlib_module_names`,
   `importlib.machinery.EXTENSION_SUFFIXES`, `sys.version_info`, `unicodedata.unidata_version`, the
   finders on `sys.meta_path` that are not importlib's own (by class name), and the `.pth` lines
   that run code. These are the interpreter's answers, as a type is TypeScript's checker's for
   eess-ts ([ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause
   6). The engine never starts an interpreter and never guesses one.
   (Proposed amendment, not yet accepted.) With a rule it also sends **what the names that the rule asks for may be**:
   - `builtin_names`: the interpreter's `dir(builtins)`;
   - `named_stdlib_modules`: what the standard library's modules hold, for each dotted name a rule asks for of what a
     module defines (`notCall`, `notRead`, `call`, `haveDecorator`) whose first part is in `sys.stdlib_module_names`. The
     host imports each prefix of the name under `-I`, the shortest first, and stops at the first that is no module:
     of `datetime.datetime.now` it imports `datetime`, and `datetime.datetime` is no module. For each module it
     sends, by its dotted name, `dir()` of it, and the next part of the name too where `hasattr` finds it. A module
     that is there and cannot be imported here (another platform's, or one left out of this build) is sent as
     `null`, and the host stops there: its names, and those of every module under it, name nothing on this platform.
     Never a module of anybody else's: importing one runs its code.

   Most of the standard library's names are in no source that says so (a compiled module, an enumeration's
   flags), so without this a misspelt name (`datetime.now`) is a rule that passes for ever. Both are therefore
   required of a rule's request, each refused by name where it is left out or has another shape, and a module
   that a name needs and the host did not send is a cause, never silence.

   (Proposed amendment of 2026-12-31, not yet accepted.) With a rule that asks what a class extends (`extend`), and with no other, it also sends **`compiled_classes`**: each class of `builtins` and of the
   standard library's compiled modules, with its `__mro__`, by its own name. The host imports those modules in a child interpreter under `-I -S -B`, once in a run. They are the names of `sys.stdlib_module_names` that are
   built in or an extension file of the standard library's own folder, never a module of anybody else's. One that cannot be imported, or that ends the child, is sent as the reason, and is a cause where a class of it is
   asked of.

   No source says what these classes extend: `class E(ValueError)` is an `Exception`, and `typing.Generic` is a class of the compiled `_typing`. With the builtins alone, 52 of 143 applications with common libraries
   installed had such a cause under `enum.Enum` and 51 under `abc.ABC`, and nobody could mend one. The cost: 94 to 100 modules imported on Python 3.12 to 3.15, 76 to 127 ms and 31 to 36 KB, in a run with such a rule.

2. **The roots come from the host, each with its reason.** The builder derives the source roots
   from the project's own configuration and the runners' documented rules: the project folder; a
   `src` layout its build backend names (setuptools, hatch); pytest's `pythonpath` and its prepend
   rule (the first folder up from a test file without `__init__.py`); and folders the caller names,
   such as the folders scripts are run from, which no file can show. It reads `pyproject.toml` with
   `tomllib` and pytest's ini files as pytest reads them. Each root carries its reason, and a run
   that explains itself prints them. The engine takes the roots as given: it reads no
   `pyproject.toml`, `setup.cfg`, `pytest.ini` or `tox.ini`. A file under two roots is named by the
   longest root that holds it, which is pytest's reading, and the run says so.
3. **Resolution is importlib's search, run over that data, running nothing.** The engine finds
   modules as importlib's path-based finders would, in their order, over the roots and the
   interpreter's path. What that data cannot answer is declined by name, never reported as "not
   found": an import resolution finds no file for while a meta-path finder or a `.pth` import line
   is present (the decline names it); a module no folder holds, of a package whose `__init__` extends
   its `__path__` by one of the two documented namespace forms (`__path__ = pkgutil.extend_path(__path__,
__name__)`, `pkg_resources.declare_namespace(__name__)`); `__main__`.
   (Proposed amendment, not yet accepted.) An `importlib.import_module`, `importlib.__import__` or
   `__import__` that is given one literal module name, and nothing else, is the import it writes, by whatever
   name the project calls it.
   (Amended 2026-12-25; this sentence corrected on 2026-12-26 to what the amendment means, after the review of
   its build: "computed" is a name that is computed, not every call that is given more than a name.) An import
   by a name that is computed is passed over in silence: no import, no finding and no cause, as eess-ts says
   nothing of a computed `import()`; so is one of these functions handed on without being called. A name that is
   written out is the import it writes where the source says all that Python reads the module from, and all it
   takes of it: `__import__` with no `level` or a `level` of `0`, and with no `fromlist`, an empty one, or one that
   is a list or a tuple of names, which is read as `from module import name` (Python loads a module of the package
   for such a name); `import_module` with an absolute name, or with a relative one and its package as a text. What
   Python does not read the import from (`globals`, `locals`, the package of an absolute name) may be anything.
   Where the name is written and the rest is not (a relative name whose package is computed, a `level` that is no
   literal `0`, a `fromlist` that is no list of names), the import is declined by name: it is not known.
   Any other
   thing a package does with its `__path__` is not followed either: its submodules are those its own folder
   holds (clause 7).
   (Amended 2026-12-30.) A module that a text in a module's own `pytest_plugins` names is imported by that module, as pytest
   does once it has imported it; a short name of pytest's own plugins (`pytester`) is its module (`_pytest.pytester`). A list
   of which any part is computed names none.
4. **A standard-library module no folder holds is known by name.** An import whose top-level name
   is in the interpreter's `sys.stdlib_module_names`, and which no folder holds, is a standard-library
   module. It is never "not found". The name decides only which module an import names; whether
   `from m import x` names a submodule is decided by the files, as importlib decides it.
5. **eess-py reads UTF-8 sources and declines the rest by name.** A file in UTF-8 (with or without a
   byte-order mark, with or without a cookie naming UTF-8), or with an ASCII cookie over a body that
   is ASCII, is read. A cookie naming any other codec declines the file with that codec's name and
   the remedy (save the file as UTF-8 and remove the cookie, or leave it out of the project's files).
   A file whose bytes are not UTF-8 and whose cookie does not say so is declined as such, with the
   same remedy but for the cookie. A declined file
   is a cause of every rule whose verdict it could change
   ([ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)): never examined as a pass,
   never read by a guess.
6. **A source whose tree is deeper than the engine can hold is declined by name.** (Proposed
   amendment, not yet accepted.) A file whose syntax tree would nest deeper than the engine's bound,
   however the parser builds the tree, is declined as `nested-too-deeply`, with the remedy (simplify
   the nesting, or leave the file out of the project's files), and never aborts the engine. As in
   clause 5, the file is a cause of every rule whose verdict it could change, never examined as a
   pass. The bound is the engine's, decided and measured in
   [spike 0687](../work/spikes/0687-how-eess-py-survives-deeply-nested-python.md) (100 levels, above
   the deepest real source it measured), and changed by a record of its own, not by this clause.
   It is not Python's: CPython's own "too complex" limit cannot be matched by counting depth, so the
   bound declines some sources CPython parses; a source CPython refuses as too complex but whose tree
   is shallow is judged, an open question
   ([bug 0690](../work/bugs/0690-eess-py-judges-an-elif-chain-cpython-refuses-as-too-complex.md)). A
   CPython tokenizer limit met in the same file (200 open brackets, 100 indentation levels, 150
   nested f-strings) is CPython's syntax error, not a decline.
7. **eess-py judges the source as it is written.** (Amended 2026-12-25.) What a name is, and which module an
   import names, are read from the statements of the files: an import, an assignment, a definition, a `*`
   import, `__all__`, a module-level `__getattr__`, a plainly written `__package__ = "x"`, the two namespace
   forms of clause 3. Two things are outside, and eess-py says nothing of them, neither a finding nor a cause:
   - **code that changes itself while it runs**: a module that gives itself names, or its `__package__`, by
     `globals()`, `setattr`, `exec`, `sys.modules` or a function's `__globals__`; a module registered under
     another name in `sys.modules` (the registering is not followed, so an import by that name is of a module no file
     holds, and is not known: corrected 2026-12-26 to what the engine does); a name that another module sets on a package; a `__path__` changed in any
     way but clause 3's two; an import by a computed name;
   - **code that Python cannot import**: eess-py reads what the files say, not whether the interpreter would
     get through loading them.

   This is the boundary eess-ts has for TypeScript, and it is stated, not measured away: over 314 real projects
   the doubt it replaces was about 20,500 causes, and one guess alone ("this module may set its own
   `__package__`") put 924 files of ordinary code in 136 projects in doubt. Covering every variation of what
   Python can do at run time is not the purpose. A rule that names something a module makes only at run time
   finds no such name, and fails as a rule that names nothing does; its author says so with `expect_missing`.
   What stays a cause ([ADR-021](./021-a-predicate-that-cannot-judge-a-subject-says-so.md)) is what is missing
   (a package not installed, a module not found, a file that does not parse or cannot be read, clause 3's
   finders and `.pth` lines, clause 5's codecs) and what the source as written leaves open (two bindings of
   one name, a `*` import of something unread, a computed `__all__`, the order of several roots, a name bound
   under a condition, a module-level `__getattr__`).

## Why this, and not the alternatives

- **The engine reads the project's configuration.** It would need a TOML reader and an INI reader
  that read as pytest does, both new crates to prove against the readers pytest and the build
  backends use, and it would still need the host for `sys.path`, which only the interpreter has.
  The builder runs in that interpreter already, with `tomllib` in its standard library.
- **Run pytest's own collection, or `find_spec`, to learn the path.** Both import the project's
  code (`conftest.py`, every parent package). eess-py never runs the code it judges; the executing
  oracle is a test oracle only, and on Django it could not answer 446 of 19,402 imports, because
  importing their parent packages raised (finding 4135).
- **Roots from configuration alone, with no caller-named folders.** A script cannot be told from a
  module by reading it; the adopter's README says which folders hold scripts.
- **Report the standard-library modules no folder holds as unresolved.** 339 findings on correct
  code in six projects, and the non-executing oracle is no better: it is the limit of not running
  code, and the interpreter already names its standard library.
- **Decode every codec.** In the host, decoding is reading, which
  [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md) puts in the
  engine; in the engine, each codec is a table to prove against CPython's. No real file in 18,427
  counted needs one. Latin-1 is the cheapest to add, exactly (one byte, one code point), the day a
  file needs it.

## Consequences

- The Python builder holds three readers beside the rule language: the environment, the roots and
  their reasons. They are [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s outside answers, named here so a fourth needs its own decision.
- A request carries the environment, so a recorded case replays without an interpreter, and the
  engine's answers are the same on any machine for the same request.
- An adopter whose imports depend on a meta-path finder or a `.pth` import line gets declines where they
  matter, each naming its cause, instead of a pass or a false "not found".
- (Amended 2026-12-25.) An adopter whose code imports by a computed name, registers a module under another
  name, or gives a module names at run time gets no finding and no cause there: a rule passes over it. The
  dialect's page says so with examples (`docs/python.md`, "What eess-py judges").
- An adopter with a source in another encoding gets one named decline per file and a one-line
  remedy.

## Enforcement

Built by [plan 0686](../work/plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md); a
row is `pending` until all of its mechanism runs, and says what does not (set from the tree on
2026-12-27: rows 3, 4, 5 and 7's first are `gated`; 1, 2 and 6 each lack one mechanism).

| Clause                                                                                                                                                                                                               | Tier | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Status  |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| **1** — the request carries the interpreter's environment, read with `python -I`; the engine starts none                                                                                                             | 2    | in CI's `py-tests`: the Python package's tests compare what the builder sends with the running interpreter's own values, on Python 3.12 and 3.15 (`packages/py/tests/test_environment.py`); beside it, every name of every standard-library module is asked of the engine on each Python of the wide run (`native/conformance/record/py/wide_names.py`, run by hand and not in CI). **Why `pending`:** the clause's second half has no mechanism. A check over the engine crate's sources that it spawns no process is not built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | pending |
| **1** (proposed 2026-12-31) — with a rule that asks what a class extends, and no other, what the interpreter says of its builtin and compiled classes; one it cannot import is a cause, and none is another's module | 2    | in CI's `py-tests`: what the host sends is each class's own `__mro__` in the running interpreter, a module that prints, that cannot be imported or that ends the child changes nothing of the others, a project's file and a package of such a module's name are not run, and a rule without `extend` asks nothing (`packages/py/tests/test_environment.py`). In CI's `native-test (py)`: the rules that name such a class, and one over a module that cannot be imported (`native/conformance/cases/py-rules/extends`, `native/crates/eess-py-native/tests/rule_cases.rs`); a request with `extend` and none of it is refused by name (`native/crates/eess-seam/tests/seam/py.rs`). **Why `pending`:** proposed, not accepted                                                                                                                                                                                                                                                                                                                                                                     | pending |
| **2** — the roots come from the builder, each with its reason; the engine reads no configuration file                                                                                                                | 2    | in CI's `py-tests`: recorded roots cases: for fixture projects, the roots the builder derives equal the paths pytest itself puts on `sys.path` at collection, and those `uv sync` installs (`packages/py/tests/test_roots.py`); a run says each root with its reason, and an import that is one file or another by which root comes first names the two, each with its reason ([bug 1080](../work/bugs/fixed/1080-eess-check-never-names-the-roots-eess-py-derived-nor-why.md)): through `eess check`, on the project that bug met, with what the finding says to do done and the finding gone (`packages/py/tests/test_roots_said.py`), and in CI's `native-test (py)` of the engine alone (`native/crates/eess-py-native/tests/rests.rs`, `a_run_says_its_roots_and_why_each_is_one` and `an_import_that_turns_on_the_roots_names_them_and_says_to_undo_none`). **Why `pending`:** the clause's second half has no mechanism. A check over the engine crate's sources that it opens no configuration file by name is not built                                                                   | pending |
| **3** — resolution is importlib's; what the data cannot answer is declined by name; an import by a computed name is passed over, and one by a name written out is read or declined (amended 2026-12-25)              | 2    | in CI's `native-test (py)`: the resolution cases recorded from importlib's non-executing finders and from `find_spec` (`native/conformance/cases/py-resolve`), replayed by the engine's runner (`native/crates/eess-py-native/tests/resolve_cases.rs`); a meta-path finder, a `.pth` import line, `__main__` and a package that assigns its `__path__`, each declined by its name (`native/crates/eess-py-native/tests/resolve_limits.rs`); the import rules recorded by Python over fixtures that import by a name written out alone, written out with more beside it, and computed (`native/conformance/cases/py-rules/imports`, its rules "an import by a name that is written out, with more beside it" and "an import by a name that is not read"), replayed by `native/crates/eess-py-native/tests/rule_cases.rs`; each form as a fact (`native/conformance/cases/py-facts/facts/inputs/import_by_name.py`, replayed by `native/crates/eess-py-native/tests/facts_cases.rs`). In `py-tests`: `packages/py/tests/test_fail_closed.py`, its criteria of a name written out with more arguments | gated   |
| **3** (amended 2026-12-30) — a module that a text in `pytest_plugins` names is imported, a short name of pytest's own plugins is its module, and a list of which any part is computed names none                     | 2    | in CI's `native-test (py)`: the import and cycle rules recorded by Python over modules that name plugins as one text, in a list and in a tuple, by pytest's own short name, and by a computed list (`native/conformance/cases/py-rules/plugins`), replayed by the engine's runner (`native/crates/eess-py-native/tests/rule_cases.rs`) against the reference evaluator and against its verdict written by hand; a list of which one part is computed, in the facts CPython's `ast` records (`native/conformance/cases/py-facts/facts/inputs/pytest_plugins.py`, `native/crates/eess-py-native/tests/facts_cases.rs`); in `py-tests`: pytest itself run over a project whose conftest names a module, beside the rule that forbids it (`packages/py/tests/test_pytest_plugins.py`, `test_what_a_conftest_names_for_pytest_is_an_import`)                                                                                                                                                                                                                                                            | gated   |
| **4** — a standard-library module no folder holds is known by name, and never decides a submodule question                                                                                                           | 2    | in CI's `native-test (py)`: the resolution cases for `os.path`, `collections.abc` and the Windows-only modules (`msvcrt`, `winreg`, `nt`), and for `from collections import abc` beside `from os import path` (`native/conformance/cases/py-resolve`), replayed by `native/crates/eess-py-native/tests/resolve_cases.rs`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | gated   |
| **5** — UTF-8 is read; any other codec declines the file by name; a decline is never a pass                                                                                                                          | 2    | in CI's `native-test (py)`: parse cases recorded from CPython for each cookie form (`native/conformance/cases/py-parse/encodings`, replayed by `native/crates/eess-py-native/tests/parse_cases.rs`); a rule over a declined file reports the cause (`native/conformance/cases/py-rules/encodings` and `native/conformance/cases/py-rules/declined`, replayed by `native/crates/eess-py-native/tests/rule_cases.rs`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | gated   |
| **6** (proposed) — a source whose tree is deeper than the engine can hold is declined by name, with its remedy, and never aborts it; a decline is never a pass                                                       | 2    | in CI's `native-test (py)`: the nesting and chains cases recorded from CPython (`native/conformance/cases/py-parse/nesting`, `native/conformance/cases/py-parse/chains`, replayed by `native/crates/eess-py-native/tests/parse_cases.rs`), which pin the guard at 99 and 100 levels; `native/crates/eess-py-native/tests/chains.rs`, that a chain of a million links is declined and aborts nothing. **Why `pending`:** that such a decline is never a pass is held for a file with a syntax error and for one that is not UTF-8 (`native/conformance/cases/py-rules/declined`), and no recorded rule is over a file nested too deeply                                                                                                                                                                                                                                                                                                                                                                                                                                                             | pending |
| **7** (amended 2026-12-25) — what stays a cause: what is missing, and what the source as written leaves open                                                                                                         | 2    | in CI's `native-test (py)`, red when such a cause is dropped: the rules over a file that is not read and over an `__init__` that is not read (`native/conformance/cases/py-rules/encodings`), over the two namespace forms and a module their folder lacks (`pkgutil.extend_path` in `native/conformance/cases/py-rules/identity`, `pkg_resources.declare_namespace` in `native/conformance/cases/py-rules/cycles`), each replayed by the engine's runner (`native/crates/eess-py-native/tests/rule_cases.rs`) against the reference evaluator and against its verdict written by hand. In `py-tests`: `packages/py/tests/test_fail_closed.py`, `test_what_cannot_be_judged_is_lowered_by_nothing`                                                                                                                                                                                                                                                                                                                                                                                                 | gated   |
| **7** — what is outside: code that changes itself as it runs, and code Python cannot import, of which nothing is said                                                                                                | 5    | a statement of scope. What is passed over is recorded as it is read (the fixtures a set names in `rewritten_at_run_time`, `native/conformance/cases/py-rules/identity`), and that records the reading, it does not enforce the boundary; no recorded case holds code Python cannot import                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | n/a     |
| Rationale: why not native configuration readers, executing the project, or more codecs                                                                                                                               | 5    | Context; the measurements are lab finding 4125's                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | n/a     |
