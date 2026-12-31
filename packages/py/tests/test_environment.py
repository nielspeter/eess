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

import eess_py
from eess.internal import one_run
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


@pytest.fixture(scope="module")
def classes() -> _environment.CompiledClasses:
    return _environment.read_classes()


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
    marked = {kind: {step["name"] for step in steps if isinstance(step["args"], dict) and step["args"].get("names") == kind}
              for kind in ("definition", "class")}
    assert _environment.DEFINITION_STEPS == marked["definition"] | marked["class"]
    assert _environment.CLASS_STEPS == marked["class"] == {"extend"}
    options = [option for step in steps if isinstance(step["args"], dict) for option in step["args"].get("options", [])]
    assert _environment.DEFINITION_OPTIONS == {option["name"] for option in options if isinstance(option["takes"], dict) and "names" in option["takes"]} == {"enumerations"}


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


def test_what_the_classes_of_the_compiled_modules_extend(classes: _environment.CompiledClasses) -> None:
    held = classes["builtins"]
    assert isinstance(held, dict)
    # One class is one, by its own name before another that a module has for it.
    assert held["OSError"] == held["IOError"] == held["EnvironmentError"] == ["OSError", "Exception", "BaseException", "object"]
    assert held["object"] == ["object"]
    for module, name, said in (
        ("_socket", "timeout", ["TimeoutError", *held["TimeoutError"][1:]]),
        ("_struct", "error", ["_struct.error", "Exception", "BaseException", "object"]),
        ("_typing", "Generic", ["_typing.Generic", "object"]),
        ("time", "struct_time", ["time.struct_time", "tuple", "object"]),
    ):
        of_the_module = classes[module]
        assert isinstance(of_the_module, dict)
        assert of_the_module[name] == said, (module, name)
    # A function is no class, and what a module has beside what it defines is not told.
    assert "len" not in held and not [name for name in held if name.startswith("__")]


def test_they_are_what_the_interpreter_says_of_each_class_here(classes: _environment.CompiledClasses) -> None:
    told = 0
    for module, held in classes.items():
        if module not in sys.modules or isinstance(held, str):
            continue
        for name, extended in held.items():
            mro = getattr(sys.modules[module], name).__mro__
            told += 1
            assert len(extended) == len(mro) and [each.rpartition(".")[2] for each in extended[1:]] == [each.__name__ for each in mro[1:]], name
    assert told > 200, told


def test_the_recorder_reads_the_same_classes(rules: ModuleType, classes: _environment.CompiledClasses) -> None:
    assert json.loads(rules.interpreter(sys.executable, rules.COMPILED_CLASSES)) == classes


#: Stands in for the interpreter that `read_classes` asks: before what it is asked to run, it has compiled modules of its own.
HAS_MODULES = """
import importlib.machinery, os, sys


class Finds:
    @staticmethod
    def find_spec(name, path=None, target=None):
        return importlib.machinery.ModuleSpec(name, Finds) if name in DOES else None

    @staticmethod
    def create_module(spec):
        return None

    @staticmethod
    def exec_module(module):
        DOES[module.__name__](module)


def prints(module):
    print('{"modules": {}}', flush=True)
    os.write(1, b'{"modules": {}}\\n')
    module.Loud = type("Loud", (ValueError,), {"__module__": module.__name__})
    module.Read = type("Read", (KeyError if sys.stdin.read() or os.read(0, 1) else LookupError,), {"__module__": module.__name__})


def lacks(module):
    raise ImportError("libgone.so.8: cannot open shared object file")


def dies(module):
    os.kill(os.getpid(), 11)


def leaves(module):
    sys.exit("no more")


def ends(module):
    os._exit(3)


DOES = {"_a_loud": prints, "_b_lacking": lacks, "_c_deadly": dies, "_d_leaving": leaves, "_e_ending": ends}
sys.meta_path.insert(0, Finds)
sys.builtin_module_names += tuple(DOES)
sys.stdlib_module_names |= set(DOES)
exec(sys.argv.pop())
"""


def an_interpreter(folder: pathlib.Path, setup: str) -> str:
    """An interpreter that runs `setup` before what it is given to run."""
    (folder / "setup.py").write_text(setup, encoding="utf-8")
    python = folder / "python"
    # As it is asked: `-I -S -B -c <what to run>`.
    python.write_text(f'#!/bin/sh\necho "$1 $2 $3 $4" >>"{folder}/asked"\nexec "{sys.executable}" "$1" "$2" "$3" "{folder}/setup.py" "$5"\n',
                      encoding="utf-8")
    python.chmod(0o755)
    return str(python)


def test_a_compiled_module_that_prints_spoils_no_answer_and_one_that_ends_the_interpreter_is_left_out(
        tmp_path: pathlib.Path, classes: _environment.CompiledClasses) -> None:
    read = _environment.read_classes(an_interpreter(tmp_path, HAS_MODULES))
    loud = read.pop("_a_loud")
    assert isinstance(loud, dict)
    assert loud["Loud"][:2] == ["_a_loud.Loud", "ValueError"], "what it prints is no answer"
    assert loud["Read"][1] == "LookupError", "nothing is there for it to read"
    # What cannot be imported is said to be, with the reason: never that it has no class.
    assert read.pop("_b_lacking") == "ImportError: libgone.so.8: cannot open shared object file"
    assert read.pop("_c_deadly") == "the interpreter ends as it imports it (SIGSEGV)"
    assert read.pop("_d_leaving") == "SystemExit: no more"
    assert read.pop("_e_ending") == "the interpreter ends as it imports it (exit 3)"
    assert read == classes, "and every other is told as it was"
    # Once, and again for each of the two that ended it.
    assert (tmp_path / "asked").read_text(encoding="utf-8") == "-I -S -B -c\n" * 3


def test_an_interpreter_that_cannot_say_its_classes_is_said_so(tmp_path: pathlib.Path) -> None:
    with pytest.raises(_environment.EnvironmentNotRead, match="does not run"):
        _environment.read_classes(str(tmp_path / "no-python"))
    with pytest.raises(_environment.EnvironmentNotRead, match="it broke"):
        _environment.read_classes(an_interpreter(tmp_path, "import sys; sys.exit('it broke')"))
    # One that waits is stopped, and told with the module it waits for.
    waits = HAS_MODULES.replace("DOES = {", 'DOES = {"_0_waiting": lambda module: __import__("time").sleep(600), ')
    with pytest.raises(_environment.EnvironmentNotRead, match=r"extend: it was still importing `_0_waiting` after 5 s, and was stopped$"):
        _environment.read_classes(an_interpreter(tmp_path, waits), within=5)
    with pytest.raises(_environment.EnvironmentNotRead, match=r"extend: it had said nothing after 1 s, and was stopped$"):
        _environment.read_classes(an_interpreter(tmp_path, "import time; time.sleep(600)"), within=1)
    # One that ends whatever is left out is asked no more.
    with pytest.raises(_environment.EnvironmentNotRead, match=r"ends as it imports `\w+`, which it was told to leave out \((SIGSEGV|exit 3)\)$"):
        _environment.read_classes(an_interpreter(tmp_path, HAS_MODULES.replace("exec(", "import json; json.load = lambda file: {}\nexec(")))


def test_only_the_interpreters_own_modules_are_imported(
        tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, classes: _environment.CompiledClasses) -> None:
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", str(tmp_path / "venv")], check=True)
    python = tmp_path / "venv/bin/python"
    where = "import sysconfig; print(sysconfig.get_path('purelib'))"
    installed = pathlib.Path(subprocess.run([python, "-c", where], capture_output=True, text=True, check=True).stdout.strip())
    project = tmp_path / "project"
    project.mkdir()
    spoils = f"open({str(tmp_path / 'ran')!r}, 'w').close()\nclass Generic(KeyError): pass\n"
    # `msvcrt` is one of the standard library's that no Python but Windows' has.
    absent = next(name for name in ("msvcrt", "_scproxy") if name not in classes)
    for folder in (project, installed):
        (folder / "_typing.py").write_text(spoils, encoding="utf-8")
        (folder / f"{absent}{_environment.read(python=str(python))['extension_suffixes'][0]}").write_bytes(b"")
    (installed / "own.pth").write_text("import _typing\n", encoding="utf-8")
    monkeypatch.chdir(project)
    monkeypatch.setenv("PYTHONPATH", str(project))
    assert _environment.read_classes(str(python)) == classes
    assert not (tmp_path / "ran").exists()


def of_classes(*steps: dict[str, Any]) -> dict[str, Any]:
    return {"chain": [{"name": "classes", "args": [{"chain": [{"name": "project", "args": [{"root": "."}]}]}]}, *steps]}


def test_the_classes_are_read_once_in_a_run_and_only_for_a_rule_that_asks_what_a_class_extends(monkeypatch: pytest.MonkeyPatch) -> None:
    asked: list[str | None] = []

    def reads(python: str | None = None) -> _environment.CompiledClasses:
        asked.append(python)
        return {"builtins": {}}

    monkeypatch.setattr(_environment, "read_classes", reads)
    extends = of_classes({"name": "that", "args": []}, {"name": "extend", "args": ["enum.Enum"]})
    another = of_classes({"name": "that", "args": []}, {"name": "extend", "args": ["ValueError", "abc.ABC"]})
    names = of_classes({"name": "that", "args": []}, {"name": "haveDecorator", "args": ["dataclasses.dataclass"]})
    project = eess_py.project(".")
    assert "compiled_classes" not in project.environment(names) and "compiled_classes" not in _environment.for_rule(names)
    assert asked == []
    with one_run():
        assert "compiled_classes" not in project.environment(names)
        for plan in (extends, another, extends):
            assert project.environment(plan).get("compiled_classes") == {"builtins": {}}
        assert "compiled_classes" not in project.environment(names)
    assert len(asked) == 1
    # Outside a run nothing is kept, as of the rest of the environment.
    project.environment(extends)
    assert _environment.for_rule(extends).get("compiled_classes") == {"builtins": {}} and len(asked) == 3
