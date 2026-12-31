"""`classes(p)` (plan 1235, task 4): each `class` statement of the project's files, wherever it stands, named as Python names it
(`Order.Meta`, `make.<locals>.Row`) and found at its first line, as a function is. "No repository outside its folder" is the folder
filters, `have_name_matching`, which asks a class's own name, and `not_exist`. Task 5: `extend`, by what the `class` statements write as
their bases, at any depth. Each red through `rule.check()` or the command."""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
import sys

import eess_binding
import pytest

from eess_py import ArchRuleError, Rule, classes, pattern, project


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


HOME, MODEL = "app/repositories/orders.py", "app/domain/model.py"
#: A repository in its folder, and another outside it, under two decorators.
STORES = {
    HOME: "class OrderRepository:\n    pass\n",
    MODEL: "import dataclasses\nimport typing\n\n\n@dataclasses.dataclass\n@typing.final\nclass StoreRepository:\n    pass\n",
}
#: A class with one in it, and two of one name.
NESTED = {MODEL: "class Order:\n    class Meta:\n        pass\n\n\nif True:\n    class Row:\n        pass\nelse:\n    class Row:\n        pass\n"}


@pytest.fixture(autouse=True)
def stand_in(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    (tmp_path / ".git").mkdir()
    monkeypatch.chdir(tmp_path)


def write(texts: dict[str, str]) -> None:
    for name, text in texts.items():
        pathlib.Path(name).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(name).write_text(text, encoding="utf-8")


def none_outside() -> Rule:
    return (classes(project()).that().have_name_matching(pattern("Repository$")).and_().do_not_reside_in("app/repositories/**")
            .should().not_exist().rule(id="repositories/at-home", because="a repository is looked for in one folder"))


def found(rule: Rule) -> list[tuple[str, int, str]]:
    return [(os.path.relpath(f.file), f.line, f.element) for f in rule.violations()]


def eess(*args: str) -> tuple[int, str, str]:
    ran = subprocess.run([sys.executable, "-m", "eess", *args], capture_output=True, text=True, env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})
    return ran.returncode, ran.stdout, ran.stderr


def test_a_repository_outside_its_folder_is_a_finding_and_one_in_it_is_not() -> None:
    write(STORES)
    with pytest.raises(ArchRuleError) as failed:
        none_outside().check()
    (one,) = failed.value.violations
    assert (os.path.relpath(one.file), one.line, one.element, one.message) == (MODEL, 5, "StoreRepository", "`StoreRepository` should not exist")
    assert one.suggestion == "Remove it, or change it so that the rule's filters no longer select it."
    # Moved as the rule asks, it passes.
    write({"app/repositories/stores.py": pathlib.Path(MODEL).read_text(encoding="utf-8"), MODEL: ""})
    none_outside().check()


@pytest.mark.parametrize("line", [5, 7], ids=["its first decorator", "its `class`"])
def test_a_decorated_class_is_waived_at_its_first_line_and_at_its_class(line: int) -> None:
    lines = STORES[MODEL].splitlines(keepends=True)
    lines.insert(line - 1, "# eess-exclude repositories/at-home: it moves with the next release\n")
    write({**STORES, MODEL: "".join(lines)})
    none_outside().check()


def test_an_exclusion_by_a_name_takes_the_class_of_that_name_alone() -> None:
    """`Order.Meta` is not `Order`; and two classes of one name in one file are both taken, as two functions are."""
    write(NESTED)
    every = classes(project()).should().not_exist()
    assert found(every) == [(MODEL, 1, "Order"), (MODEL, 2, "Order.Meta"), (MODEL, 7, "Row"), (MODEL, 10, "Row")]
    assert found(every.excluding("Order.Meta")) == [(MODEL, 1, "Order"), (MODEL, 7, "Row"), (MODEL, 10, "Row")]
    assert found(every.excluding("Order")) == [(MODEL, 2, "Order.Meta"), (MODEL, 7, "Row"), (MODEL, 10, "Row")]
    assert found(every.excluding("Row")) == [(MODEL, 1, "Order"), (MODEL, 2, "Order.Meta")]


def test_a_class_in_another_is_asked_by_its_own_name() -> None:
    write(NESTED)
    assert found(classes(project()).that().have_name_matching(pattern("^Order")).should().not_exist()) == [(MODEL, 1, "Order")]
    assert found(classes(project()).that().have_name_matching(pattern("^meta$", "i")).should().not_exist()) == [(MODEL, 2, "Order.Meta")]


def test_a_baseline_counts_two_classes_of_one_name_and_one_more_is_new() -> None:
    write({**NESTED, "rules.py": "from eess_py import classes, pattern, project\n\n"
           'RULES = [classes(project()).that().have_name_matching(pattern("^Row$")).should().not_exist().rule(id="app/no-row")]\n'})
    code, out, err = eess("baseline", "rules.py", "--output", "base.json")
    assert code == 0 and "2 entries accepted" in out + err, out + err
    assert eess("check", "rules.py", "--baseline", "base.json")[0] == 0
    write({MODEL: NESTED[MODEL] + "\n\nclass Row:\n    pass\n"})
    code, out, err = eess("check", "--format", "terminal", "rules.py", "--baseline", "base.json")
    assert code == 1 and "accepted 2" in out + err and "this run finds 3" in out + err, out + err


def test_a_rule_that_looks_at_none_says_of_how_many_in_the_report_a_program_reads() -> None:
    """Decision 7 of the plan. The line for a person is bug 1044's, on every subject at once."""
    write({**NESTED, "rules.py": "from eess_py import classes, pattern, project\n\n"
           'RULES = [classes(project()).that().have_name_matching(pattern("Repository$")).should().not_exist().rule(id="app/no-repository")]\n'})
    code, out, err = eess("check", "--format", "json", "rules.py")
    assert code == 0, out + err
    (rule,) = json.loads(out)["rules"]
    assert rule == {"rule": "classes that have name matching /Repository$/ should not exist", "ruleId": "app/no-repository", "examined": 0, "of": 4, "unit": "classes"}


def test_a_text_where_a_pattern_goes_is_refused_with_the_pattern_to_write() -> None:
    write(STORES)
    every = classes(project()).that()
    with pytest.raises(TypeError, match=r'write `pattern\(r"Repository\$"\)`'):
        every.have_name_matching("Repository$")  # type: ignore[arg-type]


ORM, DB, SHOP = "app/orm.py", "app/db.py", "app/shop.py"
#: A class of the project's, one under it by way of another module, and two under a class that a call gives.
MODELS = {
    ORM: "class Model:\n    pass\n",
    DB: "from app.orm import Model\n\n\ndef make():\n    return type('Base', (Model,), {})\n\n\nBase = make()\n\n\nclass Stored(Model):\n    pass\n",
    SHOP: "from app import db\n\n\nclass Order(db.Stored):\n    pass\n\n\nclass Row(db.Base):\n    pass\n\n\nclass Line(Row):\n    pass\n",
}
OF_A_VALUE = ("whether a class extends `app.orm.Model` is not known: `app.db.Base` is a value, and which class that is, its source does not say "
              "(2 classes wait on it: `app.shop.Row` and `app.shop.Line`)")


def no_model_in_the_shop(*names: str) -> Rule:
    return classes(project()).that().extend("app.orm.Model", *names).reside_in(SHOP).should().not_exist()


def test_a_class_two_steps_under_the_one_named_is_a_finding() -> None:
    write({**MODELS, SHOP: "from app import db\n\n\nclass Order(db.Stored):\n    pass\n\n\nclass Plain:\n    pass\n"})
    with pytest.raises(ArchRuleError) as failed:
        no_model_in_the_shop().check()
    (one,) = failed.value.violations
    assert (os.path.relpath(one.file), one.line, one.element, one.message) == (SHOP, 4, "Order", "`Order` should not exist")
    # The class named is none of its own.
    classes(project()).that().extend("app.orm.Model").reside_in(ORM).should().expect_empty().check()


def test_a_base_that_a_call_gives_is_one_cause_where_it_is_bound_and_what_it_says_to_do_settles_it() -> None:
    write(MODELS)
    order, cause = sorted(no_model_in_the_shop().violations(), key=lambda each: each.message)
    assert order.element == "Order" and (os.path.relpath(cause.file), cause.line, cause.element) == (DB, 8, "Base")
    assert cause.message == OF_A_VALUE
    assert cause.suggestion is not None and cause.suggestion.startswith(
        "Name `app.db.Base` too, and each class under it is selected, or leave the classes that wait on it out with `do_not_reside_in(…)`.")
    # Nothing lowers it.
    with pytest.raises(ArchRuleError, match=re.escape(OF_A_VALUE)):
        no_model_in_the_shop().excluding("Order", "Base").warn()
    assert found(no_model_in_the_shop("app.db.Base")) == [(SHOP, 4, "Order"), (SHOP, 8, "Row"), (SHOP, 12, "Line")]
    assert found(classes(project()).that().extend("app.orm.Model").do_not_reside_in(SHOP).should().not_exist()) == [(DB, 11, "Stored")]


def test_the_command_reds_on_what_extends_and_on_what_is_not_known() -> None:
    write({**MODELS, "rules.py": "from eess_py import classes, project\n\nRULES = [classes(project()).that().extend('app.orm.Model')"
           ".reside_in('app/shop.py').should().not_exist().rule(id='shop/no-model')]\n"})
    code, out, err = eess("check", "--format", "json", "rules.py")
    said = [(each["line"], each["message"]) for each in json.loads(out)["violations"]]
    assert code == 1 and sorted(said) == [(4, "`Order` should not exist"), (8, OF_A_VALUE)], out + err


LEAVE = "# eess-exclude shop/no-model: "
#: One class waived and one excluded, each in use; a waiver over a class that extends no model, on line 16.
EXCUSED = (f"from app import db\n\n\n{LEAVE}it is on its way out\nclass Order(db.Stored):\n    pass\n\n\nclass Line(db.Stored):\n    pass\n\n\n"
           f"class Kept:\n    pass\n\n{LEAVE}it was a model once\nclass Plain:\n    pass\n")


@pytest.mark.parametrize("door", ["check", "warn", "eess check"])
@pytest.mark.parametrize("followed", [True, False], ids=["each base is followed", "a base that cannot be"])
def test_what_is_left_over_beside_extend_is_said_only_where_each_base_is_followed(followed: bool, door: str) -> None:
    """ADR-028 clauses 1 and 6: a class whose base is not known may be what a waiver or an entry is for, so neither is called left over
    beside that cause. What is in use is so in both."""
    write({**MODELS, SHOP: EXCUSED + ("" if followed else "\n\nclass Row(db.Base):\n    pass\n")})
    if door == "eess check":
        write({"rules.py": "from eess_py import classes, project\n\nRULES = [classes(project()).that().extend('app.orm.Model').reside_in('app/shop.py')"
               ".should().not_exist().excluding('Line', 'Gone').rule(id='shop/no-model')]\n"})
        code, out, err = eess("check", "--format", "json", "rules.py")
        said = [each["message"] for each in json.loads(out)["violations"]]
        assert code == 1, out + err
    else:
        with pytest.raises(ArchRuleError) as failed:
            getattr(no_model_in_the_shop().excluding("Line", "Gone").rule(id="shop/no-model"), door)()
        said = [each.message for each in failed.value.violations]
    if followed:
        entry, waiver = sorted(said)
        assert entry.startswith("This exclusion excludes nothing: 'Gone' matches no finding of 'shop/no-model'.") or entry.startswith(
            'This exclusion excludes nothing: "Gone" matches no finding of "shop/no-model".'), entry
        assert waiver.startswith("This waiver waives nothing"), waiver
    else:
        assert said == [OF_A_VALUE.replace("(2 classes wait on it: `app.shop.Row` and `app.shop.Line`)", "(1 class waits on it: `app.shop.Row`)")]


@pytest.mark.parametrize(("name", "says"), [
    ("object", 'extend("object") asks for `object`, which every class extends, so it leaves none out'),
    ("len", "`len` is no class, so none extends it"),
    ("_struct.pack", "`_struct.pack` is no class, so none extends it"),
    ("app.orm", "`app.orm` is a module, which no class extends"),
    ("app.db.make", "`app.db.make` is a function, which no class extends"),
    ("app.orm.Modle", "`app.orm` binds no `Modle`"),
], ids=["what every class extends", "a builtin function", "a compiled module's function", "a module", "a function", "a name that is not there"])
def test_a_name_that_no_class_extends_never_passes(name: str, says: str) -> None:
    write(MODELS)
    with pytest.raises(Exception, match=re.escape(says)):
        classes(project()).that().extend(name).should().not_exist().check()


def test_a_class_of_python_s_own_is_named_by_any_of_its_names() -> None:
    """What the interpreter says and what the standard library's source does, joined: each class is under its base by every name of that."""
    write({"app/faults.py": "import enum\nimport json\nimport socket\nimport struct\nfrom typing import Generic, NamedTuple, TypeVar\n\nT = TypeVar('T')\n\n\n"
           "class Missing(KeyError): ...\nclass Unread(json.JSONDecodeError): ...\nclass Slow(socket.timeout): ...\nclass Torn(struct.error): ...\n"
           "class Kind(enum.IntEnum): ...\nclass Box(Generic[T]): ...\nclass Point(NamedTuple): ...\nclass Plain: ...\n"})

    def under(name: str) -> list[str]:
        return [element for _, _, element in found(classes(project()).that().extend(name).should().not_exist())]

    assert under("Exception") == ["Missing", "Unread", "Slow", "Torn"]
    assert under("LookupError") == ["Missing"] and under("ValueError") == ["Unread"]
    assert under("OSError") == under("IOError") == under("TimeoutError") == under("builtins.TimeoutError") == ["Slow"]
    assert under("struct.error") == under("_struct.error") == ["Torn"]
    assert under("enum.Enum") == under("int") == ["Kind"]
    assert under("typing.Generic") == ["Box"] and under("tuple") == ["Point"]


def test_a_class_of_a_package_that_is_not_installed_is_declared_missing() -> None:
    write({SHOP: "from absent import orm\n\n\nclass Order(orm.Model):\n    pass\n"})
    rule = classes(project()).that().extend("absent.orm.Model").should().not_exist()
    with pytest.raises(ArchRuleError, match=r"names nothing: `absent` is neither a module"):
        rule.check()
    assert found(rule.expect_missing("absent.orm.Model")) == [(SHOP, 4, "Order")]
