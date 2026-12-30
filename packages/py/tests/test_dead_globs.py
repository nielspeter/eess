"""A dead glob whose text alone is why it matches nothing says so first, and what to write, as eess-md says it of a
corpus's glob (plan 0686, task 100): the kernel's one helper words both. Red through `rule.check()`, and green once the
glob is written as the finding says."""

from __future__ import annotations

import pathlib
from collections.abc import Callable

import eess_binding
import pytest

from eess_py import ArchRuleError, Rule, except_handlers, files, functions, modules, project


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


#: What the folder's finding ends with: the reason in brackets, and what to do.
ABOUT_WHAT_IS_NOT_READ = ("{}): the rule is about a folder that eess-py does not read, so nothing can be said of what it holds: "
                          "write the rule about the project's own folders")
VENV, STORE = "a venv: it holds pyvenv.cfg", "node_modules, which is not the project's source"


def the_folder(left: str, why: str) -> str:
    return (f"it names a folder, and a glob matches files: the folder holds 1 Python file, in `{left}`, which the walk leaves out ("
            + ABOUT_WHAT_IS_NOT_READ.format(why))


#: A glob about a folder the walk leaves out, written as a folder's name or with `\\` between its folders, and what the finding
#: says of it: the fault a kept folder gets, with what the glob written rightly matches there (bug 1053).
LEFT_OUT_AT_FAULT = [
    pytest.param("env", the_folder("env", VENV),
                 id="a venv by its name"),
    pytest.param("env/", the_folder("env", VENV),
                 id="a venv by its name and a slash"),
    pytest.param("env/lib", the_folder("env", VENV),
                 id="a folder of a venv"),
    pytest.param("node_modules", the_folder("node_modules", STORE), id="node_modules by its name"),
    pytest.param("./env", the_folder("env", VENV), id="a venv after a dot and a slash"),
    pytest.param("./env/", the_folder("env", VENV), id="a venv after a dot and a slash, and a slash"),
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


@pytest.mark.parametrize("glob", ["gone", "gone/", "./gone", "env/gone", "gone\\lib\\**", "env\\gone\\**", "node_modules\\p\\z.py"])
def test_a_rule_of_absence_about_a_folder_that_is_not_there_is_green_written_the_same_way(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                                      glob: str) -> None:
    """The twin of each: the same way of writing, of a folder or a file that is truly not there, is what the rule asserts."""
    left_out_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    except_handlers(project()).that().reside_in(glob).catch_broadly().should().not_exist().check()


@pytest.mark.parametrize("glob", ["app", "./app/"])
def test_a_kept_folder_named_as_a_folder_is_told_what_to_write_whatever_lies_left_out_below_it(tmp_path: pathlib.Path,
                                                                                           monkeypatch: pytest.MonkeyPatch, glob: str) -> None:
    """A folder that holds kept files is the author's own mistake, and the finding says what clears it: a `node_modules` below it
    is not what the glob named, and is not said."""
    left_out_tree(tmp_path)
    (tmp_path / "app" / "node_modules" / "q").mkdir(parents=True)
    (tmp_path / "app" / "node_modules" / "q" / "z.py").write_text(BROAD, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        except_handlers(project()).that().reside_in(glob).catch_broadly().should().not_exist().check()
    (found,) = failed.value.violations
    assert "it names a folder, and a glob matches files: write 'app/**'" in found.message, found.message
    assert "node_modules" not in found.message, found.message


#: A project whose folder is `app/domain` and whose files are `app/db.py` and `app/migrations.py`; the rule, by its glob in braces; what
#: the finding calls the place that matches no file, and what is near it.
IN_BRACES = [
    pytest.param(lambda: modules(project()).that().reside_in("app/{domian,legacy}/**").should().not_import(files("app/db.py")),
                 """this rule's "app/domian/**", from the braces of reside_in("app/{domian,legacy}/**"), matches no file, so it selects nothing""",
                 "app/domain", id="a folder of reside_in"),
    pytest.param(lambda: modules(project()).that().reside_in("app/db.py").should().not_import(files("app/{domian,legacy}/**")),
                 """this rule's target "app/domian/**", from the braces of files("app/{domian,legacy}/**"), names no file""",
                 "app/domain", id="a folder that is forbidden"),
]

#: The same rules, with a glob in braces of which a place that matches no file leaves more to judge, or allows less.
QUIET = [
    pytest.param(lambda: modules(project()).that().do_not_reside_in("app/{db,migrtaions}.py").should().not_import(files("app/domain/**")),
                 id="a file of do_not_reside_in"),
    pytest.param(lambda: modules(project(ignore=["app/{legcay,domain}/**"])).should().not_import(files("app/db.py")), id="a folder of ignore"),
    pytest.param(lambda: modules(project()).should().only_import(files("app/{domian,legacy}/**")), id="a folder that is allowed"),
    # Where a folder may be missing in one of the projects that share the rule, the guide says to write the group.
    pytest.param(lambda: modules(project()).that().reside_in("@(app|jobs)/**").should().not_import(files("@(lib|app)/db.py")), id="the names of a group"),
]


def braces_tree(tmp_path: pathlib.Path) -> None:
    for name in ("app/__init__.py", "app/db.py", "app/migrations.py", "app/domain/a.py", "app/legacy/old.py"):
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text("", encoding="utf-8")


@pytest.mark.parametrize(("rule", "says", "near"), IN_BRACES)
def test_a_place_in_braces_that_matches_no_file_is_red_whatever_the_others_match(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                               rule: Callable[[], Rule], says: str, near: str) -> None:
    """The misspelt folder was judged by no rule and nothing said so, while the other place in the braces matched (bug 1241)."""
    braces_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    with pytest.raises(ArchRuleError) as failed:
        rule().check()
    (found,) = failed.value.violations
    assert found.message.startswith(says), found.message
    assert found.message.endswith(f"; near it is `{near}`"), found.message
    # A place that is forbidden may be meant to be missing: a declaration is of a whole glob.
    declare = ('Where it is meant to name nothing here, write it as a glob of its own and declare that with .expect_missing("app/domian/**"). '
               if "target" in says else "")
    assert found.suggestion == ("Correct it, or take it out of the braces; where one name is left, write that name without braces. "
                                f"{declare}No waiver applies to this."), found.suggestion


@pytest.mark.parametrize("rule", QUIET)
def test_a_place_in_braces_that_can_make_no_import_pass_is_not_told(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch,
                                                                    rule: Callable[[], Rule]) -> None:
    """A release within one major turns red only what was green and should not have been."""
    braces_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    rule().check()


@pytest.mark.parametrize("glob", ["app/{domain,legacy}/**", "app/{db,migrations}.py", "app/domain/*.{py,pyi}", "app/{domain,legacy}/{a,old}.py"])
def test_braces_of_which_each_place_matches_a_file_are_green(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch, glob: str) -> None:
    """The guide's own forms; a file's ending, which is whichever there is; and two braces of which one pair is not there."""
    braces_tree(tmp_path)
    monkeypatch.chdir(tmp_path)
    modules(project()).that().reside_in(glob).should().not_import(files("app/__init__.py")).check()
    modules(project()).that().do_not_reside_in(glob).should().not_import(files(glob)).check()
