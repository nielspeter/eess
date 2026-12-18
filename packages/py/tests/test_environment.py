"""The environment reader (plan 0686, task 49): its values are the interpreter's own, as the recorders
read them (`native/conformance/record/py/rules.py` for a rule's environment, `wide_resolve.py` for the
path, the finders and the `.pth` lines, which `rules.py` sets per case), on the interpreter that runs
these tests, which py-tests runs on 3.12 and 3.15."""

from __future__ import annotations

import builtins
import importlib.util
import json
import pathlib
import subprocess
import sys
import unicodedata
from types import ModuleType
from typing import Any

import pytest

from eess_py import _environment

REPO = pathlib.Path(__file__).resolve().parents[3]
RECORD = REPO / "native/conformance/record/py"

# Names a rule may ask for: a function, a value read through a module, a class's method, a constant
# put together as the module runs, a module of another platform, a module named past a real one, a
# package's submodule, and one that is not the standard library's.
NAMES = [
    "os.getenv",
    "os.environ.get",
    "os.path.join",
    "datetime.datetime.now",
    "re.IGNORECASE",
    "msvcrt.getch",
    "json.decoder.JSONDecoder",
    "collections.abc.Mapping",
    "importlib.import_module",
    "requests.get",
]


def recorder(name: str) -> ModuleType:
    """A recorder, loaded as `rules.py` loads its siblings."""
    spec = importlib.util.spec_from_file_location(f"record_{name}", RECORD / f"{name}.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def rules() -> ModuleType:
    return recorder("rules")


@pytest.fixture(scope="module")
def read() -> _environment.Environment:
    return _environment.read(NAMES)


def test_what_rules_py_reads_for_a_rule_is_what_the_reader_reads(rules: ModuleType, read: _environment.Environment) -> None:
    recorded: dict[str, Any] = rules.environment_for(sys.executable, NAMES)
    # `rules.py` sets the path, the finders and the `.pth` lines of each case itself: compared below.
    set_by_the_case = {"sys_path", "meta_path_finders", "pth_import_lines"}
    ours: dict[str, object] = dict(read)
    assert set(recorded) - set_by_the_case <= set(ours)
    for key in set(recorded) - set_by_the_case:
        assert ours[key] == recorded[key], key


def test_the_path_the_finders_and_the_pth_lines_are_wide_resolves(read: _environment.Environment) -> None:
    # `wide_resolve.py` runs its reading in each venv's interpreter under `-I`, as here.
    script: str = recorder("wide_resolve").ENVIRONMENT
    ran = subprocess.run([sys.executable, "-I", "-B", "-c", script], capture_output=True, text=True, check=True)
    wide = json.loads(ran.stdout)
    ours: dict[str, object] = dict(read)
    for key in ("sys_path", "meta_path_finders", "pth_import_lines", "version_info", "extension_suffixes"):
        assert ours[key] == wide[key], key


def test_its_values_are_the_interpreters_own(read: _environment.Environment) -> None:
    assert read["version_info"] == list(sys.version_info[:3])
    assert read["unidata_version"] == unicodedata.unidata_version
    assert read["stdlib_module_names"] == sorted(sys.stdlib_module_names)
    assert read["builtin_module_names"] == sorted(sys.builtin_module_names)
    assert read["builtin_names"] == sorted(dir(builtins))
    # `-I`'s path: no script folder, no PYTHONPATH and no user site, so not this process's, which
    # pytest and the venv's editable install have changed.
    isolated = subprocess.run([sys.executable, "-I", "-c", "import sys, json; print(json.dumps(sys.path))"],
                              capture_output=True, text=True, check=True)
    assert read["sys_path"] == json.loads(isolated.stdout)
    assert str(pathlib.Path(__file__).parent) not in read["sys_path"]


def test_the_standard_librarys_named_modules(read: _environment.Environment) -> None:
    named = read["named_stdlib_modules"]
    assert "requests" not in named, "never a module of anybody else's"
    assert named["msvcrt"] is None, "another platform's module is null"
    assert "getenv" in (named["os"] or [])
    # `datetime.datetime` is no module: what is past `datetime` is a name in it.
    assert "datetime" in (named["datetime"] or []) and "datetime.datetime" not in named
    assert "IGNORECASE" in (named["re"] or [])
    assert "decoder" in (named["json"] or []) and "JSONDecoder" in (named["json.decoder"] or [])
    # `collections.abc` is a module of its own: `collections` holds it only once it is imported (3.12).
    assert "Mapping" in (named["collections.abc"] or [])


def test_the_names_a_rule_asks_for_are_rules_pys_on_every_recorded_plan(rules: ModuleType) -> None:
    plans = 0
    asked = 0
    for file in sorted((REPO / "native/conformance/cases/py-rules").glob("*/rules.json")):
        for rule in json.loads(file.read_text(encoding="utf-8"))["rules"]:
            plan = rule.get("plan")
            if not isinstance(plan, dict) or not isinstance(plan.get("chain"), list):
                continue
            plans += 1
            names = _environment.names_asked(plan)
            asked += len(names)
            assert names == rules.defined_names(plan), (file.parent.name, rule.get("name"))
    # The recorded plans are hundreds, a fair share of them asking for names (not a vacuous pass).
    assert plans > 300 and asked > 50, (plans, asked)


def test_the_steps_asking_for_names_are_the_engines() -> None:
    steps = json.loads((REPO / "native/crates/eess-py-native/steps.json").read_text(encoding="utf-8"))["steps"]
    marked = {step["name"] for step in steps if isinstance(step["args"], dict) and step["args"].get("names") == "definition"}
    assert _environment.DEFINITION_STEPS == marked


def test_a_rule_reads_the_names_its_plan_asks_for() -> None:
    plan = {"chain": [{"name": "calls", "args": [{"chain": [{"name": "project", "args": [{"root": "."}]}]}]},
                      {"name": "should", "args": []}, {"name": "notCall", "args": ["os.getenv", "not a name"]}]}
    environment = _environment.for_rule(plan)
    assert set(environment["named_stdlib_modules"]) == {"os"}
    with pytest.raises(ValueError):
        _environment.names_asked({})


def test_an_interpreter_that_cannot_be_read_is_said_so(tmp_path: pathlib.Path) -> None:
    with pytest.raises(_environment.EnvironmentNotRead, match="does not run"):
        _environment.read(python=str(tmp_path / "no-python"))
    failing = tmp_path / "python"
    failing.write_text("#!/bin/sh\necho 'it broke' >&2\nexit 3\n", encoding="utf-8")
    failing.chmod(0o755)
    with pytest.raises(_environment.EnvironmentNotRead, match="it broke"):
        _environment.read(python=str(failing))
