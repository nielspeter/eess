"""A name that comes from a module of the project's own that is found and not read (it does not parse, or is not UTF-8): the
rules that ask what a name is say that they cannot judge it. They passed over it where the rule did not select the unread file
itself: by an import that names it, once the file was left out as its own finding says to (bug 1000), and by a `*` import (bug
1006). A `*` import that takes `__package__` from a module whose `__all__` lists it moves the relative imports after it (bug
0962). What a module that nobody finds hands on is passed over still, by a `*` as by its name (plan 0686, a limit)."""

from __future__ import annotations

import pathlib
from collections.abc import Callable

import eess_binding
import pytest

from eess_py import ArchRuleError, Project, Rule, calls, files, functions, modules, project, references

TAKES = "from app.marks import {names}\n\n\n@mark\ndef of_b(x: int) -> None: ...\n\n\nmark(len)\n"
NO_PARSE = "from functools import cache as mark\ndef (:\n"
RULES: dict[str, Callable[[Project], Rule]] = {
    "have_decorator": lambda p: functions(p).that().have_decorator("functools.cache").should().expect_empty(),
    "call": lambda p: calls(p).that().call("functools.cache").should().expect_empty(),
    "not_call": lambda p: calls(p).should().not_call("functools.cache"),
    "not_read": lambda p: references(p).should().not_read("functools.cache"),
}
# What each says of the file: at the decorator's line and at the call's.
LINES = {"have_decorator": [4], "call": [4, 8], "not_call": [4, 8], "not_read": [4, 8]}
UNREAD = {"does not parse": NO_PARSE.encode(), "is not UTF-8": b"# caf\xe9\nfrom functools import cache as mark\n"}


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def writes(folder: pathlib.Path, texts: dict[str, str | bytes]) -> str:
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_bytes(text if isinstance(text, bytes) else text.encode())
    return str(folder)


def causes(rule: Rule, file: str) -> list[tuple[int, str]]:
    """What the rule says of `file`, each a cause that nothing waives; and its `check()` is red."""
    with pytest.raises(ArchRuleError):
        rule.check()
    found = [each for each in rule.violations() if each.file.endswith(file)]
    assert found and all(each.data["bypassFilters"] for each in found), found
    return sorted((each.line, each.message) for each in found)


@pytest.mark.parametrize("name", RULES)
@pytest.mark.parametrize("names", ["mark", "*"])
@pytest.mark.parametrize("how", UNREAD)
def test_a_name_from_a_module_that_is_not_read_is_not_judged_once_the_file_is_left_out(tmp_path: pathlib.Path, how: str, names: str, name: str) -> None:
    root = writes(tmp_path, {"app/__init__.py": "", "app/marks.py": UNREAD[how], "app/uses.py": TAKES.format(names=names)})
    said = causes(RULES[name](project(root, ignore=["app/marks.py"])), "uses.py")
    # A `*` import of it may bind a builtin's name too: `int`, read on line 5.
    assert sorted({line for line, _ in said}) == sorted(LINES[name] + [5] * (names == "*" and name == "not_read")), said
    assert all("`app.marks`, which it comes from, is a module of the project that is not read" in message for _, message in said), said


@pytest.mark.parametrize("names", ["mark", "*"])
def test_a_name_from_a_module_that_is_read_is_judged_though_the_file_is_left_out(tmp_path: pathlib.Path, names: str) -> None:
    root = writes(tmp_path, {"app/__init__.py": "", "app/marks.py": "from functools import cache as mark\n", "app/uses.py": TAKES.format(names=names)})
    found = calls(project(root, ignore=["app/marks.py"])).should().not_call("functools.cache").violations()
    assert sorted(each.line for each in found) == [4, 8] and not any("is not known" in each.message for each in found), found


def test_a_name_the_file_binds_itself_after_the_star_is_judged(tmp_path: pathlib.Path) -> None:
    root = writes(tmp_path, {"m.py": NO_PARSE, "a.py": 'from m import *\nfrom os import getenv\n\ngetenv("X")\n'})
    found = calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv").violations()
    assert [(each.line, each.message.partition(",")[0]) for each in found] == [(4, "`getenv()` calls `os.getenv`")], found


SAFE = "def run(x: str) -> None: ...\n\n\ndef fetch(x: str) -> None: ...\n"
# What `m` binds, where it is read: each name the forms below bind themselves, to what the rule forbids.
GIVES = "".join(f"from os import getenv as {name}\n" for name in ("j", "run", "go", "K", "kept", "fetch"))
# What `a.py` writes after `from m import *`: a name it binds itself and uses, and the line of the use.
BOUND_TOO = {
    "an import under another name, used after": ("from json import loads as j\n\nj('1')\n", 4),
    "an import of a name, used after": ("from safe import run\n\nrun('X')\n", 4),
    "a function, used after": ("def go(x: str) -> None: ...\n\n\ngo('X')\n", 5),
    "a class, used after": ("class K:\n    def go(self) -> None: ...\n\n\nK()\n", 6),
    "used before its function": ("fetch('X')\n\n\ndef fetch(x: str) -> None: ...\n", 2),
    "used before its import": ("fetch('X')\nfrom safe import fetch\n", 2),
    "in a function called before its import": ("def f() -> None:\n    fetch('X')\n\n\nf()\nfrom safe import fetch\n", 3),
    "bound to itself": ("fetch = fetch\nfetch('X')\n", 3),
    "given to another name before its function": ("kept = fetch\n\n\ndef fetch(x: str) -> None: ...\n\n\nkept('X')\n", 8),
    "bound on one way only": ("if __debug__:\n    from json import loads as j\n\nj('1')\n", 5),
}


@pytest.mark.parametrize("form", BOUND_TOO)
def test_a_name_the_file_binds_itself_under_a_star_of_an_unread_module_is_not_judged(tmp_path: pathlib.Path, form: str) -> None:
    """Which of the two the name is turns on the order of the statements, which is not read: a doubt, wherever the binding
    stands, and never a pass (a use before the binding is the unread module's in Python). One path with a module that is read."""
    text, line = BOUND_TOO[form]
    root = writes(tmp_path, {"m.py": NO_PARSE, "safe.py": SAFE, "a.py": "from m import *\n" + text})
    said = causes(calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv"), "a.py")
    assert line in [at for at, _ in said], said
    assert all("a `*` import of `m`, a module of the project that is not read, may bind it too" in message for _, message in said), said


@pytest.mark.parametrize("form", BOUND_TOO)
def test_a_star_of_an_unread_module_is_answered_as_one_of_a_module_that_binds_the_name(tmp_path: pathlib.Path, form: str) -> None:
    """The same file over a module that is read and binds the name is a doubt at the same line, so the two cannot drift apart."""
    text, line = BOUND_TOO[form]
    root = writes(tmp_path, {"m.py": GIVES, "safe.py": SAFE, "a.py": "from m import *\n" + text})
    said = causes(calls(project(root)).that().reside_in("a.py").should().not_call("os.getenv"), "a.py")
    assert line in [at for at, _ in said] and all("a `*` import binds it too" in message for _, message in said), said


def test_a_module_nobody_finds_hands_on_nothing_by_a_star_as_by_its_name(tmp_path: pathlib.Path) -> None:
    """The stated limit, and one answer for both forms: were the `*` a doubt, the import that names the same would be too."""
    root = writes(tmp_path, {"star.py": 'from ghost_xyz import *\n\ngetenv("X")\n', "named.py": 'from ghost_xyz import getenv\n\ngetenv("X")\n'})
    said = {file: calls(project(root)).that().reside_in(file).should().not_call("os.getenv").violations() for file in ("star.py", "named.py")}
    assert said == {"star.py": [], "named.py": []}, said


@pytest.mark.parametrize("listed", ['["__package__"]', '("__package__", "WHO")', '["__pack" "age__"]'])
def test_a_star_import_that_takes_a_package_moves_the_relative_imports(tmp_path: pathlib.Path, listed: str) -> None:
    root = writes(tmp_path, {
        "gives/__init__.py": "", "gives/listed.py": f"WHO = 0\n__all__ = {listed}\n", "gives/util.py": "WHO = 1\n",
        "takes/__init__.py": "", "takes/util.py": "WHO = 2\n", "takes/star_listed.py": "from gives.listed import *\nfrom .util import WHO\n",
    })
    rule = modules(project(root)).that().reside_in("takes/star_listed.py").should().only_import(files("gives/listed.py", "takes/util.py"))
    [(line, message)] = causes(rule, "star_listed.py")
    assert line == 2 and "this module sets its own `__package__`" in message, message


def test_a_star_import_of_a_module_that_lists_other_names_moves_nothing(tmp_path: pathlib.Path) -> None:
    root = writes(tmp_path, {
        "gives/__init__.py": "", "gives/listed.py": '__all__ = ["__doc__"]\n',
        "takes/__init__.py": "", "takes/util.py": "WHO = 2\n", "takes/star_listed.py": "from gives.listed import *\nfrom .util import WHO\n",
    })
    rule = modules(project(root)).that().reside_in("takes/star_listed.py").should().only_import(files("gives/listed.py", "takes/util.py"))
    assert rule.violations() == []
