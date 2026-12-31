"""The repository's own rule in Python, `arch_rules.py` (plan 0686, task 62): `py-tests` runs it over the package as it
is (`eess check arch_rules.py`), and here over a copy, where a planted import fails it."""

from __future__ import annotations

import pathlib
import shutil
import subprocess
import sys

import pytest

REPO = pathlib.Path(__file__).resolve().parents[3]
#: Each rule of the file: the folder it judges, and a module of it to plant an import in.
JUDGED = {
    "py/the-kernel-knows-no-dialect": ("packages/core/python/src/eess", "_written.py"),
    "py/eess-md-stands-on-the-kernel-alone": ("packages/md/python/src/eess_md", "_runtime.py"),
    "py/eess-gherkin-stands-on-the-kernel-alone": ("packages/gherkin/python/src/eess_gherkin", "_runtime.py"),
    "py/eess-mermaid-stands-on-the-kernel-alone": ("packages/mermaid/python/src/eess_mermaid", "_runtime.py"),
    "py/eess-crossvalidate-stands-on-what-it-binds": ("packages/crossvalidate/python/src/eess_crossvalidate", "_runtime.py"),
    "py/stdlib-and-the-binding-only": ("packages/py/src/eess_py", "_environment.py"),
}

#: The rule that eess-crossvalidate reads eess-md by its doors (bug 1033), over eess-crossvalidate's modules.
DOORS = "py/eess-crossvalidate-reads-eess-md-by-its-doors"
#: The rule about what is raised (plan 1235, task 9), over the kernel and over eess-py, with how many classes it examines in each as they are.
RAISED = ("py/an-exception-comes-out-of-a-worker", [5, 3])
RULES = len(JUDGED) + 1 + len(RAISED[1])


@pytest.fixture
def copy(tmp_path: pathlib.Path) -> pathlib.Path:
    shutil.copy(REPO / "arch_rules.py", tmp_path)
    for package in (folder.partition("/src/")[0] for folder, _ in JUDGED.values()):
        shutil.copytree(REPO / package, tmp_path / package, ignore=shutil.ignore_patterns("tests", "__pycache__", ".*_cache"))
    return tmp_path


def eess(folder: pathlib.Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", "check", "arch_rules.py"], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})


def test_the_package_as_it_is_passes_and_each_of_its_modules_is_examined(copy: pathlib.Path) -> None:
    ran = eess(copy)
    assert ran.returncode == 0 and f"{RULES} rules across 1 file · 0 failing" in ran.stderr, ran.stdout + ran.stderr
    judged = subprocess.run([sys.executable, "-c", "from arch_rules import RULES; print(*(rule.violations().examined for rule in RULES))"],
                            cwd=copy, capture_output=True, text=True, check=True)
    there = [len(list((REPO / folder).rglob("*.py"))) for folder, _ in JUDGED.values()]
    doors = len(list((REPO / JUDGED["py/eess-crossvalidate-stands-on-what-it-binds"][0]).rglob("*.py")))
    assert [int(examined) for examined in judged.stdout.split()] == [*there, doors, *RAISED[1]] and min(there) > 3


@pytest.mark.parametrize("rule", JUDGED)
@pytest.mark.parametrize(("planted", "says"), [
    # `requests` is installed nowhere here, so what it imports is not known, which nothing suppresses; `pytest` is.
    ("import requests", "what `import requests` imports is not known"),
    ("def later() -> None:\n    import requests", "what `import requests` imports is not known"),
    ("import pytest", "`import pytest` imports `pytest`, which is none of what the rule allows"),
])
def test_a_planted_import_fails_it(copy: pathlib.Path, rule: str, planted: str, says: str) -> None:
    where = "/".join(JUDGED[rule])
    with (copy / where).open("a", encoding="utf-8") as module:
        module.write(f"\n{planted}\n")
    line = len((copy / where).read_text(encoding="utf-8").splitlines())
    ran = eess(copy)
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and f"1 of {RULES} rules failing · 1 violation" in said, said
    assert f"Rule: {rule} — " in said and says in said and f"{where}:{line} " in said, said


def test_a_private_module_of_eess_md_imported_by_eess_crossvalidate_fails_it(copy: pathlib.Path) -> None:
    where = "/".join(JUDGED["py/eess-crossvalidate-stands-on-what-it-binds"])
    with (copy / where).open("a", encoding="utf-8") as module:
        module.write("\nfrom eess_md._steps import SPELLING as PRIVATE\n")
    line = len((copy / where).read_text(encoding="utf-8").splitlines())
    ran = eess(copy)
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and f"1 of {RULES} rules failing · 1 violation" in said, said
    assert f"Rule: {DOORS} — " in said and "imports `eess_md._steps`, which the rule forbids" in said and f"{where}:{line} " in said, said


@pytest.mark.parametrize("where", ["packages/core/python/src/eess/_written.py", "packages/py/src/eess_py/_environment.py"])
def test_an_exception_that_comes_out_of_no_worker_fails_the_rule_about_it(copy: pathlib.Path, where: str) -> None:
    with (copy / where).open("a", encoding="utf-8") as module:
        module.write("\nclass Late(TimeoutError): ...\n")
    line = len((copy / where).read_text(encoding="utf-8").splitlines())
    ran = eess(copy)
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and f"1 of {RULES} rules failing · 1 violation" in said, said
    assert f"Rule: {RAISED[0]} — " in said and "`Late` does not extend `eess._refusals._Sent`" in said and f"{where}:{line} " in said, said
