"""The fail-closed criteria of proposal 016 that still apply (plan 0686, task 61, whose entry lists every criterion, with
the test that holds it or why it no longer applies): each red through `rule.check()` on a fixture of its own. An import, a
file with no facts and a rule that names nothing are each the one finding, in its words, and green with the fault mended,
so the red is of the fault. What more there is to each (every form of an import, links, namespace packages, orders of the roots) is in the recorded cases, `native/conformance/cases/py-rules`."""

from __future__ import annotations

import os
import pathlib
import re
import subprocess
import sys
from collections.abc import Callable, Mapping
from typing import Any, NamedTuple

import eess_binding
import pytest

from eess_py import ArchRuleError, ArchWarning, ModulesRule, Refused, calls, files, functions, modules, modules_named, project, references, third_party
from eess_py._runtime import Project

Rule = Callable[[Project], ModulesRule]

#: The project of every criterion: a domain, which may not import the infrastructure, and what it may.
APP = {"app/__init__.py": "", "app/core.py": "X = 1\n", "app/infra/__init__.py": "", "app/infra/db.py": "Y = 1\n",
       "app/infrared.py": "", "app/domain/__init__.py": ""}
USER = "app/domain/user.py"
MENDED = "from app.core import X\n"
TYPING = "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    "
OPTIONAL = "try:\n    {}\nexcept ImportError:\n    pass\n"


def not_infra(p: Project) -> ModulesRule:
    return modules(p).that().reside_in("app/domain/**").should().not_import(files("app/infra/**"))


def not_infra_by_name(p: Project) -> ModulesRule:
    return modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.infra"))


def not_the_db(p: Project) -> ModulesRule:
    """The module alone is forbidden, and not the package that holds it."""
    return modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.infra.db"))


class Criterion(NamedTuple):
    """One criterion: the module written, the rule, the line and the words of its one finding, and the module mended."""

    name: str
    written: str | bytes
    line: int
    says: str
    rule: Rule = not_infra
    mended: str = MENDED
    #: What its `Fix:` begins with, where it says what to do.
    fix: str = ""


FORBIDS = "which the rule forbids"
NOWHERE = "`{}` is neither a module of the project nor installed in this environment"
FIND_IT = "Install the package that provides it in this environment, or correct the name."
#: The same where files are forbidden and the name could be declared: a declaration does not settle it, the root or the name does.
OR_THE_FILE = (FIND_IT.removesuffix(".") + ", or give the folder it is imported from as a root, or forbid the module by its name, where a file of the "
               "project is meant.")
#: What to do with a file that is not UTF-8, but for what comes first where a comment says so.
LEAVE_IT_OUT = 'or leave it out: project(ignore=["app/domain/user.py"]).'
#: What a file that Python refuses says, before its parser's words: which Python it is.
REFUSED = f"`{USER}` cannot be parsed: a syntax error for Python {sys.version_info[0]}.{sys.version_info[1]}, which runs these rules "

CRITERIA = [
    # The rule: each way of writing the forbidden import, mended in the same form.
    Criterion("an absolute import", "import app.infra.db\n", 1, "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS,
              mended="import app.core\n"),
    Criterion("a relative import", "from ..infra import db\n", 1, "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS,
              mended="from ..core import X\n"),
    Criterion("an aliased import", "import app.infra.db as store\n", 1, "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS,
              mended="import app.core as store\n"),
    Criterion("a submodule taken from its package", "from app import infra\n", 1,
              "imports `app.infra` (`app/infra/__init__.py`), " + FORBIDS, mended="from app import core\n"),
    Criterion("an import by a literal name", "import importlib\nimportlib.import_module('app.infra.db')\n", 2,
              '`importlib.import_module("app.infra.db")` imports `app.infra.db`',
              mended="import importlib\nimportlib.import_module('app.core')\n"),
    Criterion("__import__ of a literal name", "__import__('app.infra.db')\n", 1, "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS,
              mended="__import__('app.core')\n"),
    # A name that is written out is an import where the call says all that Python reads it from, whatever its globals and locals (the review of
    # #454, its B1: each of these was passed over in silence).
    Criterion("__import__ with its five arguments", "__import__('app.infra.db', globals(), locals(), [], 0)\n", 1,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, mended="__import__('app.core', globals(), locals(), [], 0)\n"),
    Criterion("__import__ with a fromlist", "db = __import__('app.infra.db', fromlist=['Y'])\n", 1,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, mended="core = __import__('app.core', fromlist=['X'])\n"),
    Criterion("import_module with no package", "import importlib\nimportlib.import_module('app.infra.db', None)\n", 2,
              '`importlib.import_module("app.infra.db")` imports `app.infra.db`', mended="import importlib\nimportlib.import_module('app.core', None)\n"),
    Criterion("import_module with its name by name", "import importlib\nimportlib.import_module(name='app.infra.db')\n", 2,
              '`importlib.import_module("app.infra.db")` imports `app.infra.db`', mended="import importlib\nimportlib.import_module(name='app.core')\n"),
    Criterion("importlib.__import__ with globals", "import importlib\nimportlib.__import__('app.infra.db', {})\n", 2,
              '`importlib.__import__("app.infra.db")` imports `app.infra.db`', mended="import importlib\nimportlib.__import__('app.core', {})\n"),
    Criterion("import_module of a relative name and its package", "import importlib\nimportlib.import_module('.db', 'app.infra')\n", 2,
              '`importlib.import_module("app.infra.db")` imports `app.infra.db`', mended="import importlib\nimportlib.import_module('.core', 'app')\n"),
    # Where the name is written and what Python reads it from is not, it is not known: said, never passed.
    # A `fromlist` that is a list of names is `from module import name`: Python loads a module of the package for it (the second review
    # of #454, its B1b: each of these passed in silence where the rule names the module and not its package).
    Criterion("__import__ with a fromlist that names a module", "m = __import__('app.infra', fromlist=['db'])\n", 1,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, not_the_db, "m = __import__('app', fromlist=['core'])\n"),
    Criterion("__import__ with its five arguments and such a fromlist", "m = __import__('app.infra', globals(), locals(), ['db'], 0)\n", 1,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, not_the_db, "m = __import__('app', globals(), locals(), ['core'], 0)\n"),
    Criterion("__import__ with a fromlist that is a tuple", "m = __import__('app.infra', fromlist=('db',))\n", 1,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, not_the_db, "m = __import__('app', fromlist=('core',))\n"),
    Criterion("a fromlist that is a variable", "NAMES = ['db']\nm = __import__('app.infra', fromlist=NAMES)\n", 2,
              "or a `fromlist` that is no list of names", not_the_db, "m = __import__('app', fromlist=['core'])\n", "Write an import statement, or "),
    Criterion("__import__ of the package itself, by a level", "m = __import__('', globals(), locals(), ['db'], 1)\n", 1,
              "it is given a module's name that is written out", not_the_db, "m = __import__('app', fromlist=['core'])\n", "Write an import statement, or "),
    Criterion("import_module of a relative name and a package that is computed", "import importlib\nimportlib.import_module('.db', PACKAGE)\n", 2,
              "it is given a module's name that is written out, and what Python reads that name from, or takes of it, is not",
              mended="import importlib\nimportlib.import_module('.core', 'app')\n", fix="Write an import statement, or "),
    Criterion("__import__ with a level that is computed", "__import__('db', globals(), locals(), [], LEVEL)\n", 1,
              "it is given a module's name that is written out, and what Python reads that name from, or takes of it, is not",
              mended="__import__('app.core', globals(), locals(), [], 0)\n", fix="Write an import statement, or "),
    Criterion("an import for type checking", TYPING + "from app.infra import db\n", 3,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, mended=TYPING + MENDED),
    Criterion("an optional import", OPTIONAL.format("from app.infra import db"), 2,
              "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS, mended=OPTIONAL.format("from app.core import X")),
    # A name covers its module and every one under it, and no other that starts as it does.
    Criterion("a module under the name", "import app.infra.db\n", 1, "imports `app.infra.db` (`app/infra/db.py`), " + FORBIDS,
              not_infra_by_name, "import app.infrared\n"),
    # Resolution: what is not found is said, with what to do, and never passed.
    Criterion("an import of the project that no file is", "import app.infrastucture.db\n", 1, NOWHERE.format("app.infrastucture.db"), fix=FIND_IT),
    Criterion("an import whose first name is misspelt", "import ap.infra.db\n", 1, NOWHERE.format("ap.infra.db"), fix=OR_THE_FILE),
    # That the code handles its absence says nothing of what it is: no exception to the rule above (the reviews of task 37).
    Criterion("an optional import of what no file is", OPTIONAL.format("import gone"), 2, NOWHERE.format("gone"),
              mended=OPTIONAL.format("import app.core"), fix=OR_THE_FILE),
    Criterion("a name its module does not hold", "from app.core import gone\n", 1,
              "`app.core` is `app/core.py`, which binds no `gone` that can be read"),
    Criterion("a relative import past the top-level package", "from ....infra import db\n", 1, "it goes past the top-level package",
              mended="from ..core import X\n"),
    # A file with no facts; the ones Python rejects are below.
    Criterion("a file with a NUL byte", b"X = 1\0\n", 1, REFUSED + "(source code string cannot contain null bytes)"),
    Criterion("a file with another control character", "X = 1\x07\n", 1, REFUSED + "(invalid non-printable character U+0007)"),
    Criterion("a file in another encoding", "# -*- coding: latin-1 -*-\nX = '\xe9'\n".encode("latin-1"), 1,
              "`app/domain/user.py` cannot be read: its `coding` comment declares `latin-1`, and eess reads UTF-8 only",
              fix="Save it as UTF-8 and remove the `coding` comment, " + LEAVE_IT_OUT),
    Criterion("a file that is not UTF-8 and does not say so", "X = '\xe9'\n".encode("latin-1"), 1,
              "`app/domain/user.py` cannot be read: its bytes are not UTF-8", fix="Save it as UTF-8, " + LEAVE_IT_OUT),
]


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def at(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Callable[[Mapping[str, str | bytes]], Project]:
    """Writes a project of the files given, in a folder of its own, and stands in it."""
    made = 0

    def write(texts: Mapping[str, str | bytes]) -> Project:
        nonlocal made
        made += 1
        folder = tmp_path / f"p{made}"
        for name, text in texts.items():
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_bytes(text if isinstance(text, bytes) else text.encode())
        monkeypatch.chdir(folder)
        return project()

    return write


Write = Callable[[Mapping[str, str | bytes]], Project]


@pytest.mark.parametrize("criterion", CRITERIA, ids=lambda c: c.name)
def test_a_criterion_is_red_on_its_fixture_and_green_with_its_fault_mended(at: Write, criterion: Criterion) -> None:
    with pytest.raises(ArchRuleError) as failed:
        criterion.rule(at({**APP, USER: criterion.written})).check()
    found = [(os.path.relpath(f.file), f.line, f.message, f.suggestion or "") for f in failed.value.violations]
    assert [each[:2] for each in found] == [(USER, criterion.line)] and criterion.says in found[0][2], found
    assert found[0][3].startswith(criterion.fix), found
    mended = criterion.rule(at({**APP, USER: criterion.mended})).violations()
    assert list(mended) == [] and mended.examined == 2


#: The nine files of spike 0417's Result 3, which CPython 3.12 to 3.15 reject, and the line of each finding.
REJECTED = [
    pytest.param("x = 1\n1syntax_error\n", 2, id="a name that starts with a digit"),
    pytest.param("def f(:\n    pass\n", 1, id="a broken signature"),
    pytest.param("x = = 1\n", 1, id="two equals signs"),
    pytest.param("x = (1,\ny = 2\n", 1, id="a parenthesis never closed"),
    pytest.param('print "hello"\n', 1, id="a print statement"),
    pytest.param("def f():\n\tif x:\n        return 1\n", 3, id="a tab, then spaces"),
    pytest.param("return 1\n", 1, id="return outside a function"),
    pytest.param("class = 1\n", 1, id="a keyword as a name"),
    pytest.param("def f(a, a):\n    pass\n", 1, id="an argument named twice"),
]


@pytest.mark.parametrize(("written", "line"), REJECTED)
def test_a_file_python_rejects_has_no_facts_and_is_a_finding(at: Write, written: str, line: int) -> None:
    with pytest.raises(SyntaxError):
        compile(written, USER, "exec")
    p = at({**APP, USER: written})
    with pytest.raises(ArchRuleError) as failed:
        not_infra(p).check()
    (found,) = failed.value.violations
    assert (os.path.relpath(found.file), found.line) == (USER, line) and found.message.startswith(REFUSED + "(")


#: A rule that names nothing: what it says, with the rule as it was meant as its twin.
NAMES_NOTHING: list[tuple[str, Rule, str]] = [
    ("a selector that matches nothing",
     lambda p: modules(p).that().reside_in("app/domian/**").should().not_import(files("app/infra/**")),
     "this rule examined zero units — reside_in(\"app/domian/**\") matches no file"),
    ("a target of files that names none",
     lambda p: modules(p).that().reside_in("app/domain/**").should().not_import(files("app/infrastucture/**")),
     "this rule's target files(\"app/infrastucture/**\") names no file"),
    ("a target by name that names no module",
     lambda p: modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.infrastucture")),
     "this rule's target modules_named(\"app.infrastucture\") names no module"),
]


@pytest.mark.parametrize(("rule", "says"), [row[1:] for row in NAMES_NOTHING], ids=[row[0] for row in NAMES_NOTHING])
def test_a_rule_that_names_nothing_is_a_finding(at: Write, rule: Rule, says: str) -> None:
    p = at({**APP, USER: MENDED})
    with pytest.raises(ArchRuleError) as failed:
        rule(p).check()
    assert [says in f.message for f in failed.value.violations] == [True], failed.value
    not_infra(p).check()


#: A class of the project, its base, and what is written of them: `commit` on an object, `connect` through the class.
STORE = """\
from functools import cached_property


class Base:
    def close(self): ...


class Store(Base):
    def __init__(self): self.open = True

    def commit(self): ...

    @cached_property
    def size(self): return 0

    @classmethod
    def connect(cls): return cls()

    class Error(Exception): ...


def route(path): return lambda function: function


store = Store()


@store.commit
def decorated(): ...
"""
USES_STORE = """\
import subprocess
import app.store
from app.store import Store, store

process = subprocess.Popen(["a"])
process.wait()
Store.connect()
raise Store.Error()
store.commit()


def f(other: Store) -> None:
    other.commit()
"""


def test_a_method_of_an_object_is_a_finding_for_the_rule_would_pass_over_each(at: Write) -> None:
    # Bug 0898: the name names something, so the rule was green over `process.wait()`, and said nothing. The same rule names a
    # misspelt method, and what a method sets on the object.
    p = at({**APP, "app/store.py": STORE, USER: USES_STORE})
    for step, name, of in [("not_call", "subprocess.Popen.wait", "a method of `subprocess.Popen`"),
                           ("not_call", "app.store.Store.commit", "a method of `app.store.Store`"),
                           ("not_call", "app.store.Store.close", "a method of `app.store.Store`"),
                           ("not_read", "app.store.Store.size", "a property of `app.store.Store`"),
                           ("not_read", "app.store.Store.open", "an attribute of `app.store.Store`"),
                           ("not_read", "subprocess.Popen.pid", "an attribute of `subprocess.Popen`"),
                           ("not_read", "app.store.Store.commit", "a method of `app.store.Store`")]:
        rule = calls(p).should().not_call(name) if step == "not_call" else references(p).should().not_read(name)
        with pytest.raises(ArchRuleError) as failed:
            rule.excluding(name).check()
        (found,) = failed.value.violations
        assert found.message.startswith(f'this rule\'s target {step}("{name}") passes over every object: ') and of in found.message, found
    with pytest.raises(ArchRuleError, match=r'have_decorator\("app.store.Store.commit"\) passes over every object'):
        functions(p).that().have_decorator("app.store.Store.commit").should().expect_empty().check()
    for name in ("subprocess.Popen.runn", "app.store.Store.comit"):
        of, _, last = name.rpartition(".")
        with pytest.raises(ArchRuleError, match=rf'not_call\("{name}"\) names nothing: the source of `{of}` gives it no `{last}`'):
            calls(p).should().not_call(name).excluding(name).check()


def test_the_object_that_a_finding_says_to_name_is_found_wherever_the_code_calls_it(at: Write) -> None:
    # Both halves of the advice (bug 0898): the finding about the name goes, and the violation is red.
    p = at({**APP, "app/store.py": STORE, USER: USES_STORE})
    with pytest.raises(ArchRuleError) as failed:
        calls(p).should().not_call("app.store.Store.commit").check()
    (found,) = failed.value.violations
    assert found.suggestion is not None and "Name an object that a module binds" in found.suggestion, found
    with pytest.raises(ArchRuleError) as failed:
        calls(p).should().not_call("app.store.store.commit").check()
    # A decorator with no parentheses is a call of it too.
    said = [(os.path.relpath(f.file), f.line, FORBIDS in f.message) for f in failed.value.violations]
    assert sorted(said) == [(USER, 9, True), ("app/store.py", 28, True)], said
    kept = functions(p).that().have_decorator("app.store.store.commit").should().have_type_hints().violations()
    assert [f.element for f in kept] == ["decorated"], kept


def test_what_is_called_through_a_class_is_a_name_a_rule_may_ask_for(at: Write) -> None:
    p = at({**APP, "app/store.py": STORE, USER: USES_STORE})
    # Each is found where it is called, and says nothing else of its name.
    for name, line in {"app.store.Store": 25, "app.store.Store.connect": 7, "app.store.Store.Error": 8}.items():
        assert [(f.line, FORBIDS in f.message) for f in calls(p).should().not_call(name).violations()] == [(line, True)], name
    for name in ("datetime.datetime.now", "pathlib.Path.cwd", "uuid.UUID", "threading.Thread.__init__"):
        assert list(calls(p).should().not_call(name).violations()) == [], name


def test_a_path_where_a_module_name_is_meant_is_refused_with_the_form_to_write(at: Write) -> None:
    with pytest.raises(Refused, match=r"takes module names \(`app.db`\), each with every module under it; 'app/infra' is none"):
        modules(at({**APP, USER: MENDED})).should().not_import(modules_named("app/infra")).check()


def test_a_module_under_no_declared_root_is_a_finding_and_an_installed_copy_does_not_hide_it(
    at: Write, monkeypatch: pytest.MonkeyPatch
) -> None:
    # `src` is no root: nothing in the project says it is one, so `app` is not found, whatever the file beside it.
    layout = {"src/app/__init__.py": "", "src/app/a.py": "import app.b\n", "src/app/b.py": ""}

    def rule(p: Project) -> ModulesRule:
        return modules(p).that().reside_in("src/app/a.py").should().not_import(files("src/app/b.py"))

    with pytest.raises(ArchRuleError) as undeclared:
        rule(at(layout)).check()
    assert [f.line for f in undeclared.value.violations] == [1] and 'add project(script_dirs=["src"])' in str(undeclared.value)
    # An editable install puts it on the interpreter's path: the module is the project's file still, and never "installed".
    installed = at(layout)
    environment = installed.environment(rule(installed).plan())
    held = {**environment, "sys_path": [*environment["sys_path"], os.path.join(os.getcwd(), "src")]}
    monkeypatch.setattr(installed, "environment", lambda plan: held)
    with pytest.raises(ArchRuleError, match=r"imports `app.b` \(`src/app/b.py`\), which the rule forbids"):
        rule(installed).check()
    modules(installed).that().reside_in("src/app/a.py").should().not_import(third_party()).check()


def test_a_project_with_no_python_is_red_whatever_the_rule_declares(at: Write) -> None:
    rule = modules(at({"readme.md": "no Python"})).should().expect_empty().excluding("modules")
    for judge in (rule.check, rule.warn):
        with pytest.raises(ArchRuleError, match="loaded zero units"):
            judge()
    with pytest.warns(ArchWarning, match="Unused exclusion"):
        found = rule.violations()
    assert found.examined == 0 and len(found) == 1


def test_an_import_by_a_computed_name_is_passed_over(at: Write) -> None:
    """The source is judged as it is written (ADR-026 clause 7): a name that is computed is no import, no finding and no cause,
    and the same call given a name that is written out is the import it writes."""
    for computed in ("import importlib\nimportlib.import_module(NAME)\n", "__import__(NAME)\n", "__import__(NAME, globals(), locals(), [], 0)\n",
                     "import importlib\nimportlib.import_module(NAME, 'app')\n", "import importlib\nload = importlib.import_module\n"):
        found = not_infra(at({**APP, USER: "NAME = 'app.infra.db'\n" + computed})).violations()
        assert len(found) == 0 and found.examined > 0, list(found)
    written = not_infra(at({**APP, USER: "import importlib\nimportlib.import_module('app.infra.db')\n"})).violations()
    assert [each.line for each in written] == [2], list(written)


def test_a_fromlist_that_names_a_module_closes_a_cycle(at: Write) -> None:
    """`__import__('app.infra', fromlist=['db'])` loads `app.infra.db` as `from app.infra import db` does, so a module that it takes
    so, and that imports back, is on a cycle (the second review of #454, its B1b)."""
    p = at({**APP, USER: "m = __import__('app.infra', fromlist=['db'])\n", "app/infra/db.py": "import app.domain.user\n"})
    found = modules(p).that().reside_in("app/**").should().be_free_of_cycles().violations()
    assert sorted((os.path.relpath(f.file), f.line) for f in found) == [(USER, 1), ("app/infra/db.py", 1)], list(found)
    assert all("is in an import cycle" in f.message for f in found), list(found)


def test_what_cannot_be_judged_is_lowered_by_nothing(at: Write) -> None:
    for written in ("def f(:\n", "import app.gone\n", "from ....infra import db\n"):
        rule = not_infra(at({**APP, USER: written})).excluding("app.domain.user", USER, os.path.abspath(USER))
        for judge in (rule.check, rule.warn):
            with pytest.raises(ArchRuleError, match="No waiver applies to this"):
                judge()


#: A declaration that a name is missing which declares nothing: what its one finding says, and the rule.
SPENT: list[tuple[str, str, Rule]] = [
    ("stale, of an import rule",
     '.expect_missing("yaml") is stale: no condition of the rule has `yaml` in modules_named(), no step of it asks for it, and no import of the '
     "modules it selects is of a module `yaml` that nothing holds",
     lambda p: modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.infra")).expect_missing("yaml")),
    ("expired", '.expect_missing("app.infra") has expired: `app.infra` is `app/infra/__init__.py`',
     lambda p: modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.infra")).expect_missing("app.infra")),
]


@pytest.mark.parametrize(("says", "rule"), [pytest.param(says, rule, id=name) for name, says, rule in SPENT])
def test_a_declaration_that_declares_nothing_is_lowered_by_nothing(at: Write, says: str, rule: Rule) -> None:
    """A stale declaration was a refusal, which fails every door; as a finding of the rule itself it fails every door still, and
    so does one that has expired (plan 0686, task 92, its first step): no exclusion waives it, `warn()` does not lower it, and
    `violations()` hands it back."""
    declared = rule(at({**APP, USER: MENDED}))
    for judge in (declared.check, declared.warn):
        with pytest.raises(ArchRuleError) as failed:
            judge()
        (found,) = failed.value.violations
        assert found.message.startswith(f"this rule's {says}"), found.message
        assert found.suggestion == "Remove the declaration. No waiver applies to this."
    with pytest.warns(ArchWarning, match="Unused exclusion"):
        kept = declared.excluding(found.message).violations()
    assert [each.message for each in kept] == [found.message]


def test_a_stale_declaration_of_a_rule_of_calls_is_a_finding_too(at: Write) -> None:
    rule = calls(at({**APP, USER: "import os\n\nprint(os.sep)\n"})).should().not_call("os.getenv").expect_missing("os.gone")
    with pytest.raises(ArchRuleError, match=re.escape('.expect_missing("os.gone") is stale: no condition of the rule has `os.gone` in modules_named()')):
        rule.check()
    # What a step asks for is no stale name: the declaration of it is then judged for what it declares.
    calls(project()).should().not_call("os.gone").expect_missing("os.gone").check()


@pytest.mark.skipif(not hasattr(os, "geteuid") or os.geteuid() == 0, reason="a file no one may read, as a user other than root")
def test_a_file_that_cannot_be_read_is_a_finding(at: Write) -> None:
    p = at({**APP, USER: MENDED})
    os.chmod(USER, 0)
    with pytest.raises(ArchRuleError, match="`app/domain/user.py` cannot be read"):
        not_infra(p).check()


def test_what_the_walk_leaves_out_is_said_beside_the_verdict(at: Write) -> None:
    # A venv in the project holds other people's code: not judged, and named, never silently absent.
    found = modules(at({**APP, USER: MENDED, ".venv/pyvenv.cfg": "", ".venv/lib/x.py": "import app.infra.db\n"})).should().not_import(
        files("app/infra/**")).violations()
    assert list(found) == [] and [(e["path"], e["files"]) for e in found.left_out] == [(".venv", 1)], found.left_out


def test_judging_a_project_runs_none_of_it(at: Write) -> None:
    # Each file writes where it runs. One has the name of a module of the standard library that the rule asks about, which
    # eess-py does import, and two are pytest's.
    ran = "import pathlib\npathlib.Path(__file__).with_suffix('.ran').write_text('')\n"
    p = at({**APP, USER: ran, "app/__init__.py": ran, "json.py": ran, "conftest.py": ran, "tests/conftest.py": ran, "tests/test_a.py": ran})
    assert calls(p).should().not_call("json.dumps").violations().examined > 0
    assert modules(p).should().not_import(files("app/infra/**")).violations().examined > 0
    assert list(pathlib.Path().rglob("*.ran")) == []
    # Run as the project is, from its folder, it does write.
    subprocess.run([sys.executable, "-B", "-c", "import json"], check=True)
    assert list(pathlib.Path().rglob("*.ran")) == [pathlib.Path("json.ran")]


UNTYPED = "from typing import Any\n\n\ndef spend(amount: Any) -> Any:\n    return amount\n"


def test_an_option_that_was_lost_is_no_option_left_out(at: Write, monkeypatch: pytest.MonkeyPatch) -> None:
    """An option a rule computes, and gets `None` for: read as one left out, the rule judges something else than its author
    wrote, and is green. It is refused where it is written, with what to write."""
    limits = {"refuse_any": True}
    project_of_two = at({"app/a.py": UNTYPED, "one/app/a.py": "X = 1\n"})
    with pytest.raises(ArchRuleError):
        functions(project_of_two).that().reside_in("app/**").should().have_type_hints(refuse_any=limits["refuse_any"]).check()
    with pytest.raises(TypeError, match=r"^`refuse_any` is `None`, which is no value: leave it out, or give it one$"):
        functions(project_of_two).that().reside_in("app/**").should().have_type_hints(refuse_any=limits.get("refuse-any")).check()  # type: ignore[arg-type]
    # The folder a project is in, from a variable that is not set: another project was judged, whichever the rules run in.
    monkeypatch.chdir("one")
    monkeypatch.delenv("APP_ROOT", raising=False)
    with pytest.raises(TypeError, match=r"^`root` is `None`, which is no value: leave it out, or give it one$"):
        modules(project(os.environ.get("APP_ROOT"))).that().reside_in("app/**").should().not_import(third_party()).check()  # type: ignore[arg-type]
    lost: Any = None
    for option in ("script_dirs", "ignore", "runs"):
        with pytest.raises(TypeError, match=f"^`{option}` is `None`, which is no value: leave it out, or give it one$"):
            project(**{option: lost})
