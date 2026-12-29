"""The roots (plan 0686, tasks 50 and 51; ADR-026 clause 2), against their oracles: the folders a real
`uv sync` puts on the synced interpreter's `sys.path` through its editable installs, the folders pytest
itself puts there while it collects (`roots_recorder.py`), in its prepend and importlib modes, one run
at a time, and, where a wrong root would pass a forbidden import, the engine. Needs `uv` on the path,
and the network or uv's cache for the build backends; the engine's tests need `eess_binding`."""

from __future__ import annotations

import json
import os
import pathlib
import shutil
import subprocess
import sys
from collections.abc import Iterator
from typing import Any

import pytest

from eess_py import _environment, _roots

FIXTURES = pathlib.Path(__file__).resolve().parent / "fixtures" / "roots"
HERE = pathlib.Path(__file__).resolve().parent


@pytest.fixture(scope="module")
def uv() -> str:
    found = shutil.which("uv")
    assert found, "the roots' oracle is a real `uv sync`: put uv on the path"
    return found


@pytest.fixture
def copy(tmp_path: pathlib.Path) -> pathlib.Path:
    """The fixtures, copied where no configuration of the repository's is above them (one there is
    refused, as pytest would read it)."""
    shutil.copytree(FIXTURES, tmp_path / "roots")
    return tmp_path / "roots"


def sync(uv: str, project: pathlib.Path, *extra: str) -> str:
    """`uv sync` of `project` into its own `.venv`; that venv's interpreter, with pytest beside it."""
    env = {**os.environ, "UV_PROJECT_ENVIRONMENT": str(project / ".venv")}
    synced = subprocess.run([uv, "sync", *extra, "--python", sys.executable, "--quiet"], cwd=project, env=env,
                            capture_output=True, text=True)
    assert synced.returncode == 0, synced.stderr
    python = str(project / ".venv" / "bin" / "python")
    subprocess.run([uv, "pip", "install", "--quiet", "--python", python, "pytest"], check=True)
    return python


@pytest.fixture(scope="module")
def workspace(uv: str, tmp_path_factory: pytest.TempPathFactory) -> Iterator[tuple[pathlib.Path, str]]:
    """The workspace fixture, copied and synced once for the tests that read it."""
    project = tmp_path_factory.mktemp("synced") / "workspace"
    shutil.copytree(FIXTURES / "workspace", project)
    yield project, sync(uv, project, "--all-packages")


def paths(roots: list[_roots.Root] | tuple[_roots.Root, ...]) -> list[str]:
    return [root.path for root in roots]


def on_path(python: str, project: pathlib.Path) -> list[str]:
    said = subprocess.run([python, "-I", "-c", "import sys, json; print(json.dumps(sys.path))"], capture_output=True, text=True, check=True)
    return sorted(os.path.relpath(p, project).replace(os.sep, "/") for p in json.loads(said.stdout)
                  if p.startswith(str(project)) and ".venv" not in p)


def gained(folder: pathlib.Path, python: str, project: pathlib.Path) -> list[str]:
    """What pytest put on the path collecting from `folder`, relative to `project`, sorted."""
    record = folder / ".roots.json"
    env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
    env.pop("PYTEST_ADDOPTS", None)
    env.pop("PYTHONPATH", None)
    ran = subprocess.run([python, str(HERE / "roots_recorder.py"), str(record), "--collect-only", "-q", "-p", "no:cacheprovider"],
                         cwd=folder, env=env, capture_output=True, text=True)
    assert record.is_file(), ran.stdout + ran.stderr
    said: list[str] = json.loads(record.read_text(encoding="utf-8"))
    record.unlink()
    return sorted(os.path.relpath(entry, project).replace(os.sep, "/") for entry in said)


def judged(project: pathlib.Path, plan: dict[str, Any], roots: list[_roots.Root], python: str = sys.executable) -> dict[str, Any]:
    """A rule judged by the installed engine, with the environment of `python`."""
    import eess_binding

    request = {"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(project), "plan": plan,
               "environment": _environment.for_rule(plan, python), "roots": [r.request() for r in roots]}
    answer = eess_binding.parse(eess_binding.judge(json.dumps(request)))
    assert "stdout" in answer, answer
    receipt: dict[str, Any] = json.loads(answer["stdout"])
    return receipt


def not_import(inside: str, forbidden: str) -> dict[str, Any]:
    """`modules(project(".")).that().reside_in(inside).should().not_import(files(forbidden))`."""
    return {"chain": [
        {"name": "modules", "args": [{"chain": [{"name": "project", "args": [{"root": "."}]}]}]},
        {"name": "that", "args": []}, {"name": "resideIn", "args": [inside]},
        {"name": "should", "args": []}, {"name": "notImport", "args": [{"chain": [{"name": "files", "args": [forbidden]}]}]},
    ]}


# ---- task 50: what installing the project puts on the path ---------------------------------------------------------


def test_a_workspaces_members_by_their_backends_layouts(copy: pathlib.Path) -> None:
    found = _roots.roots(copy / "workspace", runs="members")
    assert sorted(paths(found.shared)) == [
        "apps/one/src", "apps/two/src", "libs/flitsrc/src", "libs/hatchdev", "libs/hatchflat", "libs/hatchpk/code",
        "libs/hatchsources/lib", "libs/hatchsrc/src", "libs/pdmsrc/src", "libs/poetryfrom/source", "libs/stcfg/lib",
        "libs/stfind/python", "libs/stsrc/src", "libs/uvflat", "libs/uvlib/lib", "libs/uvsrc/src", "vendor/vendored/src",
    ]
    reasons = {root.path: root.reason for root in found.shared}
    assert reasons["libs/uvsrc/src"] == "`libs/uvsrc/pyproject.toml`'s build backend, uv_build, installs `module-root` 'src' (its default)"
    assert reasons["libs/hatchdev"] == "`libs/hatchdev/pyproject.toml`'s build backend, hatchling, names `dev-mode-dirs`"
    assert reasons["libs/stcfg/lib"].endswith("(`setup.cfg`'s `[options]`)")
    assert not any(p.startswith(("libs/skipped", "libs/stmap")) for p in reasons), "excluded; a finder, no folder"


def test_the_installed_roots_are_what_uv_sync_puts_on_the_path(workspace: tuple[pathlib.Path, str]) -> None:
    project, python = workspace
    assert on_path(python, project) == sorted(paths(_roots.roots(project, runs="members").shared))
    # The one finder of the editable installs is setuptools' for the mapped `package-dir`, which no folder stands for.
    finders = subprocess.run([python, "-I", "-c", "import sys; print([f.__module__ + '.' + f.__qualname__ for f in sys.meta_path "
                              "if isinstance(f, type) and f.__module__ not in ('_frozen_importlib', '_frozen_importlib_external')])"],
                             capture_output=True, text=True, check=True)
    assert finders.stdout.strip() == "['__editable___stmap_0_1_0_finder._EditableFinder']"


def test_a_mapped_package_dir_derives_no_root_so_the_finders_decline_speaks(uv: str, copy: pathlib.Path) -> None:
    # The review's pE2: `import bar` reads `lib`, by setuptools' finder; a folder `bar` beside it holds notes.
    project = copy / "setuptools-map"
    python = sync(uv, project)
    found = _roots.roots(project)
    assert found.together() == [] and on_path(python, project) == []
    said = judged(project, not_import("use.py", "lib/**"), found.together(), python)
    assert said["findings"], "a forbidden import read as green: the project folder must not stand for the finder"
    assert "_EditableFinder" in said["findings"][0]["message"], said


def test_a_flat_setuptools_layout_says_the_folder_stands_in_for_a_finder(tmp_path: pathlib.Path) -> None:
    (tmp_path / "pyproject.toml").write_text('[build-system]\nrequires = ["setuptools"]\nbuild-backend = "setuptools.build_meta"\n', encoding="utf-8")
    (root,) = _roots.roots(tmp_path).shared
    assert root.path == "." and root.reason.endswith("the project folder stands in for the finder")


def test_a_folder_nothing_installs_is_its_own_root(copy: pathlib.Path) -> None:
    found = _roots.roots(copy / "pytest-ini")
    assert [(r.path, r.reason) for r in found.shared] == [
        (".", "the project folder: nothing installs the project, so it runs from here (`python -m`)")]


def test_what_cannot_be_read_as_a_layout_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    cases = {
        "mybuild": ('[build-system]\nrequires = ["x"]\nbuild-backend = "mybuild.api"\n', "builds with mybuild.api, whose layout"),
        "setup-py": ('[build-system]\nrequires = ["setuptools"]\nbuild-backend = "setuptools.build_meta"\n', "may state the layout in code"),
        "only-include": ('[build-system]\nrequires = ["hatchling"]\nbuild-backend = "hatchling.build"\n\n[tool.hatch.build.targets.wheel]\n'
                         'only-include = ["lib/x"]\n', "without .sources."),
        "sources": ('[build-system]\nrequires = ["hatchling"]\nbuild-backend = "hatchling.build"\n\n[tool.hatch.build.targets.wheel.sources]\n'
                    '"lib" = "pkg"\n', "renames folders"),
    }
    for name, (manifest, said) in cases.items():
        (tmp_path / name).mkdir()
        (tmp_path / name / "pyproject.toml").write_text(manifest, encoding="utf-8")
        if name == "setup-py":
            (tmp_path / name / "setup.py").write_text("from setuptools import setup\nsetup(package_dir={'': 'code'})\n", encoding="utf-8")
        with pytest.raises(_roots.RootsNotRead, match=said):
            _roots.roots(tmp_path / name)


def test_script_folders_are_given(tmp_path: pathlib.Path) -> None:
    (tmp_path / "scripts").mkdir()
    found = _roots.roots(tmp_path, script_dirs=["scripts"])
    assert paths(found.shared) == [".", "scripts"]
    assert found.shared[1].reason == "named in `script_dirs`: a folder scripts are run from"
    with pytest.raises(_roots.RootsNotRead, match="names 'nope', which is no folder"):
        _roots.roots(tmp_path, script_dirs=["nope"])


# ---- a file that does not read, or a shape uv refuses: by name (the review's F4) -----------------------------------


def test_a_file_that_does_not_read_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    cases: dict[str, tuple[str, bytes, str]] = {
        "m1": ("pytest.ini", b"[pytest\npythonpath = lib\n", "pytest.ini does not read"),
        "m2": ("pytest.ini", b"[pytest]\npythonpath = \xff\n", "pytest.ini does not read"),
        "m3": ("pytest.toml", b"[pytest\n", "pytest.toml does not read"),
        "m4": ("pyproject.toml", b'[project]\nname = "\xff"\n', "pyproject.toml does not read"),
        "m5": ("pyproject.toml", b'[tool.uv]\nworkspace = "apps/*"\n', "is not a table"),
        "m6": ("pyproject.toml", b'[tool.uv.workspace]\nmembers = "apps/*"\n', "members. is not a list of globs"),
    }
    for name, (file, text, said) in cases.items():
        (tmp_path / name / "tests").mkdir(parents=True)
        (tmp_path / name / "tests" / "test_x.py").write_text("", encoding="utf-8")
        (tmp_path / name / file).write_bytes(text)
        with pytest.raises(_roots.RootsNotRead, match=said):
            _roots.roots(tmp_path / name)
    # m7: one that cannot be opened, where a `setup.cfg` beside it would do.
    (tmp_path / "m7").mkdir()
    (tmp_path / "m7" / "pytest.ini").write_text("[pytest]\npythonpath = lib\n", encoding="utf-8")
    (tmp_path / "m7" / "setup.cfg").write_text("[tool:pytest]\n", encoding="utf-8")
    (tmp_path / "m7" / "pytest.ini").chmod(0)
    try:
        with pytest.raises(_roots.RootsNotRead, match="pytest.ini does not read"):
            _roots.roots(tmp_path / "m7")
    finally:
        (tmp_path / "m7" / "pytest.ini").chmod(0o644)


def test_a_member_with_no_manifest_is_refused_as_uv_refuses_it(tmp_path: pathlib.Path) -> None:
    (tmp_path / "pyproject.toml").write_text('[tool.uv.workspace]\nmembers = ["libs/*"]\n', encoding="utf-8")
    (tmp_path / "libs" / "notes").mkdir(parents=True)
    with pytest.raises(_roots.RootsNotRead, match="the workspace member `libs/notes` holds no `pyproject.toml`"):
        _roots.roots(tmp_path)


def test_a_configuration_of_pytest_above_the_project_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    # The review's pB: pytest, run in the project, reads the folder above's.
    (tmp_path / "pytest.ini").write_text("[pytest]\npythonpath = shared\naddopts = --import-mode=importlib\n", encoding="utf-8")
    (tmp_path / "proj" / "tests").mkdir(parents=True)
    (tmp_path / "proj" / "tests" / "test_x.py").write_text("", encoding="utf-8")
    with pytest.raises(_roots.RootsNotRead, match="above the project folder"):
        _roots.roots(tmp_path / "proj")


# ---- task 51: what pytest puts on the path, run by run -------------------------------------------------------------


@pytest.mark.parametrize("name", ["pytest-ini", "setup-cfg", "tox-ini", "pyproject-ini", "pytest-toml"])
def test_a_runs_roots_are_what_pytest_puts_on_the_path(name: str, copy: pathlib.Path) -> None:
    # `pytest-ini` holds a test file outside its `testpaths`, and `pyproject-ini` a folder its `addopts` ignore.
    project = copy / name
    (run,) = _roots.roots(project).runs
    assert gained(project, sys.executable, project) == sorted(paths(run.roots))


def test_testpaths_are_globbed_from_the_rootdir_and_fall_back_when_they_match_nothing(tmp_path: pathlib.Path) -> None:
    (tmp_path / "pytest.ini").write_text("[pytest]\ntestpaths = nothing/*\n", encoding="utf-8")
    (tmp_path / "suite").mkdir()
    (tmp_path / "suite" / "test_x.py").write_text("", encoding="utf-8")
    (run,) = _roots.roots(tmp_path).runs
    assert paths(run.roots) == ["suite"]
    assert gained(tmp_path, sys.executable, tmp_path) == ["suite"]


def test_the_reasons_of_a_run(copy: pathlib.Path) -> None:
    (run,) = _roots.roots(copy / "pytest-ini").runs
    assert [(r.path, r.reason) for r in run.roots] == [
        ("lib", "pytest's `pythonpath` in `pytest.ini`"),
        (".", "pytest's prepend rule, run from `.`, for `conftest.py`: the first folder up from it without `__init__.py`"),
        ("checks", "pytest's prepend rule, run from `.`, for `checks/test_a.py`: the first folder up from it without `__init__.py`"),
    ]
    (importlib,) = _roots.roots(copy / "tox-ini").runs
    assert importlib.mode == "importlib" and paths(importlib.roots) == ["lib"]


# ---- how a workspace's tests run: the caller's to say, the files' evidence as advice (the review's B1) -----------


def test_a_workspace_of_members_needs_its_runs_said_and_the_refusal_gives_the_files_advice(workspace: tuple[pathlib.Path, str]) -> None:
    project, python = workspace
    with pytest.raises(_roots.RootsNotRead) as refused:
        _roots.roots(project)
    said = str(refused.value)
    assert 'pass `runs="members"`' in said and 'or `runs="together"`' in said
    assert ("What the files suggest: `apps/one/tests/test_shared.py` and `apps/two/tests/test_shared.py` both import as "
            "`test_shared`, so pytest cannot run them together") in said and said.endswith('`runs="members"`')
    found = _roots.roots(project, runs="members")
    assert [run.folder for run in found.runs] == [".", "apps/one", "apps/two"]
    assert all('the caller said each member\'s tests run on their own (`runs="members"`)' in run.reason for run in found.runs)
    for run in found.runs[1:]:
        assert gained(project / run.folder, python, project) == sorted(paths(run.roots))
    # `apps/two` has no configuration of its own: pytest reads the root's `pytest.ini`, past `apps/two/pyproject.toml`.
    assert "shared" in paths(found.runs[2].roots)
    one = paths(found.of(found.runs[1]))
    assert "apps/one/tests" in one and "apps/two/tests" not in one
    # And together is refused where pytest cannot run so: the files prove it.
    with pytest.raises(_roots.RootsNotRead, match="pytest cannot run them together"):
        _roots.roots(project, runs="together")


def test_the_roots_testpaths_are_advice_for_together(copy: pathlib.Path) -> None:
    project = copy / "together"
    with pytest.raises(_roots.RootsNotRead, match="the root's `testpaths` reach into members .apps/a/tests, apps/b/tests.: `runs=\"together\"`"):
        _roots.roots(project)
    (run,) = _roots.roots(project, runs="together").runs
    assert run.folder == "." and paths(run.roots) == ["apps/a/tests", "apps/b/tests"]
    assert gained(project, sys.executable, project) == ["apps/a/tests", "apps/b/tests"]
    # From a member's folder, which is not the rootdir, pytest takes no `testpaths`: it walks the member.
    members = _roots.roots(project, runs="members")
    (a,) = [r for r in members.runs if r.folder == "apps/a"]
    assert sorted(paths(a.roots)) == gained(project / "apps" / "a", sys.executable, project) == ["apps/a/elsewhere", "apps/a/tests"]
    assert "the root's `testpaths` would collect apps/a/tests, apps/b/tests together" in a.reason


def test_a_workspace_whose_files_suggest_nothing_is_refused_until_the_caller_says(copy: pathlib.Path) -> None:
    # The review's pD. Split by member, `apps/b`'s `import zz_common` is `apps/b`'s own; one run of pytest at the
    # root gives it `apps/a`'s, which the rule forbids. Which is meant, only the caller knows.
    project = copy / "undecided"
    with pytest.raises(_roots.RootsNotRead, match="What the files suggest: they suggest neither"):
        _roots.roots(project)
    with pytest.raises(_roots.RootsNotRead, match="`runs` is 'both', which is neither"):
        _roots.roots(project, runs="both")  # type: ignore[arg-type]
    said = judged(project, not_import("apps/b/**", "apps/a/**"), _roots.roots(project, runs="together").together())
    assert said["findings"], "one run at the root: what `import zz_common` imports depends on the order, which is red"


def test_members_configured_to_run_together_are_never_split_by_a_guess(copy: pathlib.Path) -> None:
    # The re-check's pG: the root's `testpaths` collect `apps/a` and `apps/b` together, where `apps/b`'s
    # `import zz_common` is `apps/a`'s; `apps/c/tests/test_a.py` has `apps/a`'s name. The first fix split them by
    # that name, and the forbidden import was green. The refusal gives both pieces of evidence; nothing is inferred.
    project = copy / "configured"
    with pytest.raises(_roots.RootsNotRead) as refused:
        _roots.roots(project)
    assert '`runs="members"`; the root\'s `testpaths` reach into members' in str(refused.value)
    together = _roots.roots(project, runs="together")
    assert paths(together.together()) == ["apps/a/src", "apps/b/src", "apps/c/src", "apps/a/tests", "apps/b/tests"]
    assert gained(project, sys.executable, project) == ["apps/a/tests", "apps/b/tests"]
    said = judged(project, not_import("apps/b/**", "apps/a/**"), together.together())
    assert said["findings"], "as the project's configuration runs them, `apps/b` imports `apps/a`'s helper: red"
    # Said to run apart, the split is the caller's statement, and every run's reason says so beside the evidence.
    apart = _roots.roots(project, runs="members")
    assert all("the caller said" in run.reason and "would collect apps/a/tests, apps/b/tests together" in run.reason for run in apart.runs)


def test_a_rules_request_carries_for_each_run_what_pytest_and_uv_put_on_the_path(workspace: tuple[pathlib.Path, str]) -> None:
    # Task 97: the roots every run shares and each run's own, as a rule's request carries them, are what the synced
    # interpreter has on its path and what pytest itself puts there collecting from the run's folder.
    from eess_py import modules, project, stdlib

    folder, python = workspace
    request = modules(project(str(folder), runs="members")).should().not_import(stdlib()).request()

    def of_the_project(path: str) -> str:
        """A path the request writes from the working directory (bug 0787), from the project's folder."""
        return os.path.relpath(path, folder).replace(os.sep, "/")

    shared = {of_the_project(root["path"]) for root in request["roots"]}
    assert shared == set(on_path(python, folder))
    for run in request["runs"]:
        own = {of_the_project(root["path"]) for root in run["roots"]}
        assert not own & shared, run
        if of_the_project(run["folder"]) != ".":
            assert sorted(own) == sorted(set(gained(folder / run["folder"], python, folder)) - shared), run
    assert request["declared"] == {"runs": "members"}


def test_a_member_nested_in_another_is_collected_by_both_runs_and_judged_in_both(tmp_path: pathlib.Path) -> None:
    # The enforcement review's B1. pytest run from `apps/a` collects the nested member's tests too, and puts their
    # folder on the path beside `apps/a/tests` (pytest's own `sys.path`, recorded, is the oracle): the plugin's
    # `from helpers_x import Y` may be the host's helper there, so the rule is red, where its own run alone was green.
    from eess_py import ArchRuleError, files, modules, project

    folder = tmp_path / "nested"
    texts = {
        "pyproject.toml": '[project]\nname = "nested"\nversion = "0"\n[tool.uv]\npackage = false\n'
                          '[tool.uv.workspace]\nmembers = ["apps/*", "apps/a/zplugins/*"]\n',
        "apps/a/pyproject.toml": '[project]\nname = "a"\nversion = "0"\n[build-system]\nrequires = ["uv_build"]\nbuild-backend = "uv_build"\n',
        "apps/a/src/a/__init__.py": "",
        "apps/a/tests/helpers_x.py": "Y = 'a'\n",
        "apps/a/tests/test_a.py": "from helpers_x import Y\n\n\ndef test_a() -> None:\n    assert Y\n",
        "apps/a/zplugins/p/pyproject.toml": '[project]\nname = "p"\nversion = "0"\n[build-system]\nrequires = ["uv_build"]\nbuild-backend = "uv_build"\n',
        "apps/a/zplugins/p/src/p/__init__.py": "",
        "apps/a/zplugins/p/tests/helpers_x.py": "Y = 'p'\n",
        "apps/a/zplugins/p/tests/test_p.py": "from helpers_x import Y\n\n\ndef test_p() -> None:\n    assert Y\n",
    }
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    derived = _roots.roots(folder, runs="members")
    (outer,) = [run for run in derived.runs if run.folder == "apps/a"]
    assert gained(folder / "apps" / "a", sys.executable, folder) == sorted(paths(outer.roots)) == [
        "apps/a/tests", "apps/a/zplugins/p/tests"]
    rule = (modules(project(str(folder), runs="members")).that().reside_in("apps/a/zplugins/**")
            .should().not_import(files("apps/a/tests/**")))
    with pytest.raises(ArchRuleError, match="apps/a/tests/helpers_x.py"):
        rule.check()
    assert rule.violations().examined == 3


def test_what_only_the_outer_run_selects_in_a_nested_member_is_examined(tmp_path: pathlib.Path) -> None:
    # Bug 0960. `marks_x` lies in `apps/a`'s tests alone, so the plugin's `@mark` is `functools.cache` in the run of
    # `apps/a`, which collects the plugin's tests too, and no decorator that its own run finds. The function was judged,
    # and not counted: a rule that holds was red for examining nothing, and `.expect_empty()` was green. What its own run cannot
    # find is a cause of each rule beside that (bug 0969).
    from eess_py import functions, project

    folder = tmp_path / "nested"
    texts = {
        "pyproject.toml": '[project]\nname = "nested"\nversion = "0"\n[tool.uv]\npackage = false\n'
                          '[tool.uv.workspace]\nmembers = ["apps/a", "apps/a/plugins/*"]\n',
        "apps/a/pyproject.toml": '[project]\nname = "a"\nversion = "0"\n[tool.pytest.ini_options]\n',
        "apps/a/tests/marks_x.py": "from functools import cache as mark\n",
        "apps/a/tests/test_a.py": "from marks_x import mark\n\n\ndef test_a() -> None:\n    assert mark\n",
        "apps/a/plugins/p/pyproject.toml": '[project]\nname = "p"\nversion = "0"\n[tool.pytest.ini_options]\n',
        "apps/a/plugins/p/tests/test_p.py": "from marks_x import mark\n\n\n@mark\ndef of_p(x: int) -> None: ...\n",
    }
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    p = project(str(folder), runs="members")
    cached = functions(p).that().have_decorator("functools.cache").should()

    rules = {"holds": cached.have_type_hints(), "fails": cached.not_have_type_hints(),
             "expects none": cached.have_type_hints().expect_empty(), "of both members": functions(p).should().have_type_hints()}
    said = {name: rule.violations() for name, rule in rules.items()}
    told = {name: ([finding.element if finding.file else "the rule" for finding in of], of.examined) for name, of in said.items()}
    # Of both members, `of_p` is counted once, though two runs select it.
    assert told == {"holds": (["of_p"], 1), "fails": (["of_p", "of_p"], 1), "expects none": (["of_p", "the rule"], 1), "of both members": ([], 2)}
    causes = {name: [finding.message for finding in of if "is not known" in finding.message] for name, of in said.items()}
    assert [len(of) for of in causes.values()] == [1, 1, 1, 0], causes
    assert all("only another run of pytest finds `marks_x`" in cause for of in causes.values() for cause in of), causes


def test_a_derivation_lists_each_folder_once(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # Bug 0797: members named one by one, a glob over the same folder, and a member nested in another that two runs
    # collect. pathlib's glob lists a literal member's folder once for each member, and each run's walk lists what it
    # collects: the derivation lists each folder once, through the listings it records.
    folder = tmp_path / "listed"
    member = '[project]\nname = "{0}"\nversion = "0"\n[build-system]\nrequires = ["uv_build"]\nbuild-backend = "uv_build"\n'
    texts = {
        "pyproject.toml": '[project]\nname = "listed"\nversion = "0"\n[tool.uv]\npackage = false\n'
                          '[tool.uv.workspace]\nmembers = ["apps/a", "apps/b", "apps/*", "apps/a/plugins/*"]\n',
        "apps/a/pyproject.toml": member.format("a"),
        "apps/a/src/a/__init__.py": "",
        "apps/a/tests/test_a.py": "def test_a() -> None:\n    pass\n",
        "apps/a/plugins/p/pyproject.toml": member.format("p"),
        "apps/a/plugins/p/src/p/__init__.py": "",
        "apps/a/plugins/p/tests/test_p.py": "def test_p() -> None:\n    pass\n",
        "apps/b/pyproject.toml": member.format("b"),
        "apps/b/src/b/__init__.py": "",
        "apps/b/tests/test_b.py": "def test_b() -> None:\n    pass\n",
    }
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    listed: dict[str, int] = {}
    # Counted where every listing goes, `Path.iterdir` and `glob` included: `os.listdir` and `os.scandir`.
    scandir, listdir = os.scandir, os.listdir

    def counted_scandir(path: Any = ".") -> Any:
        listed[os.fspath(path)] = listed.get(os.fspath(path), 0) + 1
        return scandir(path)

    def counted_listdir(path: Any = ".") -> list[str]:
        listed[os.fspath(path)] = listed.get(os.fspath(path), 0) + 1
        return listdir(path)

    monkeypatch.setattr(os, "scandir", counted_scandir)
    monkeypatch.setattr(os, "listdir", counted_listdir)
    with _roots.recording(_roots.Read()):
        derived = _roots.roots(folder, runs="members")
    monkeypatch.undo()
    assert sorted(run.folder for run in derived.runs) == [".", "apps/a", "apps/a/plugins/p", "apps/b"]
    assert listed and {name: count for name, count in listed.items() if count > 1} == {}


@pytest.mark.skipif(not hasattr(os, "geteuid") or os.geteuid() == 0, reason="a folder no one may list, as a user other than root")
def test_a_member_glob_through_a_folder_that_does_not_list_is_refused_by_name(tmp_path: pathlib.Path) -> None:
    # The enforcement review of #399: `Path.glob` passed such a folder over, and the members under it with it; the
    # part-by-part glob raised a bare `PermissionError`. It is refused by name.
    folder = tmp_path / "locked-ws"
    (folder / "locked" / "m").mkdir(parents=True)
    (folder / "pyproject.toml").write_text(
        '[project]\nname = "ws"\nversion = "0"\n[tool.uv]\npackage = false\n[tool.uv.workspace]\nmembers = ["locked/*"]\n',
        encoding="utf-8",
    )
    (folder / "locked").chmod(0)
    try:
        with pytest.raises(_roots.RootsNotRead, match=r"`locked/\*` reaches .*locked, which does not list"):
            _roots.roots(folder, runs="members")
    finally:
        (folder / "locked").chmod(0o755)
