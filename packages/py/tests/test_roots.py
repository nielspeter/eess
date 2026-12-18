"""The roots (plan 0686, tasks 50 and 51; ADR-026 clause 2), against their oracles: the folders a real
`uv sync` puts on the synced interpreter's `sys.path` through its editable installs, and the folders
pytest itself puts there while it collects (`roots_recorder.py`), in its prepend and importlib modes,
one run at a time. Needs `uv` on the path, and the network or uv's cache for the build backends."""

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import sys

import pytest

from eess_py import _roots

FIXTURES = pathlib.Path(__file__).resolve().parent / "fixtures" / "roots"
HERE = pathlib.Path(__file__).resolve().parent


@pytest.fixture(scope="module")
def uv() -> str:
    found = shutil.which("uv")
    assert found, "the roots' oracle is a real `uv sync`: put uv on the path"
    return found


@pytest.fixture
def copy(tmp_path: pathlib.Path) -> pathlib.Path:
    """The fixtures, copied where no configuration of the repository's is above them."""
    shutil.copytree(FIXTURES, tmp_path / "roots")
    return tmp_path / "roots"


def paths(roots: list[_roots.Root]) -> list[str]:
    return [root.path for root in roots]


def gained(folder: pathlib.Path, python: str, project: pathlib.Path) -> list[str]:
    """What pytest put on the path collecting from `folder`, relative to `project`."""
    record = folder / ".roots.json"
    env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
    env.pop("PYTEST_ADDOPTS", None)
    env.pop("PYTHONPATH", None)
    ran = subprocess.run([python, str(HERE / "roots_recorder.py"), str(record), "--collect-only", "-q", "-p", "no:cacheprovider"],
                         cwd=folder, env=env, capture_output=True, text=True)
    assert record.is_file(), ran.stdout + ran.stderr
    said: list[str] = json.loads(record.read_text(encoding="utf-8"))
    record.unlink()
    return [os.path.relpath(entry, project).replace(os.sep, "/") for entry in said]


# ---- task 50: what installing the project puts on the path ---------------------------------------------------------


def test_a_workspaces_members_by_their_backends_layouts() -> None:
    found = _roots.roots(FIXTURES / "workspace")
    assert paths(list(found.shared)) == [
        "libs/flitsrc/src", "libs/hatchflat", "libs/hatchpk/code", "libs/hatchsrc/src", "libs/pdmsrc/src",
        "libs/poetryfrom/source", "libs/stfind/python", "libs/stsrc/src", "libs/uvflat", "libs/uvlib/lib",
        "libs/uvsrc/src", "apps/one/src", "apps/two/src",
    ]
    reasons = {root.path: root.reason for root in found.shared}
    assert reasons["libs/uvsrc/src"] == "`libs/uvsrc/pyproject.toml`'s build backend, uv_build, installs `module-root` 'src' (its default)"
    assert "libs/skipped" not in " ".join(reasons), "a member `exclude` names is none"


def test_the_installed_roots_are_what_uv_sync_puts_on_the_path(uv: str, copy: pathlib.Path) -> None:
    project = copy / "workspace"
    env = {**os.environ, "UV_PROJECT_ENVIRONMENT": str(project / ".venv")}
    synced = subprocess.run([uv, "sync", "--all-packages", "--python", sys.executable, "--quiet"], cwd=project, env=env,
                            capture_output=True, text=True)
    assert synced.returncode == 0, synced.stderr
    python = str(project / ".venv" / "bin" / "python")
    said = subprocess.run([python, "-I", "-c", "import sys, json; print(json.dumps(sys.path))"], capture_output=True, text=True, check=True)
    on_path = sorted(os.path.relpath(p, project).replace(os.sep, "/") for p in json.loads(said.stdout)
                     if p.startswith(str(project)) and ".venv" not in p)
    assert on_path == sorted(paths(list(_roots.roots(project).shared)))
    # And no finder of the editable installs' own, which would hold folders the path does not show.
    finders = subprocess.run([python, "-I", "-c", "import sys; print([type(f).__name__ for f in sys.meta_path if not isinstance(f, type)])"],
                             capture_output=True, text=True, check=True)
    assert finders.stdout.strip() == "[]"


def test_a_member_with_no_manifest_is_refused_as_uv_refuses_it(tmp_path: pathlib.Path) -> None:
    (tmp_path / "pyproject.toml").write_text('[tool.uv.workspace]\nmembers = ["libs/*"]\n', encoding="utf-8")
    (tmp_path / "libs" / "notes").mkdir(parents=True)
    with pytest.raises(_roots.RootsNotRead, match="the workspace member `libs/notes` holds no `pyproject.toml`"):
        _roots.roots(tmp_path)


def test_a_folder_nothing_installs_is_its_own_root() -> None:
    found = _roots.roots(FIXTURES / "pytest-ini")
    assert [(r.path, r.reason) for r in found.shared] == [
        (".", "the project folder: nothing installs the project, so it runs from here (`python -m`)")]


def test_a_backend_whose_layout_is_not_read_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    (tmp_path / "pyproject.toml").write_text('[build-system]\nrequires = ["x"]\nbuild-backend = "mybuild.api"\n', encoding="utf-8")
    with pytest.raises(_roots.RootsNotRead, match="builds with mybuild.api, whose layout eess-py does not read"):
        _roots.roots(tmp_path)


def test_script_folders_are_given(tmp_path: pathlib.Path) -> None:
    (tmp_path / "scripts").mkdir()
    found = _roots.roots(tmp_path, script_dirs=["scripts"])
    assert paths(list(found.shared)) == [".", "scripts"]
    assert found.shared[1].reason == "given: a folder scripts are run from (`script_dirs`)"
    with pytest.raises(_roots.RootsNotRead, match="names 'nope', which is no folder"):
        _roots.roots(tmp_path, script_dirs=["nope"])


# ---- task 51: what pytest puts on the path, run by run -------------------------------------------------------------


@pytest.mark.parametrize("name", ["pytest-ini", "setup-cfg", "tox-ini", "pyproject-ini", "pytest-toml"])
def test_a_runs_roots_are_what_pytest_puts_on_the_path(name: str, copy: pathlib.Path) -> None:
    project = copy / name
    (run,) = _roots.roots(project).runs
    assert sorted(gained(project, sys.executable, project)) == sorted(paths(list(run.roots)))


def test_each_members_tests_are_a_run_of_their_own(uv: str, copy: pathlib.Path) -> None:
    project = copy / "workspace"
    env = {**os.environ, "UV_PROJECT_ENVIRONMENT": str(project / ".venv")}
    subprocess.run([uv, "sync", "--all-packages", "--python", sys.executable, "--quiet"], cwd=project, env=env, check=True)
    subprocess.run([uv, "pip", "install", "--quiet", "--python", str(project / ".venv" / "bin" / "python"), "pytest"], check=True)
    found = _roots.roots(project)
    assert [run.folder for run in found.runs] == [".", "apps/one", "apps/two"]
    assert found.runs[0].roots == (), "the project folder's run holds what no member does, and adds nothing here"
    for run in found.runs[1:]:
        assert sorted(gained(project / run.folder, str(project / ".venv" / "bin" / "python"), project)) == sorted(paths(list(run.roots)))
    # Each run's request: what is installed, and its own tests; never the other member's `conftest.py`.
    one = paths(found.of(found.runs[1]))
    assert "apps/one/tests" in one and "apps/two/tests" not in one
    assert "apps/two/tests" in paths(found.together())


def test_the_reasons_of_a_run(copy: pathlib.Path) -> None:
    (run,) = _roots.roots(copy / "pytest-ini").runs
    assert [(r.path, r.reason) for r in run.roots] == [
        ("lib", "pytest's `pythonpath` in `pytest.ini`"),
        (".", "pytest's prepend rule, run from `.`: the first folder up from `conftest.py` without `__init__.py`"),
        ("checks", "pytest's prepend rule, run from `.`: the first folder up from `checks/test_a.py` without `__init__.py`"),
    ]
    (importlib,) = _roots.roots(copy / "tox-ini").runs
    assert importlib.mode == "importlib" and paths(list(importlib.roots)) == ["lib"]
