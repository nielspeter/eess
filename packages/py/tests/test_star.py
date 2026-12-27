"""`from eess_py import *` is typed (plan 0686, task 118): `__all__` held a list made as the package is imported, of which mypy read
nothing, so each name of the builder was "not defined" after it."""

from __future__ import annotations

import ast
import pathlib
import subprocess
import sys

import eess_py
import eess_py._builder

TYPED = pathlib.Path(__file__).resolve().parent / "fixtures" / "typed"


def test_every_name_is_written_out_so_that_a_star_import_is_typed() -> None:
    ran = subprocess.run([sys.executable, "-m", "mypy", "--strict", "--config-file=", "--no-incremental", "star.py"], cwd=TYPED, capture_output=True, text=True)
    assert ran.returncode == 0, ran.stdout + ran.stderr
    written = ast.parse(pathlib.Path(eess_py.__file__).read_text(encoding="utf-8"))
    [names] = [node.value for node in written.body if isinstance(node, ast.Assign) and getattr(node.targets[0], "id", "") == "__all__"]
    assert isinstance(names, ast.List) and all(isinstance(name, ast.Constant) and isinstance(name.value, str) for name in names.elts)
    assert {*eess_py._builder.__all__} <= {*eess_py.__all__} and len({*eess_py.__all__}) == len(eess_py.__all__) == len(names.elts)
