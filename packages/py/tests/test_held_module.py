"""A name that is given what `importlib.import_module` or `__import__` returns, with the module's name written out, is the module,
as `import m as k` binds it (bug 1009): `k = importlib.import_module("m")`, then `k.fetch()`, was passed over, whatever `m.fetch`
is. Which function the call is of is asked as the rules of imports ask it, through `as` and an assignment. What is taken of
such a call in the call's own expression is a name of the module too (bug 1012): `__import__("os").system()`. What a function
returns, a list or an object holds, or a parameter is given is not followed (plan 0686, a limit): pinned here."""

from __future__ import annotations

import pathlib

import eess_binding
import pytest

from eess_py import ArchRuleError, calls, except_handlers, functions, project, references

M = "from os import getenv as fetch\n"
# What `a.py` writes, and the line of the call that is `os.getenv`.
FOLLOWED = {
    "import_module": ("import importlib\n\nk = importlib.import_module('m')\nk.fetch('X')\n", 4),
    "import_module, imported by name": ("from importlib import import_module\n\nk = import_module('m')\nk.fetch('X')\n", 4),
    "__import__": ("k = __import__('m')\nk.fetch('X')\n", 2),
    "__import__ of a dotted name, which returns the first": ("k = __import__('os.path')\nk.getenv('X')\n", 2),
    "a module of Python's own": ("import importlib\n\nk = importlib.import_module('os')\nk.getenv('X')\n", 4),
    "in a function": ("import importlib\n\n\ndef f() -> None:\n    k = importlib.import_module('m')\n    k.fetch('X')\n", 6),
    "given on to another name": ("import importlib\n\nk = importlib.import_module('m')\nj = k\nj.fetch('X')\n", 5),
    "taken by another module": ("from holder import k\n\nk.fetch('X')\n", 3),
    "the function under another name": ("from importlib import import_module as im\n\nk = im('m')\nk.fetch('X')\n", 4),
    "the module under another name": ("import importlib as il\n\nk = il.import_module('m')\nk.fetch('X')\n", 4),
    "the function handed on": ("import importlib\n\nload = importlib.import_module\nk = load('m')\nk.fetch('X')\n", 5),
    "given another call's value first": ("import importlib\n\nk = len('x')\nk = importlib.import_module('m')\nk.fetch('X')\n", 5),
    "given another call's value after, as `import m as k` is": ("import importlib\n\nk = importlib.import_module('m')\nk = len('x')\nk.fetch('X')\n", 5),
    "one of two calls writes the name": ("import importlib\n\nname = 'm'\nk = importlib.import_module('m')\nk = importlib.import_module(name)\nk.fetch('X')\n", 6),
}
# What is taken of the call in the call's own expression (bug 1012).
FOLLOWED.update({
    "taken of `import_module` on its own line": ("import importlib\n\nimportlib.import_module('m').fetch('X')\n", 3),
    "taken of `__import__` on its own line": ("__import__('os').getenv('X')\n", 1),
    "taken of the function under another name": ("from importlib import import_module as im\n\nim('m').fetch('X')\n", 3),
    "taken of the call, given a name, and called": ("import importlib\n\nf = importlib.import_module('m').fetch\nf('X')\n", 4),
    "taken of `__import__` of a dotted name": ("__import__('os.path').getenv('X')\n", 1),
    "taken of the call in a function": ("import importlib\n\n\ndef f() -> None:\n    importlib.import_module('m').fetch('X')\n", 5),
    # A decorator that is a name alone is called with what it decorates (the review of pull request #473, B1).
    "a decorator taken of the call, with no call of its own": ("import importlib\n\n\n@importlib.import_module('m').fetch\ndef f() -> None: ...\n", 4),
    "such a decorator of a class, the second of two": ("def same(x: object) -> object:\n    return x\n\n\n@same\n@__import__('os').getenv\nclass K: ...\n", 6),
    "taken of the call beside a `*` import of a module that is read": ("from holder import *\n\n__import__('os').getenv('X')\n", 3),
})
# A `*` import that is not read through may bind the function's name: what is taken of the call, and a name that is given it, is
# the module in doubt, said as a call of a builtin is in such a file (the review of pull request #473, B2). The line of the cause.
STARS = ["from os import *", "from ghost_xyz import *", "from puts_together import *"]
PAST_A_STAR = {
    "taken of `__import__`": ("{star}\n\n__import__('os').getenv('X')\n", 3, "a `*` import may bind `__import__`"),
    "a name given `__import__`": ("{star}\n\nk = __import__('os')\nk.getenv('X')\n", 4, "what `k.getenv()` calls is not known"),
    "the builtin itself, as before": ("{star}\n\nopen('f')\n", 3, "a `*` import may bind `open`"),
}
# The call writes a module's name out, and not all that Python reads the module from: what is taken of what it returns, or of a
# name that is given it, is not known, as the import is not to the rules of imports (ADR-026 clause 3; the same review, S1).
UNWRITTEN = {
    "taken of a relative name whose package is no text": ("import importlib\n\nimportlib.import_module('.m', __package__).fetch('X')\n", 3),
    "a name given that": ("import importlib\n\nk = importlib.import_module('.m', __package__)\nk.fetch('X')\n", 4),
    "a fromlist of an empty name": ("__import__('os.path', fromlist=['']).join('a', 'b')\n", 1),
    "a fromlist of a star": ("__import__('os.path', fromlist=['*']).join('a', 'b')\n", 1),
    "a fromlist held in a variable": ("fl = ['x']\n__import__('os.path', fromlist=fl).join('a', 'b')\n", 2),
    "a name given a call with such a fromlist": ("fl = ['x']\nk = __import__('os.path', fromlist=fl)\nk.join('a', 'b')\n", 3),
}
# The same, written as the statement: the name given a call's value and bound by an import, in both orders.
AS_A_STATEMENT = ["k = len('x')\nimport m as k\n\nk.fetch('X')\n", "import m as k\n\nk = len('x')\nk.fetch('X')\n"]
NOT_FOLLOWED = {
    "taken of what a function returns": "import importlib\n\n\ndef made() -> object:\n    return importlib.import_module('m')\n\n\nmade().fetch('X')\n",
    "stored on an object": "import importlib\n\n\nclass Box:\n    held = None\n\n\nBox.held = importlib.import_module('m')\nBox.held.fetch('X')\n",
    "passed as an argument": "import importlib\n\n\ndef use(given: object) -> None:\n    given.fetch('X')\n\n\nuse(importlib.import_module('m'))\n",
    "taken of a function of the file's own by that name": "def import_module(name: str) -> object: ...\n\n\nimport_module('m').fetch('X')\n",
    "taken of a call whose name is computed": "import importlib\n\nname = 'm'\nimportlib.import_module(name).fetch('X')\n",
    "returned by a function": "import importlib\n\n\ndef made() -> object:\n    return importlib.import_module('m')\n\n\nk = made()\nk.fetch('X')\n",
    "stored in a list": "import importlib\n\nbox = [importlib.import_module('m')]\nk = box[0]\nk.fetch('X')\n",
    "a name that is computed": "import importlib\n\nname = 'm'\nk = importlib.import_module(name)\nk.fetch('X')\n",
    "a function of the file's own by that name": "def import_module(name: str) -> object: ...\n\n\nk = import_module('m')\nk.fetch('X')\n",
    "__import__ with a fromlist, which returns the last": "k = __import__('os.path', fromlist=['join'])\nk.getenv('X')\n",
}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def writes(folder: pathlib.Path, a: str, m: str = M) -> str:
    files = {"m.py": m, "holder.py": "import importlib\n\nk = importlib.import_module('m')\n", "puts_together.py": "__all__ = ['a'] + ['b']\na = b = 1\n", "a.py": a}
    for name, text in files.items():
        (folder / name).write_text(text, encoding="utf-8")
    return str(folder)


@pytest.mark.parametrize("form", FOLLOWED)
def test_a_name_given_what_a_call_that_imports_by_name_returns_is_the_module(tmp_path: pathlib.Path, form: str) -> None:
    text, line = FOLLOWED[form]
    rule = calls(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_call("os.getenv")
    with pytest.raises(ArchRuleError):
        rule.check()
    found = rule.violations()
    assert [each.line for each in found] == [line] and "calls `os.getenv`, which the rule forbids" in found[0].message, found


@pytest.mark.parametrize("star", STARS)
@pytest.mark.parametrize("form", PAST_A_STAR)
def test_past_a_star_import_that_is_not_read_through_the_module_is_in_doubt(tmp_path: pathlib.Path, form: str, star: str) -> None:
    text, line, says = PAST_A_STAR[form]
    name = "open" if "open" in text else "os.getenv"
    rule = calls(project(writes(tmp_path, text.format(star=star)))).that().reside_in("a.py").should().not_call(name)
    with pytest.raises(ArchRuleError):
        rule.check()
    found = [each for each in rule.violations() if each.line == line]
    assert found and all(each.data["bypassFilters"] for each in found) and any(says in each.message for each in found), found


def test_past_such_a_star_import_another_name_than_the_one_asked_for_is_nothing(tmp_path: pathlib.Path) -> None:
    """The doubt is said where what is asked for is what would be taken of the module, and nowhere else."""
    root = writes(tmp_path, "from ghost_xyz import *\n\n__import__('json').dumps('X')\n")
    assert calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv").violations() == []


@pytest.mark.parametrize("form", UNWRITTEN)
def test_what_is_taken_of_a_call_that_does_not_write_the_rest_is_not_known(tmp_path: pathlib.Path, form: str) -> None:
    text, line = UNWRITTEN[form]
    asked = (calls(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_call("os.getenv"),
             references(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_read("os.environ"))
    for rule in asked:
        with pytest.raises(ArchRuleError):
            rule.check()
        found = [each for each in rule.violations() if each.line == line]
        assert found and all(each.data["bypassFilters"] and "what Python reads that name from, or takes of it, is not" in each.message for each in found), found


def test_a_name_given_such_a_call_is_a_module_and_read_alone_it_is_a_doubt_only_where_a_module_is_asked_for(tmp_path: pathlib.Path) -> None:
    """Which module it is is not known, and that it is one is: a read of the name with nothing taken of it is no doubt under a
    rule that asks for no module, and the doubt under one that does (the second look at pull request #473)."""
    root = writes(tmp_path, "import importlib\n\nk = importlib.import_module('.m', __package__)\nprint(k)\n")
    assert references(project(root)).that().reside_in("a.py").should().not_read("os.environ").violations() == []
    rule = references(project(root)).that().reside_in("a.py").should().not_read("m")
    with pytest.raises(ArchRuleError):
        rule.check()
    found = [each for each in rule.violations() if each.line == 4]
    assert found and all(each.data["bypassFilters"] and "what Python reads that name from, or takes of it, is not" in each.message for each in found), found


def test_dunder_import_of_a_name_with_no_dot_returns_that_module_whatever_its_fromlist(tmp_path: pathlib.Path) -> None:
    """`__import__("os", fromlist=fl)` is `os`: what it takes of the module is not written, and what it returns is."""
    root = writes(tmp_path, "fl = ['x']\nk = __import__('os', fromlist=fl)\nprint(k)\nk.getenv('X')\n__import__('os', fromlist=['*']).getenv('X')\n")
    read = references(project(root)).that().reside_in("a.py").should().not_read("os")
    called = calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv")
    for rule, lines in ((read, {3, 4, 5}), (called, {4, 5})):
        with pytest.raises(ArchRuleError):
            rule.check()
        found = rule.violations()
        assert {each.line for each in found} == lines and not any(each.data.get("bypassFilters") for each in found), found


def test_a_read_of_such_a_name_is_the_modules_too(tmp_path: pathlib.Path) -> None:
    root = writes(tmp_path, "import importlib\n\nk = importlib.import_module('os')\nprint(k.environ)\n")
    found = references(project(root)).that().reside_in("a.py").should().not_read("os.environ").violations()
    assert [each.line for each in found] == [4], found


def test_the_module_that_such_a_call_names_is_not_read(tmp_path: pathlib.Path) -> None:
    """As `import m as k` of a module that does not parse: the name is not judged, and the finding says why."""
    root = writes(tmp_path, FOLLOWED["import_module"][0], M + "def (:\n")
    rule = calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv")
    with pytest.raises(ArchRuleError):
        rule.check()
    [found] = rule.violations()
    assert found.line == 4 and found.data["bypassFilters"] and "`m`, which it comes from, is a module of the project that is not read" in found.message, found


def test_two_modules_given_one_name_are_not_told_apart(tmp_path: pathlib.Path) -> None:
    text = "import importlib\n\nif __debug__:\n    k = importlib.import_module('m')\nelse:\n    k = importlib.import_module('json')\nk.fetch('X')\n"
    rule = calls(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_call("os.getenv")
    [found] = rule.violations()
    assert found.line == 7 and found.data["bypassFilters"] and "`k` is assigned `json` and `m`" in found.message, found


@pytest.mark.parametrize("text", AS_A_STATEMENT)
def test_the_statement_gives_what_the_call_gives_beside_another_calls_value(tmp_path: pathlib.Path, text: str) -> None:
    """The held form never says less than its statement: both are the finding, in both orders (the order is not read)."""
    found = calls(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_call("os.getenv").violations()
    assert [each.line for each in found] == [4] and "calls `os.getenv`" in found[0].message, found


@pytest.mark.parametrize("form", NOT_FOLLOWED)
def test_what_is_returned_stored_or_not_written_out_is_not_followed(tmp_path: pathlib.Path, form: str) -> None:
    """Pinned: none of these is the module to eess-py, and each passes."""
    rule = calls(project(writes(tmp_path, NOT_FOLLOWED[form]))).that().reside_in("a.py").should().not_call("os.getenv")
    assert rule.violations() == []


def test_names_that_turn_on_each_other_are_not_followed_and_nothing_breaks(tmp_path: pathlib.Path) -> None:
    text = "a = b.import_module('m')\nb = a.import_module('m')\nk = k.import_module('m')\na.fetch('X')\nk.fetch('X')\n"
    rule = calls(project(writes(tmp_path, text))).that().reside_in("a.py").should().not_call("os.getenv")
    assert rule.violations() == []


def test_a_decorator_and_a_handlers_type_taken_of_a_call_are_no_name_still(tmp_path: pathlib.Path) -> None:
    """Of a decorator that a rule filters by and of what a handler catches a rule says that such an expression is no name, as
    before: a cause, never a pass. Only calls and reads have the name (bug 1012); the call that Python makes of a decorator is one."""
    text = "@__import__('functools').cache\ndef kept() -> int:\n    return 1\n\n\ntry:\n    kept()\nexcept __import__('json').JSONDecodeError:\n    pass\n"
    root = project(writes(tmp_path, text))
    decorated = functions(root).that().reside_in("a.py").have_decorator("functools.cache").should().expect_empty()
    caught = except_handlers(root).that().reside_in("a.py").catch_broadly().should().not_be_silent()
    for rule, says in ((decorated, "is no name"), (caught, "what it catches is an expression")):
        with pytest.raises(ArchRuleError):
            rule.check()
        found = rule.violations()
        assert found and all(each.data["bypassFilters"] and says in each.message for each in found), found
