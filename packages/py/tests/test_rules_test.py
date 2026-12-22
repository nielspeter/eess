"""`test_architecture = rules_test(RULES)`: the pytest test eess-py makes of a rule file's rules, which has no `.check()` to
forget (bug 0891). It is to run, fail and be chosen as a test its author wrote by hand, so each run here is held to that."""

from __future__ import annotations

import pathlib
import re
import subprocess
import sys

import pytest

RULES = """from eess_py import files, modules, project, stdlib

p = project(".")
app = modules(p).that().reside_in("app/**")
RULES = [
    app.should().not_import(files("app/a.py")).rule(id="app/no-a"),
    app.should().not_import(stdlib()).rule(id="app/no-stdlib"),
    app.should().be_free_of_cycles().excluding("app.gone").rule(id="app/no-cycles"),
    app.should().not_import(files("app/b.py")),
]
"""
MADE = "from arch_rules import RULES\n\nfrom eess_py import rules_test\n\ntest_architecture = rules_test(RULES)\n"
#: The same by hand, as the README's second form.
BY_HAND = """import pytest
from arch_rules import RULES

from eess_py import rules_of


@pytest.mark.parametrize("rule", rules_of(RULES), ids=[rule.id or repr(rule) for rule in rules_of(RULES)])
def test_architecture(rule):
    rule.check()
"""
NAMELESS = "ModulesRule(5 steps)"


@pytest.fixture
def folder(tmp_path: pathlib.Path) -> pathlib.Path:
    (tmp_path / "app").mkdir()
    (tmp_path / "app" / "a.py").write_text("X = 1\n", encoding="utf-8")
    (tmp_path / "app" / "b.py").write_text("import os\n", encoding="utf-8")
    (tmp_path / "arch_rules.py").write_text(RULES, encoding="utf-8")
    (tmp_path / "test_arch.py").write_text(MADE, encoding="utf-8")
    return tmp_path


def ran(folder: pathlib.Path, *args: str) -> tuple[int, str]:
    done = subprocess.run([sys.executable, "-m", "pytest", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1", "COLUMNS": "200"})
    return done.returncode, done.stdout + done.stderr


def outcomes(said: str) -> dict[str, str]:
    """Each test `pytest -v` ran, and how it went."""
    return dict(re.findall(r"^test_arch\.py::test_architecture\[(.+)\] (PASSED|FAILED|ERROR)", said, re.M))


def test_each_rule_is_a_test_of_its_own_and_a_violation_fails_its_own_alone(folder: pathlib.Path) -> None:
    code, said = ran(folder, "-v")
    assert code == 1 and outcomes(said) == {"app/no-a": "PASSED", "app/no-stdlib": "FAILED", "app/no-cycles": "PASSED", NAMELESS: "PASSED"}, said
    # The report is the one `check()` raises, on the author's line, and nothing of eess-py's stands around it.
    raised = subprocess.run([sys.executable, "-c", "import arch_rules\ntry: arch_rules.RULES[1].check()\nexcept AssertionError as e: print(e)"],
                            cwd=folder, capture_output=True, text=True, check=True).stdout.splitlines()
    assert len(raised) > 5 and [line.removeprefix("E").strip() for line in said.splitlines() if line.startswith("E ")] == [
        "eess_py._refusals.ArchRuleError: " + raised[0], *(line.strip() for line in raised[1:])], said
    assert ">   test_architecture = rules_test(RULES)" in said and "\ntest_arch.py:5: ArchRuleError\n" in said, said
    # What a rule that passes warns of stands on that line as well.
    assert re.search(r"/test_arch\.py:5: ArchWarning: \[eess\] Unused exclusion 'app\.gone'", said), said
    assert "_runtime.py" not in said and "hidden" not in said, said
    assert re.search(r"^\S*test_arch\.py:5: eess_py\._refusals\.ArchRuleError", ran(folder, "--tb=line")[1], re.M)


@pytest.mark.parametrize("options", [
    [], ["-x"], ["-k", "stdlib"], ["-k", "not stdlib"], ["test_arch.py::test_architecture[app/no-stdlib]"], ["--collect-only"], ["--lf"],
], ids=" ".join)
def test_it_is_chosen_and_stopped_as_a_test_written_by_hand(folder: pathlib.Path, options: list[str]) -> None:
    def told() -> tuple[int, dict[str, str], str]:
        if options == ["--lf"]:
            ran(folder)
        code, said = ran(folder, "-v", *options)
        return code, outcomes(said), re.sub(r" in \d.*", "", said.splitlines()[-1])
    made = told()
    (folder / "test_arch.py").write_text(BY_HAND, encoding="utf-8")
    assert made == told()
    assert made[0] == (0 if options in (["-k", "not stdlib"], ["--collect-only"]) else 1), made


@pytest.mark.parametrize(("rules", "says"), [
    ("RULES = []\n", "RULES holds no rule"),
    ("def RULES():\n    return []\n", "RULES holds no rule"),
    (RULES + "RULES.append(app)\n", "RULES[4] is not a rule (got ModulesFilters)"),
    (RULES + "RULES = RULES[0]\n", "RULES is ModulesRule, not a list of rules"),
    (RULES + "RULES = (rule for rule in RULES)\n", "RULES is generator, not a list of rules"),
], ids=["empty", "a function of none", "a chain with no condition", "one rule and no list", "a generator"])
def test_what_holds_no_rules_fails_and_is_never_a_file_of_no_tests(folder: pathlib.Path, rules: str, says: str) -> None:
    (folder / "arch_rules.py").write_text(rules, encoding="utf-8")
    code, said = ran(folder)
    assert code == 2 and says in said and "1 error in" in said, said
    assert re.search(r"^test_arch\.py:5: in <module>$", said, re.M) and "_runtime.py" not in said, said


def test_a_rule_file_that_raises_as_it_is_loaded_is_told_of_as_by_hand(folder: pathlib.Path) -> None:
    (folder / "arch_rules.py").write_text("raise LookupError('no such table')\n", encoding="utf-8")
    made = ran(folder)
    assert made[0] == 2 and "arch_rules.py:1: in <module>" in made[1] and "LookupError: no such table" in made[1], made[1]
    (folder / "test_arch.py").write_text(BY_HAND, encoding="utf-8")
    assert ran(folder)[0] == 2


def test_a_function_of_rules_two_rules_of_one_id_and_a_rule_that_examines_nothing(folder: pathlib.Path) -> None:
    (folder / "arch_rules.py").write_text(
        RULES + "one = RULES[0]\nnone = modules(p).that().reside_in('gone/**').should().be_free_of_cycles().rule(id='gone')\n"
        "def RULES():\n    return [one, one, none]\n", encoding="utf-8")
    code, said = ran(folder, "-v")
    assert code == 1 and sorted(outcomes(said).values()) == ["FAILED", "PASSED", "PASSED"] and outcomes(said)["gone"] == "FAILED", said


def test_a_project_whose_tests_end_with_test_does_not_collect_rules_test_itself(folder: pathlib.Path) -> None:
    (folder / "pytest.ini").write_text("[pytest]\npython_functions = test_* *_test\n", encoding="utf-8")
    code, said = ran(folder, "-v")
    assert code == 1 and "1 failed, 3 passed" in said, said


def test_pytest_is_imported_where_the_test_is_made_and_nowhere_before(folder: pathlib.Path) -> None:
    script = "import sys, arch_rules, eess_py\nassert 'pytest' not in sys.modules\neess_py.rules_test(arch_rules.RULES)\nassert 'pytest' in sys.modules\n"
    subprocess.run([sys.executable, "-c", script], cwd=folder, check=True)
    without = subprocess.run([sys.executable, "-c", "import sys; sys.modules['pytest'] = None\n" + script.replace("assert 'pytest' not in sys.modules\n", "")],
                             cwd=folder, capture_output=True, text=True)
    assert without.returncode == 1 and "pytest" in without.stderr.splitlines()[-1] and "ModuleNotFoundError" in without.stderr, without.stderr
