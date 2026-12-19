"""A project's held read is handed out only while it holds (plan 0795, piece 4; bug 0796): a change on the
disk between two checks of one `Project` is read again, so `.check()` on the held handle answers as a fresh
`Project` does. Each case judges a rule, settles, changes the disk, and judges again on the held handle and on a
fresh one: the two agree, and the change alters the answer, so the case could have gone red.

A read is kept only where every path it touched changed at least two seconds before it began (the kernel's
racily-clean rule), so each case settles before its first check: the held read is kept, and the change is told
by the stamps, not by the read being too new to keep."""

from __future__ import annotations

import os
import pathlib
import site
import time
from collections.abc import Callable
from typing import Any

import eess_binding
import pytest

from eess_py import ArchRuleError, Project, _environment, _roots, files, modules, project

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
    # Bug 0831: a pytest configuration made where the roots probed for one; the environment read nothing of it.
    counted = derivations(monkeypatch)
    held = project()
    time.sleep(SETTLE)
    verdict(held)
    assert counted == {"roots": 1, "environment": 1}
    (app / "pytest.ini").write_text("[pytest]\n", encoding="utf-8")
    verdict(held)
    assert counted == {"roots": 2, "environment": 1}
