"""`classes(p)` (plan 1235, task 4): each `class` statement of the project's files, wherever it stands, named as Python names it
(`Order.Meta`, `make.<locals>.Row`) and found at its first line, as a function is. "No repository outside its folder" is the folder
filters, `have_name_matching`, which asks a class's own name, and `not_exist`. Each red through `rule.check()` or the command."""

from __future__ import annotations

import json
import os
import pathlib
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
