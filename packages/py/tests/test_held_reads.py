"""A project's held read is handed out only while it holds (plan 0795, piece 4; bug 0796): a change on the
disk between two checks of one `Project` is read again, so `.check()` on the held handle answers as a fresh
`Project` does. Each case judges a rule, settles, changes the disk, and judges again on the held handle and on a
fresh one: the two agree, and the change alters the answer, so the case could have gone red.

A path that changed less than two seconds before the read began is not told by its stamp (the kernel's racily-clean
rule): it is read again and compared, and what the host derived of one is derived again. So each case settles before its
first check: the held read is kept, and the change is told by the stamps alone."""

from __future__ import annotations

import errno
import faulthandler
import json
import multiprocessing
import os
import pathlib
import site
import subprocess
import sys
import threading
import time
import warnings
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess_py import ArchRuleError, Project, Refused, _environment, _roots, files, modules, project

#: How long a stamp must be settled before a read of it is kept (the kernel's `RACY`), and a little more.
SETTLE = 2.2


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def write(root: pathlib.Path, files_: dict[str, str]) -> None:
    for name, text in files_.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text, encoding="utf-8")


def verdict(p: Project) -> str:
    """What `.check()` says of the rule that `app`'s modules import nothing of `lib`'s, on the project `p`."""
    rule = modules(p).that().reside_in("app/**").should().not_import(files("lib/**")).rule(id="app/no-lib")
    try:
        rule.check()
    except ArchRuleError as failed:
        return "\n".join(sorted(f"{f.file}:{f.line} {f.message}" for f in failed.violations))
    return "green"


def held_after(root: pathlib.Path, change: Callable[[], None], settle: bool = True) -> tuple[str, str, str]:
    """The verdict before `change`, then after it on the held `Project` and on a fresh one."""
    held = project()
    time.sleep(SETTLE)
    before = verdict(held)
    change()
    if settle:
        time.sleep(SETTLE)
    return before, verdict(held), verdict(project())


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """`app` imports from `lib`, a namespace package; `lib/linked` is a link to a folder."""
    write(
        tmp_path,
        {
            "app/a.py": "X = 1\n",
            "app/b.py": "import lib.y\n",
            "app/c.py": "import lib.z\n",
            "app/d.py": "import lib.linked.m\n",
            "lib/x.py": "",
            "lib/y.py": "",
            "one/m.py": "",
            "two/n.py": "",
        },
    )
    os.symlink(tmp_path / "one", tmp_path / "lib" / "linked")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def test_a_file_edited_between_two_checks_is_read_again(app: pathlib.Path) -> None:
    before, held, fresh = held_after(app, lambda: write(app, {"app/a.py": "import lib.x\n"}))
    assert held == fresh and fresh != before and "app/a.py" in fresh


def test_a_file_made_at_a_path_the_resolver_probed_is_found(app: pathlib.Path) -> None:
    before, held, fresh = held_after(app, lambda: write(app, {"lib/z.py": ""}))
    assert held == fresh and fresh != before


def test_a_file_removed_between_two_checks_is_gone(app: pathlib.Path) -> None:
    before, held, fresh = held_after(app, lambda: (app / "lib" / "y.py").unlink())
    assert held == fresh and fresh != before


def test_a_folder_renamed_between_two_checks_is_read_again(app: pathlib.Path) -> None:
    def rename() -> None:
        (app / "lib").rename(app / "vendor")

    before, held, fresh = held_after(app, rename)
    assert held == fresh and fresh != before


def test_a_link_retargeted_between_two_checks_is_followed_anew(app: pathlib.Path) -> None:
    def retarget() -> None:
        (app / "lib" / "linked").unlink()
        os.symlink(app / "two", app / "lib" / "linked")

    before, held, fresh = held_after(app, retarget)
    assert held == fresh and fresh != before


def test_a_project_written_just_now_is_read_once_for_all_its_checks(app: pathlib.Path) -> None:
    # Plan 1102: what a file held is compared where its stamp is too young to be trusted. Each check read the project again
    # until two seconds had passed (bug 1085).
    held = project()
    before = projects_read()
    first = verdict(held)
    assert verdict(held) == verdict(held) == first
    assert projects_read() - before == 1, "the project read once for its three checks"
    write(app, {"app/a.py": "import lib.x\n"})
    assert verdict(held) == verdict(project()) != first


def test_an_edit_within_two_seconds_of_the_read_is_never_answered_from_it(app: pathlib.Path) -> None:
    before, held, fresh = held_after(app, lambda: write(app, {"app/a.py": "import lib.x\n"}), settle=False)
    assert held == fresh and fresh != before


# ---- bug 0797: what the host derived the roots and the environment from ---------------------------------------------


def test_a_pth_file_removed_between_two_checks_is_read_again(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """A `.pth` file in the interpreter's site folder put a folder on the path; removed (as when an editable install is
    undone), the module it served is no longer importable: the held `Project` derives its environment again, as a fresh
    one does, where it answered from the environment it read before (the enforcement review of #396, its B2)."""
    site_folder = pathlib.Path(site.getsitepackages()[0])
    name = f"eessprobe{os.getpid()}"
    served = tmp_path / "served"
    write(served, {f"{name}.py": ""})
    project_folder = tmp_path / "project"
    write(project_folder, {"app/a.py": f"import {name}\n", "lib/x.py": ""})
    pth = site_folder / f"{name}.pth"
    pth.write_text(f"{served}\n", encoding="utf-8")
    try:
        monkeypatch.chdir(project_folder)
        before, held, fresh = held_after(project_folder, pth.unlink)
    finally:
        pth.unlink(missing_ok=True)
    assert before == "green" and fresh != before, (before, fresh)
    assert held == fresh


def test_a_members_module_root_changed_between_two_checks_is_read_again(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A workspace member's `[tool.uv.build-backend] module-root` moved from `src` to `lib`: its editable install now puts
    `lib` on the path, and the import of it names `lib`'s module. The held `Project` derives its roots again, as a fresh
    one does, where it answered from the roots it derived before (the enforcement review of #396, its B2)."""
    backend = '[build-system]\nrequires = ["uv_build"]\nbuild-backend = "uv_build"\n'
    write(
        tmp_path,
        {
            "pyproject.toml": '[project]\nname = "ws"\nversion = "0"\n[tool.uv.workspace]\nmembers = ["packages/*"]\n',
            "packages/alpha/pyproject.toml": f'[project]\nname = "alpha"\nversion = "0"\n{backend}',
            "packages/alpha/src/alpha/__init__.py": "import gamma\n",
            "packages/gamma/pyproject.toml": f'[project]\nname = "gamma"\nversion = "0"\n{backend}'
            '[tool.uv.build-backend]\nmodule-root = "src"\n',
            "packages/gamma/src/gamma/__init__.py": "",
            "packages/gamma/lib/gamma/__init__.py": "",
        },
    )
    monkeypatch.chdir(tmp_path)

    def judged(p: Project) -> str:
        rule = modules(p).that().reside_in("packages/alpha/**").should().not_import(files("packages/gamma/lib/**"))
        try:
            rule.rule(id="alpha/no-gamma-lib").check()
        except ArchRuleError as failed:
            return "\n".join(sorted(f"{f.file}:{f.line} {f.message}" for f in failed.violations))
        return "green"

    held = project(runs="members")
    time.sleep(SETTLE)
    before = judged(held)
    manifest = tmp_path / "packages/gamma/pyproject.toml"
    manifest.write_text(manifest.read_text(encoding="utf-8").replace('"src"', '"lib"'), encoding="utf-8")
    time.sleep(SETTLE)
    after, fresh = judged(held), judged(project(runs="members"))
    assert before == "green" and fresh != before, (before, fresh)
    assert after == fresh


def derivations(monkeypatch: pytest.MonkeyPatch) -> dict[str, int]:
    """How many times the roots and an environment are derived from here on, counted where `Project` derives them."""
    counted = {"roots": 0, "environment": 0}
    roots, read = _roots.roots, _environment.read

    def counted_roots(*args: Any, **kwargs: Any) -> _roots.Roots:
        counted["roots"] += 1
        return roots(*args, **kwargs)

    def counted_read(*args: Any, **kwargs: Any) -> _environment.Environment:
        counted["environment"] += 1
        return read(*args, **kwargs)

    monkeypatch.setattr(_roots, "roots", counted_roots)
    monkeypatch.setattr(_environment, "read", counted_read)
    return counted


def test_a_young_input_of_the_environment_derives_the_environment_again_and_not_the_roots(
    app: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # Bug 0831: just after an install the venv's `site-packages` is younger than the racily-clean window, so what the
    # environment was derived from cannot be told unchanged; the roots, derived from none of it, are kept.
    counted = derivations(monkeypatch)
    held = project()
    time.sleep(SETTLE)
    verdict(held)
    assert counted == {"roots": 1, "environment": 1}
    installed = pathlib.Path(site.getsitepackages()[0]) / f"eessinstalled{os.getpid()}.txt"
    try:
        installed.write_text("", encoding="utf-8")
        verdict(held)
    finally:
        installed.unlink(missing_ok=True)
    assert counted == {"roots": 1, "environment": 2}


def test_a_changed_input_of_the_roots_derives_the_roots_again_and_not_the_environment(
    app: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # Bug 0831: a pytest configuration made where the roots probed for one. The environment is read again for every
    # rule since bug 0832's narrowing, whatever changed.
    counted = derivations(monkeypatch)
    held = project()
    time.sleep(SETTLE)
    verdict(held)
    assert counted == {"roots": 1, "environment": 1}
    (app / "pytest.ini").write_text("[pytest]\n", encoding="utf-8")
    verdict(held)
    assert counted == {"roots": 2, "environment": 2}


# The reviews of #399: each change below was missed by a held `Project` whose derivations the engine stamped only after
# the host had read them, against a time and not against what the host saw (the architecture review's B1 and B2, the
# enforcement review's C1, C2 and I2). The host now sends the stamp it took of each input before it read it, and the
# engine compares them by the kernel's own rule (bug 0832).
SETUPTOOLS = '[build-system]\nrequires = ["setuptools"]\nbuild-backend = "setuptools.build_meta"\n[project]\nname = "p"\nversion = "0"\n'
TESTPATHS = '[tool.pytest.ini_options]\ntestpaths = ["tests"]\n'
WHERE_LIB = "[options.packages.find]\nwhere = lib\n"


def judged(p: Project, target: str = "lib/**") -> str:
    """What `.check()` says of the rule that `app`'s modules import nothing in `target`, on the project `p`."""
    rule = modules(p).that().reside_in("app/**").should().not_import(files(target)).rule(id="app/no-target")
    try:
        rule.check()
    except ArchRuleError as failed:
        return "\n".join(sorted(f"{f.file}:{f.line} {f.message}" for f in failed.violations))
    return "green"


def stale_after(change: Callable[[], None], target: str = "lib/**", root: str | None = None) -> tuple[str, str, str]:
    """The verdict on a held `Project` before `change`, then after it on the held one and on a fresh one."""
    held = project(root) if root is not None else project()
    time.sleep(SETTLE)
    before = judged(held, target)
    change()
    time.sleep(SETTLE)
    return before, judged(held, target), judged(project(root) if root is not None else project(), target)


def test_a_probed_file_removed_where_its_folder_is_not_listed_is_read_again(app: pathlib.Path) -> None:
    # The enforcement review's P1 (the architecture review's B1): `testpaths` keeps the project folder from being walked.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "setup.cfg": WHERE_LIB, "lib/m.py": "", "app/m_user.py": "import m\n",
                "tests/test_x.py": ""})
    before, held, fresh = stale_after(lambda: (app / "setup.cfg").unlink())
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_folder_made_where_none_was_is_read_again(app: pathlib.Path) -> None:
    # The enforcement review's P2, a false green: `src/` made in a flat setuptools project.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "m.py": "", "app/m_user.py": "import m\n", "tests/test_x.py": ""})
    before, held, fresh = stale_after(lambda: write(app, {"src/m.py": ""}), target="src/**")
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_configuration_that_is_a_link_retargeted_is_read_again(app: pathlib.Path) -> None:
    # The enforcement review's P9: `setup.cfg` a link, retargeted to another settled file.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "cfgs/a.cfg": WHERE_LIB, "cfgs/b.cfg": "[options]\n", "lib/m.py": "",
                "app/m_user.py": "import m\n", "tests/test_x.py": ""})
    os.symlink("cfgs/a.cfg", app / "setup.cfg")

    def retarget() -> None:
        (app / "setup.cfg").unlink()
        os.symlink("cfgs/b.cfg", app / "setup.cfg")

    before, held, fresh = stale_after(retarget)
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_cleared_handle_never_vouches_for_what_it_did_not_see(app: pathlib.Path) -> None:
    # The enforcement review's P7: a deletion asked of a handle that holds no record of the derivation (cleared, or its
    # record let go) is no "unchanged".
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "setup.cfg": WHERE_LIB, "lib/m.py": "", "app/m_user.py": "import m\n",
                "tests/test_x.py": ""})
    held = project()
    time.sleep(SETTLE)
    before = judged(held)
    judged(held)
    (app / "setup.cfg").unlink()
    time.sleep(SETTLE)
    held.engine.clear()
    fresh = judged(project())
    assert fresh != before and judged(held) == fresh, (before, fresh)


#: Two projects, of which only the first puts `lib` on the path, so `import m` is `lib/m.py` there and `m.py` in the other.
ONE_AND_TWO = {"one/pyproject.toml": SETUPTOOLS, "one/setup.cfg": WHERE_LIB, "one/lib/m.py": "", "one/app/m_user.py": "import m\n",
               "two/pyproject.toml": SETUPTOOLS, "two/m.py": "", "two/lib/m.py": "", "two/app/m_user.py": "import m\n"}


def test_a_held_project_answers_for_its_own_folder_and_a_new_one_for_the_folder_it_is_made_in(app: pathlib.Path,
                                                                                              monkeypatch: pytest.MonkeyPatch) -> None:
    # The enforcement review's P3 asked that a held project follow the process to another folder. Bug 0965 decided otherwise: a
    # rule that does so passes on a tree its author did not name.
    write(app, ONE_AND_TWO)
    monkeypatch.chdir(app / "one")
    before, held, new = stale_after(lambda: os.chdir(app / "two"))
    assert held == before and str(app / "one/app/m_user.py") in held, "the held project still answers for `one`"
    assert new == "green", "a new `project()` made after the change of folder answers for `two`"


@pytest.mark.parametrize("change", ["what its roots are derived from", "a file its rule judges"])
def test_a_change_under_a_projects_folder_is_read_again_from_another_one(app: pathlib.Path, monkeypatch: pytest.MonkeyPatch, change: str) -> None:
    # What the review's P3 was after: that a held read is never stale (bug 0965).
    write(app, ONE_AND_TWO)
    monkeypatch.chdir(app / "one")
    held = project()
    time.sleep(SETTLE)
    before = judged(held)
    os.chdir(app)
    if change == "a file its rule judges":
        write(app, {"one/app/m_user.py": "\n\nimport m\n"})
    else:
        (app / "one/setup.cfg").unlink()
    time.sleep(SETTLE)
    after = judged(held)
    os.chdir(app / "one")
    assert after != before and after == judged(project()), (before, after)


def test_a_root_that_is_a_link_retargeted_is_read_again(app: pathlib.Path) -> None:
    # The enforcement review's P3b: `project(root="here")`, `here` a link retargeted to another project.
    write(app, {"one/pyproject.toml": SETUPTOOLS, "one/setup.cfg": WHERE_LIB, "one/lib/m.py": "", "one/app/m_user.py": "import m\n",
                "two/pyproject.toml": SETUPTOOLS, "two/m.py": "", "two/lib/m.py": "", "two/app/m_user.py": "import m\n"})
    os.symlink(app / "one", app / "here")

    def retarget() -> None:
        (app / "here").unlink()
        os.symlink(app / "two", app / "here")

    before, held, fresh = stale_after(retarget, root="here")
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_folder_a_pth_file_names_made_after_the_read_is_read_again(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # The enforcement review's P4 (the architecture review's F5): `site` puts a `.pth` line's folder on the path only if
    # it exists, so whether it does is an input of the environment.
    name = f"eessabsent{os.getpid()}"
    served = tmp_path / "served"
    write(tmp_path / "project", {"pyproject.toml": SETUPTOOLS, "app/a.py": f"import {name}\n", "lib/x.py": ""})
    monkeypatch.chdir(tmp_path / "project")
    pth = pathlib.Path(site.getsitepackages()[0]) / f"{name}.pth"
    try:
        pth.write_text(f"{served}\n", encoding="utf-8")
        before, held, fresh = stale_after(lambda: write(served, {f"{name}.py": ""}), target="lib/**")
    finally:
        pth.unlink(missing_ok=True)
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_derivation_the_engine_cannot_be_asked_about_is_made_again(app: pathlib.Path) -> None:
    # The enforcement review's C2 (the architecture review's F1): a folder whose name is not UTF-8 cannot be named to the
    # engine, so `derived` is declined; the held roots are then never trusted.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "setup.cfg": WHERE_LIB, "lib/m.py": "", "app/m_user.py": "import m\n",
                "tests/test_x.py": ""})
    try:
        os.mkdir(os.fsencode(app / "tests") + b"/\xff")
    except OSError as refused:
        # The only way a real disk makes the engine decline `derived` is a name it cannot carry; a file system that
        # refuses such a name (APFS: `EILSEQ`) cannot make one, so the decline cannot be reached there (ADR-020: a skip
        # for a mechanism, pinned to it).
        if refused.errno != errno.EILSEQ:
            raise
        pytest.skip(f"this file system refuses a name that is not UTF-8 ({refused.strerror}), the one way to make the engine decline")

    def edit() -> None:
        (app / "setup.cfg").write_text("[options]\n", encoding="utf-8")

    before, held, fresh = stale_after(edit)
    assert fresh != before and held == fresh, (before, held, fresh)


# The enforcement review's re-check of #399: three ways a held `Project` still differed from a fresh one.


def test_a_folder_a_pth_file_names_made_while_the_interpreter_runs_is_read_again(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # Its N1. The environment is stamped after the interpreter returns; a folder `site` found absent and that appears
    # before the host stamps it was stamped present with no time to judge, and held for good. Here a later `.pth` makes
    # the folder as the interpreter exits (`atexit`): after `site` read the earlier one, before the host stamps it. Every
    # interpreter of this environment reads the line, those of tests that run beside this one too: it acts in this test's own.
    name = f"eessmade{os.getpid()}"
    served = tmp_path / "served"
    write(served.parent / "seed", {f"{name}.py": ""})
    write(tmp_path / "project", {"pyproject.toml": SETUPTOOLS, "app/a.py": f"import {name}\n", "lib/x.py": ""})
    monkeypatch.chdir(tmp_path / "project")
    others = dict(os.environ)
    monkeypatch.setenv("EESSMADE", name)
    folder = pathlib.Path(site.getsitepackages()[0])
    names, makes = folder / f"aaa_{name}.pth", folder / f"zzz_{name}.pth"
    try:
        names.write_text(f"{served}\n", encoding="utf-8")
        makes.write_text(
            f"import atexit, os; os.environ.get('EESSMADE') == {name!r} and atexit.register(lambda: os.path.isdir({str(served)!r})"
            f" or __import__('shutil').copytree({str(served.parent / 'seed')!r}, {str(served)!r}))\n",
            encoding="utf-8",
        )
        # Another test's interpreter, started meanwhile in this environment.
        subprocess.run([sys.executable, "-c", ""], env=others, check=True)
        held = project()
        time.sleep(SETTLE)
        before = judged(held)
        time.sleep(SETTLE)
        after, fresh = judged(held), judged(project())
    finally:
        names.unlink(missing_ok=True)
        makes.unlink(missing_ok=True)
    assert fresh != before and after == fresh, (before, after, fresh)


def test_a_rules_request_is_never_served_from_a_derivation_that_no_longer_holds(app: pathlib.Path) -> None:
    # Its N2: `Rule.request()` is public, and judging it gives a verdict; it asks as every terminal does.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "setup.cfg": WHERE_LIB, "lib/m.py": "", "app/m_user.py": "import m\n",
                "tests/test_x.py": ""})

    def said(p: Project) -> list[str]:
        rule = modules(p).that().reside_in("app/**").should().not_import(files("lib/**")).rule(id="app/no-lib")
        answer = eess_binding.parse(p.engine.judge(json.dumps(rule.request())))
        return sorted(str(found["message"]) for found in json.loads(answer["stdout"]).get("findings", []))

    held = project()
    time.sleep(SETTLE)
    before = said(held)
    (app / "setup.cfg").unlink()
    time.sleep(SETTLE)
    fresh = said(project())
    assert fresh != before and said(held) == fresh, (before, fresh)


def test_a_collected_link_whose_target_is_removed_is_read_again(app: pathlib.Path) -> None:
    # Its N3: the collection walk classified a link by its target, which it never stamped; the link's folder lists the
    # same when only the target goes.
    write(app, {"pyproject.toml": SETUPTOOLS + TESTPATHS, "app/h_user.py": "import helper\n", "tests/helper.py": "",
                "elsewhere/test_real.py": ""})
    os.symlink(app / "elsewhere/test_real.py", app / "tests/test_link.py")
    before, held, fresh = stale_after(lambda: (app / "elsewhere/test_real.py").unlink(), target="tests/**")
    assert fresh != before and held == fresh, (before, held, fresh)


# The enforcement review's second re-check of #399: two more reads no stamp bounds. The environment is therefore never
# held across rules, and the roots are not held where a `**` glob crosses a link (bug 0832's narrowing).


def test_a_sitecustomize_edited_in_place_is_read_again(app: pathlib.Path) -> None:
    # Its R1b, a false green: `site` runs `sitecustomize.py` (and what each `.pth` import line imports) at every start of
    # the interpreter, and an edit in place moves no stamp eess-py takes. The environment is derived again for each rule.
    name = f"eesscustom{os.getpid()}"
    served = app / "served"
    write(served, {f"{name}.py": ""})
    write(app, {"pyproject.toml": SETUPTOOLS, "app/s_user.py": f"import {name}\n"})
    custom = pathlib.Path(site.getsitepackages()[0]) / "sitecustomize.py"
    assert not custom.exists()
    try:
        custom.write_text(f"import sys; sys.path.append({str(served)!r})\n", encoding="utf-8")

        def edit() -> None:
            with open(custom, "r+", encoding="utf-8") as file:
                file.seek(0)
                file.write("import sys\n")
                file.truncate()

        before, held, fresh = stale_after(edit, target="served/**")
    finally:
        custom.unlink(missing_ok=True)
    assert fresh != before and held == fresh, (before, held, fresh)


def test_a_testpaths_glob_through_a_link_is_derived_as_pytest_reads_it(app: pathlib.Path) -> None:
    # Its R2, a false green: `testpaths = ["**/tests"]` through a link to a folder outside the project. pytest's glob
    # follows the link, so a tests folder made under its target is a new start; no stamp of eess-py's bounds what lies
    # under a link, so such roots are derived again for each rule, as pytest would read them.
    write(app.parent / "outside", {"keep.txt": ""})
    write(app, {"pyproject.toml": SETUPTOOLS + '[tool.pytest.ini_options]\ntestpaths = ["**/tests"]\n', "tests/test_x.py": ""})
    os.symlink(app.parent / "outside", app / "linked")

    def told(p: Project) -> str:
        try:
            return judged(p, "nowhere/**")
        except Refused as refused:
            return f"refused: {refused}"[:120]

    held = project()
    time.sleep(SETTLE)
    before = told(held)
    write(app.parent / "outside", {"x/tests/test_a.py": ""})
    time.sleep(SETTLE)
    fresh = told(project())
    assert fresh != before and told(held) == fresh, (before, fresh)


def test_one_eess_check_reads_each_environment_once_and_a_held_project_each_rule(
    app: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    # Bug 0832's narrowing: the environment is never held across rules, but one tool run reads its inputs once.
    from eess import _cli

    write(app, {"rules.py": "from eess_py import files, modules, project\n"
                            "p = project()\n"
                            "a = modules(p).that().reside_in('app/**').should().not_import(files('lib/**')).rule(id='a')\n"
                            "b = modules(p).that().reside_in('lib/**').should().not_import(files('app/**')).rule(id='b')\n"
                            "RULES = [a, b]\n"})
    counted = derivations(monkeypatch)
    _cli.check(["rules.py"], format="json")
    assert counted["environment"] == 1, counted
    held = project()
    verdict(held)
    verdict(held)
    assert counted["environment"] == 3, counted


def handles(monkeypatch: pytest.MonkeyPatch) -> list[eess_binding.Engine]:
    """The engine handles made from here on, each as it is made."""
    made: list[eess_binding.Engine] = []
    engine = eess_binding.Engine

    def counted(*args: Any, **kwargs: Any) -> eess_binding.Engine:
        made.append(engine(*args, **kwargs))
        return made[-1]

    monkeypatch.setattr(eess_binding, "Engine", counted)
    return made


def projects_read() -> int:
    """How many projects this process has read, on whichever handle, counted where the engine reads one."""
    from eess_binding import _native

    count: int = _native.python_projects_read()
    return count


RULE_FILE = ("from eess_py import files, modules, project\n"
             "p = project({})\n"
             "RULES = [modules(p).that().reside_in('app/**').should().not_import(files('lib/**')).rule(id='{}')]\n")


def test_one_eess_check_judges_the_rule_files_of_one_project_on_one_handle(
    app: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    # Bug 1083: each rule file's `project()` is an object of its own, and each made a handle of its own, so the project
    # was read once for each rule file. Within one run they are judged on the run's one handle, which keeps a read by
    # what it was read with: the folder, `script_dirs`, `ignore`, the roots and the runs.
    from eess import _cli

    write(app, {"first.py": RULE_FILE.format("", "first"), "second.py": RULE_FILE.format("", "second"),
                "shared_project.py": "from eess_py import project\np = project()\n",
                "third.py": RULE_FILE.replace("p = project({})", "from shared_project import p").format("third")})
    made = handles(monkeypatch)
    # The helper's bytecode is not written: a `__pycache__` made in the project while the run goes on is a change to it,
    # and the rule file after it would read again, rightly (bug 1085).
    monkeypatch.setattr(sys, "dont_write_bytecode", True)
    time.sleep(SETTLE)
    before = projects_read()
    assert _cli.check(["first.py", "second.py", "third.py"], format="json") == 1
    # The defect is the project read again; one handle reads once only where the three send the same folder, project
    # and roots, so the reads are counted where the engine makes them.
    assert projects_read() - before == 1, "the project read once for its three rule files"
    assert len(made) == 1, f"{len(made)} handles for the three rule files of one project"
    found = json.loads(capsys.readouterr().out)["violations"]
    assert sorted({f["ruleId"] for f in found}) == ["first", "second", "third"], found
    # Outside a run a project is the author's own object, and keeps its own handle, as it did.
    one, other = project(), project()
    assert verdict(one) == verdict(other) != "green"
    assert len(made) == 3 and one.engine is not other.engine


def test_a_project_judged_before_a_run_is_judged_on_the_runs_handle_within_it(app: pathlib.Path) -> None:
    # Bug 1083, the review of #501: a project that made a handle of its own before the run shares the run's within it.
    from eess_py import _runtime

    early, other = project(), project()
    time.sleep(SETTLE)
    assert verdict(early) != "green"
    own = early.engine
    before = projects_read()
    with _runtime.one_run():
        assert early.engine is other.engine and early.engine is not own
        assert verdict(early) == verdict(other) != "green"
    assert projects_read() - before == 1, "read once in the run, by both"
    assert early.engine is own


def test_a_project_that_outlives_a_run_keeps_nothing_of_it(app: pathlib.Path) -> None:
    # Bug 1083, the review of #501: the run's handle is the run's, and a project made in it holds none of it after.
    import weakref

    from eess_py import _runtime

    with _runtime.one_run():
        late = project()
        assert verdict(late) != "green"
        of_the_run = weakref.ref(late.engine)
    assert of_the_run() is None, "the run's handle ends with the run"
    assert late.engine is late.engine and verdict(late) != "green"
    with _runtime.one_run():
        assert late.engine is not late._engine


def test_two_projects_of_one_run_that_are_read_otherwise_share_no_read(
    app: pathlib.Path, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    # Bug 1083's other half: on the run's one handle a read is kept by what it was read with, so a project that leaves
    # files out, one whose scripts run from another folder and one of another folder are each read for themselves:
    # each answers in the run as it answers run alone, and the rule over `app` finds its three imports of `lib` in the
    # whole project and not where `app` is left out.
    from eess import _cli

    write(app, {"whole.py": RULE_FILE.format("", "whole"), "ignoring.py": RULE_FILE.format("ignore=['app/**']", "ignoring"),
                "scripts.py": RULE_FILE.format("script_dirs=['one']", "scripts"),
                "other/app/e.py": "import lib.y\n", "other/lib/y.py": "",
                "elsewhere.py": RULE_FILE.format("'other'", "elsewhere")})
    names = ["whole.py", "ignoring.py", "scripts.py", "elsewhere.py"]

    def found(files_: list[str]) -> list[tuple[str, str, str]]:
        _cli.check(files_, format="json")
        said = json.loads(capsys.readouterr().out)["violations"]
        return sorted((f["ruleId"], f["element"], f["message"]) for f in said)

    time.sleep(SETTLE)
    alone = sorted(finding for name in names for finding in found([name]))
    made = handles(monkeypatch)
    before = projects_read()
    together = found(names)
    assert len(made) == 1, made
    assert projects_read() - before == len(names), "each project that is read otherwise is read for itself"
    assert together == alone
    elements = {rule: [element for found_by, element, _ in together if found_by == rule] for rule in ("whole", "ignoring", "elsewhere")}
    assert elements["whole"] == ["app.b", "app.c"] and elements["elsewhere"] == ["app.e"], elements
    assert not [element for element in elements["ignoring"] if element.startswith("app.")], elements


def test_a_context_copied_from_a_run_that_ended_reads_the_environment_afresh(monkeypatch: pytest.MonkeyPatch) -> None:
    # The enforcement review's third re-check of #399: a thread a rule file starts inside `eess check` inherits the run's
    # context under `-X thread_inherit_context=1` (Python 3.14, the default on free-threaded builds); once the run ends,
    # what it held must not serve that thread. `copy_context()` taken inside the run is that thread's context.
    import contextvars

    from eess_py import _runtime

    counted = derivations(monkeypatch)
    held = project()
    plan = {"chain": [{"name": "modules", "args": []}]}
    with _runtime.one_run():
        held.environment(plan)
        held.environment(plan)
        inherited = contextvars.copy_context()
    assert counted["environment"] == 1, "once in the run"
    inherited.run(held.environment, plan)
    inherited.run(held.environment, plan)
    assert counted["environment"] == 3, "afresh, each time, once the run ended"


#: A rule of the kernel's whose predicate is the caller's, for a project's engine to call back: eess-py's own
#: hand-written functions come with plan 0686's task 58.
CALLS_BACK = {
    "kind": "rule",
    "class": "Rules",
    "describe": {"rule": "mine should not exist", "id": "t/mine"},
    "id": "t/mine",
    "hooks": [],
    "elements": 1,
    "predicates": [{"description": "mine"}],
    "conditions": [{"description": "not exist", "cardinality": True}],
    "reachedShould": True,
    "misplaced": [],
}


def test_a_project_is_judged_from_inside_a_function_its_engine_calls(app: pathlib.Path) -> None:
    """A function may judge the project whose rule it is part of, on its own thread and on one it starts and waits
    for (plan 0686, task 84): each is answered as outside it. A request that waited for itself would never end, so
    the process does after a minute, saying where each thread was."""
    held = project()
    outside = verdict(held)
    inside: list[str] = []

    def host(_: str) -> str:
        inside.append(verdict(held))
        thread = threading.Thread(target=lambda: inside.append(verdict(held)), daemon=True)
        thread.start()
        thread.join()
        return json.dumps({"admitted": [], "undecided": []})

    request = {"version": "eess-plan/1", "dialect": "eess", "op": "rule", "cwd": str(app), "plan": CALLS_BACK}
    faulthandler.dump_traceback_later(60, exit=True)
    try:
        answer = eess_binding.parse(held.engine.judge_with(json.dumps(request), host))
    finally:
        faulthandler.cancel_dump_traceback_later()
    assert json.loads(answer["stdout"])["judged"] is True
    assert "lib" in outside
    assert inside == [outside, outside]


@pytest.mark.skipif("fork" not in multiprocessing.get_all_start_methods(), reason="no fork here")
def test_a_forked_child_judges_the_project_its_parent_judged(app: pathlib.Path) -> None:
    """A fork copies no thread but its own, so a rule leaves none of the library's running that a rule in the child
    would wait for (the review of task 84): `multiprocessing` forks by default on Linux up to Python 3.13."""
    held = project()
    outside = [verdict(held) for _ in range(3)][-1]

    def judges() -> None:
        faulthandler.dump_traceback_later(30, exit=True)
        os._exit(0 if verdict(held) == outside else 3)

    child = multiprocessing.get_context("fork").Process(target=judges)
    with warnings.catch_warnings():
        # Python 3.12 and later warn of a fork beside any thread: another test's, or the last rule's as it ends.
        warnings.simplefilter("ignore", DeprecationWarning)
        child.start()
    child.join()
    assert "lib" in outside
    assert child.exitcode == 0
