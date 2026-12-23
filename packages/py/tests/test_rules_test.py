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
#: The README's own two forms: the test eess-py makes, and the one an author writes.
README = re.findall(r"```python\n(.*?)```", (pathlib.Path(__file__).parents[1] / "README.md").read_text(encoding="utf-8"), re.S)
MADE, = (block for block in README if "= rules_test(RULES)" in block)
BY_HAND, = (block for block in README if "rules_of(RULES)" in block)
LINE = MADE.splitlines().index("test_architecture = rules_test(RULES)") + 1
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
    # The report `check()` raises is all that is printed of the failure, with nothing of eess-py's or pytest's around it.
    report = subprocess.run([sys.executable, "-c", "import arch_rules\ntry: arch_rules.RULES[1].check()\nexcept AssertionError as e: print(e)"],
                            cwd=folder, capture_output=True, text=True, check=True).stdout
    assert len(report.splitlines()) > 5
    assert re.search(r"^_+ test_architecture\[app/no-stdlib\] _+\n" + re.escape(report) + r"=+ warnings summary =+$", said, re.M), said
    # What a rule that passes warns of stands on the line that wrote the test, as the failure does where a line is asked for.
    assert re.search(rf"/test_arch\.py:{LINE}: ArchWarning: \[eess\] Unused exclusion 'app\.gone'", said) and "_runtime.py" not in said, said
    assert re.search(rf"^\S*test_arch\.py:{LINE}: Failed: Architecture Violation", ran(folder, "--tb=line")[1], re.M)


def test_what_a_green_rests_on_is_in_the_output_of_its_own_test(folder: pathlib.Path) -> None:
    rests = "`app/no-cycles` looked at 2 of the 4 Python files read"
    assert rests not in ran(folder)[1]
    said = ran(folder, "-rP")[1]
    _, passes = said.split("= PASSES =")
    of = passes[passes.index("test_architecture[app/no-cycles]"):].split("\n___")[0]
    assert "read 4 Python files under `" in of and rests in of, said


def test_a_rule_eess_py_refuses_prints_its_reason_alone_and_an_engine_fault_its_trace(folder: pathlib.Path) -> None:
    (folder / "arch_rules.py").write_text(RULES + "from eess_py import modules_named\nRULES = [app.should().not_import(modules_named('app/db')).rule(id='odd')]\n", encoding="utf-8")
    code, said = ran(folder)
    assert code == 1 and "app/db" in said and "_runtime.py" not in said and "def " not in said, said
    (folder / "conftest.py").write_text(
        "from eess_py import EngineFault, Terminals\n\n\ndef broken(self, request):\n    raise EngineFault('panic', 'the engine broke', None)\n\n\n"
        "Terminals._judged = broken\n", encoding="utf-8")
    code, said = ran(folder)
    assert code == 1 and "conftest.py:5: EngineFault" in said and "the engine broke" in said, said


#: `rules_test(RULES)` whose test its own text leaves to nothing, so that no rule is judged: the line told of is marked.
LEFT = {
    "called in a test": "def test_architecture():\n    rules_test(RULES)  # <-\n",
    "asserted": "def test_architecture():\n    assert rules_test(RULES)  # <-\n",
    "named in a test, and left": "def test_architecture():\n    made = rules_test(RULES)  # <-\n",
    "at the top, with no name": "rules_test(RULES)  # <-\n\n\ndef test_other():\n    pass\n",
    "by the module's name": "import eess_py\n\n\ndef test_architecture():\n    eess_py.rules_test(RULES)  # <-\n",
    "in a fixture": "@pytest.fixture(autouse=True)\ndef architecture():\n    rules_test(\n        RULES  # <-\n    )\n\n\ndef test_other():\n    pass\n",
}
IMPORTS = "import pytest\nfrom arch_rules import RULES\n\nfrom eess_py import ArchConfigError, rules_test\n\n\n"


def test_a_call_that_leaves_the_test_to_nothing_fails_on_its_line(folder: pathlib.Path) -> None:
    for form, body in LEFT.items():
        (folder / "test_arch.py").write_text(IMPORTS + body, encoding="utf-8")
        code, said = ran(folder, "--tb=short")
        line = next(n for n, text in enumerate((IMPORTS + body).splitlines(), 1) if "# <-" in text)
        told = [int(n) for n in re.findall(r"^test_arch\.py:(\d+): in ", said, re.M)]
        assert code and "TypeError: rules_test() makes a test and judges no rule itself" in said and "_runtime.py" not in said, (form, said)
        assert told and told[-1] in (line, line - 1), (form, told, line)
        # Its remedy, written there: each rule is a test, and the violated one fails (ADR-009 rule 2).
        assert "write `test_architecture = rules_test(RULES)` at the top of the test file" in said, (form, said)


#: Right uses, each of which makes its four tests, or none and says why.
RIGHT = """
import eess_py
import sys


def of(rules):
    return rules_test(rules)


test_returned = of(RULES)
test_marked = pytest.mark.usefixtures("tmp_path")(rules_test(RULES))
test_by_the_module = eess_py.rules_test(RULES)
test_over_lines = rules_test(
    RULES,
)
if RULES:
    test_in_a_block = rules_test(RULES)
held = {"test_in_a_dict": rules_test(RULES)}
globals().update(held)
globals()["test_through_globals"] = rules_test(RULES)
(test_walrus := rules_test(RULES))
test_typed: object = rules_test(RULES)
test_one = test_two = rules_test(RULES)
setattr(sys.modules[__name__], "test_set", rules_test(RULES))


def made():
    test_from_locals = rules_test(RULES)
    return locals()


globals().update(made())


class TestInAClass:
    test_static = staticmethod(rules_test(RULES))


def test_that_it_refuses():
    with pytest.raises(ArchConfigError):
        rules_test([])


def test_that_it_is_read():
    made = rules_test(RULES)
    assert callable(made)
    made(RULES[0])
"""


def test_a_right_use_is_left_alone(folder: pathlib.Path) -> None:
    (folder / "test_arch.py").write_text(IMPORTS + RIGHT, encoding="utf-8")
    code, said = ran(folder, "-W", "error::pytest.PytestWarning")
    assert code == 1 and "14 failed, 44 passed" in said and "TypeError" not in said, said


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
    (RULES + "RULES.append(RULES[0].check())\n", "RULES[4] is None, which is what `.check()` returns: write the rule in `RULES` without it"),
    (RULES + "RULES = RULES[0]\n", "RULES is ModulesRule, not a list of rules"),
    (RULES + "RULES = (rule for rule in RULES)\n", "RULES is generator, not a list of rules"),
], ids=["empty", "a function of none", "a chain with no condition", "a rule already checked", "one rule and no list", "a generator"])
def test_what_holds_no_rules_fails_and_is_never_a_file_of_no_tests(folder: pathlib.Path, rules: str, says: str) -> None:
    (folder / "arch_rules.py").write_text(rules, encoding="utf-8")
    code, said = ran(folder)
    assert code == 2 and says in said and "1 error in" in said, said
    assert re.search(rf"^test_arch\.py:{LINE}: in <module>$", said, re.M) and "_runtime.py" not in said, said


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
