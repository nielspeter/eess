"""A dead glob whose text alone is why it matches nothing says so first, and what to write, as eess-md says it of a
corpus's glob (plan 0686, task 100): the kernel's one helper words both. Red through `rule.check()`, and green once the
glob is written as the finding says."""

from __future__ import annotations

import pathlib

import eess_binding
import pytest

from eess_py import ArchRuleError, except_handlers, functions, project


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


#: A glob, why its text can never match, and what the finding says to do.
AT_FAULT = [
    pytest.param("/src/**", "a leading `/` can never match a path relative to the project's root: write 'src/**'", id="a leading slash"),
    pytest.param("../x/**", "a `../` segment can never match a path under the project's root: "
                 "name a folder under it, or change the project's root", id="a parent segment"),
    pytest.param("src/./**", "a `./` segment after the first can never match a path: write 'src/**'", id="a dot segment"),
]


@pytest.mark.parametrize(("glob", "why"), AT_FAULT)
def test_a_dead_glob_whose_text_is_at_fault_says_what_to_write(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                               glob: str, why: str) -> None:
    (tmp_path / "src").mkdir()
    (tmp_path / "src" / "a.py").write_text("def f() -> None: ...\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        functions(project()).that().reside_in(glob).should().have_type_hints().check()
    (found,) = failed.value.violations
    assert found.message == f'this rule examined zero units — reside_in("{glob}") matches no file: {why}', found.message
    functions(project()).that().reside_in("src/**").should().have_type_hints().check()


#: A handler that catches broadly, in a file of a venv the walk leaves out.
BROAD = "def load(path):\n    try:\n        return open(path).read()\n    except Exception:\n        return None\n"


@pytest.mark.parametrize("glob", ["**.x.py", "**.gen.py"])
def test_a_rule_of_absence_sees_what_a_star_joined_to_a_dot_reaches_in_a_folder_left_out(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                                    glob: str) -> None:
    """A `**` joined to a dot crosses folders, as the glob's reader reads it, so it reaches into a venv: the rule is red, for its
    glob matches Python there. It was green while what decides which folder left out is walked read `**` as a name (plan 0686,
    task 107; the review of its second pull request)."""
    for name, text in {"app/__init__.py": "", "env/pyvenv.cfg": "home = /usr/bin\n", "env/b/c.x.py": BROAD, "env/b/d.gen.py": BROAD}.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        except_handlers(project()).that().reside_in(glob).catch_broadly().should().not_exist().check()
    (found,) = failed.value.violations
    assert "it matches 1 Python file in `env`, which the walk leaves out" in found.message, found.message


#: A glob about a folder the walk leaves out, written as a folder's name or with `\\` between its folders, and what the finding
#: says of it: the fault a kept folder gets, with what the glob written rightly matches there (bug 1053).
LEFT_OUT_AT_FAULT = [
    pytest.param("env", "it names a folder, and a glob matches files: the folder holds 1 Python file, in `env`, which the walk leaves out",
                 id="a venv by its name"),
    pytest.param("env/", "it names a folder, and a glob matches files: the folder holds 1 Python file, in `env`, which the walk leaves out",
                 id="a venv by its name and a slash"),
    pytest.param("env/lib", "it names a folder, and a glob matches files: the folder holds 1 Python file, in `env`, which the walk leaves out",
                 id="a folder of a venv"),
    pytest.param("node_modules", "it names a folder, and a glob matches files: the folder holds 1 Python file, in `node_modules`, "
                 "which the walk leaves out", id="node_modules by its name"),
    pytest.param("env\\lib\\**", "a `\\` is an escape in a glob, not a path separator: 'env/lib/**' matches 1 Python file in `env`, "
                 "which the walk leaves out", id="a folder of a venv with backslashes"),
    pytest.param("env\\**", "a `\\` is an escape in a glob, not a path separator: 'env/**' matches 1 Python file in `env`, which the walk leaves out",
                 id="a venv with a backslash"),
    pytest.param("node_modules\\p\\y.py", "a `\\` is an escape in a glob, not a path separator: 'node_modules/p/y.py' matches 1 Python file in "
                 "`node_modules`, which the walk leaves out", id="a file of node_modules with backslashes"),
]


def left_out_tree(tmp_path: pathlib.Path) -> None:
    files = {"app/__init__.py": "", "env/pyvenv.cfg": "home = /usr/bin\n", "env/lib/site.py": BROAD, "node_modules/p/y.py": BROAD}
    for name, text in files.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")


@pytest.mark.parametrize(("glob", "why"), LEFT_OUT_AT_FAULT)
def test_a_rule_of_absence_about_a_folder_left_out_is_red_however_the_folder_is_written(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                                    glob: str, why: str) -> None:
    """A folder the walk leaves out, named without `/**` or with `\\` between its folders, is the fault that a kept folder written
    so is: the rule of absence is red, for the glob written rightly matches Python there. It was green, as a name of what is not
    there, while those two faults were asked of the kept files only (bug 1053)."""
    left_out_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        except_handlers(project()).that().reside_in(glob).catch_broadly().should().not_exist().check()
    (found,) = failed.value.violations
    assert why in found.message, found.message


@pytest.mark.parametrize("glob", ["gone", "gone/", "env/gone", "gone\\lib\\**", "env\\gone\\**", "node_modules\\p\\z.py"])
def test_a_rule_of_absence_about_a_folder_that_is_not_there_is_green_written_the_same_way(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                                      glob: str) -> None:
    """The twin of each: the same way of writing, of a folder or a file that is truly not there, is what the rule asserts."""
    left_out_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    except_handlers(project()).that().reside_in(glob).catch_broadly().should().not_exist().check()
