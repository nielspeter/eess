"""The repository's own rule in Python, `arch_rules.py` (plan 0686, task 62): `py-tests` runs it over the package as it
is (`eess check arch_rules.py`), and here over a copy, where a planted import fails it."""

from __future__ import annotations

import pathlib
import shutil
import subprocess
import sys

import pytest

REPO = pathlib.Path(__file__).resolve().parents[3]
PLANTED = "packages/py/src/eess_py/_cli.py"


@pytest.fixture
def copy(tmp_path: pathlib.Path) -> pathlib.Path:
    shutil.copy(REPO / "arch_rules.py", tmp_path)
    shutil.copytree(REPO / "packages/py", tmp_path / "packages/py", ignore=shutil.ignore_patterns("tests", "__pycache__", ".*_cache"))
    return tmp_path


def eess(folder: pathlib.Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess_py", "check", "arch_rules.py"], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})


def test_the_package_as_it_is_passes_and_each_of_its_modules_is_examined(copy: pathlib.Path) -> None:
    ran = eess(copy)
    assert ran.returncode == 0 and "1 rule across 1 file · 0 failing" in ran.stderr, ran.stdout + ran.stderr
    judged = subprocess.run([sys.executable, "-c", "from arch_rules import RULES; print(RULES[0].violations().examined)"],
                            cwd=copy, capture_output=True, text=True, check=True)
    assert int(judged.stdout) == len(list((REPO / "packages/py/src/eess_py").rglob("*.py"))) > 5


@pytest.mark.parametrize(("planted", "says"), [
    # `requests` is installed nowhere here, so what it imports is not known, which nothing suppresses; `pytest` is.
    ("import requests", "what `import requests` imports is not known"),
    ("def later() -> None:\n    import requests", "what `import requests` imports is not known"),
    ("import pytest", "`import pytest` imports `pytest`, which is none of what the rule allows"),
])
def test_a_planted_import_fails_it(copy: pathlib.Path, planted: str, says: str) -> None:
    with (copy / PLANTED).open("a", encoding="utf-8") as module:
        module.write(f"\n{planted}\n")
    line = len((copy / PLANTED).read_text(encoding="utf-8").splitlines())
    ran = eess(copy)
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "1 of 1 rule failing · 1 violation" in said, said
    assert "Rule: py/stdlib-and-the-binding-only — " in said and says in said and f"{PLANTED}:{line} " in said, said
