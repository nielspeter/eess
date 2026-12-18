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
import time
from collections.abc import Callable

import eess_binding
import pytest

from eess_py import ArchRuleError, Project, files, modules, project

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
