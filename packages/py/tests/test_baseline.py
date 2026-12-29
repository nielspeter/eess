"""`eess baseline` and `eess check --baseline` (plan 1063), run as a person runs them, from the project's folder: a rule a
project already breaks is turned on by writing what it finds now, once, and failing only on what is new. A finding is known
by its rule, its file and its text, as many times as the baseline holds it: one more of the same text is new, in another
file or in the same. What may not be filtered (a cause, a rule that examined nothing) is in no baseline and fails both
commands; a comment that waives a finding still waives it; a baseline another tool wrote is said, never read."""

from __future__ import annotations

import json
import pathlib
import shutil
import subprocess
import sys

import eess_binding
import pytest

RULES = '''from eess_py import comments, modules, modules_named, project

p = project()
RULES = [comments(p).that().are_type_ignores().should().have_a_reason().rule(id="app/reasons")]
'''
BARE = "x = 1  # type: ignore\n"


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


def eess(folder: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=folder, capture_output=True, text=True,
                          env={"PATH": "/usr/bin:/bin", "NO_COLOR": "1"})


def check(folder: pathlib.Path, *args: str) -> tuple[int, str]:
    ran = eess(folder, "check", "--format", "terminal", "rules.py", *args)
    return ran.returncode, ran.stdout + ran.stderr


def written(folder: pathlib.Path, name: str = "base.json") -> tuple[int, str]:
    ran = eess(folder, "baseline", "rules.py", "--output", name)
    return ran.returncode, ran.stdout + ran.stderr


def project(folder: pathlib.Path, files: dict[str, str], rules: str = RULES) -> pathlib.Path:
    (folder / ".git").mkdir(exist_ok=True)
    for name, text in {"rules.py": rules, **files}.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    return folder


@pytest.fixture
def app(tmp_path: pathlib.Path) -> pathlib.Path:
    """Three comments that give no reason: two alike in one file, and one of another text."""
    return project(tmp_path, {"app/m.py": BARE + BARE + "y = 2  # type: ignore[arg-type]\n"})


def test_what_the_rules_find_now_is_held_back_and_counted(app: pathlib.Path) -> None:
    code, said = check(app)
    assert code == 1 and "3 violations" in said, said
    code, said = written(app)
    assert code == 0 and "Baseline created: 3 entries accepted" in said and "Written to: base.json" in said, said
    code, said = check(app, "--baseline", "base.json")
    assert code == 0, said
    assert "✓ eess — 1 rule across 1 file · 0 failing · 3 held back by the baseline" in said, said


def test_one_more_of_a_known_text_in_another_file_is_new(app: pathlib.Path) -> None:
    assert written(app)[0] == 0
    (app / "lib").mkdir()
    (app / "lib" / "new.py").write_text(BARE, encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1, said
    assert "lib/new.py:1" in said and "app/m.py" not in said, said
    assert "1 violation · 3 held back by the baseline" in said, said


def test_one_more_of_a_known_text_in_the_same_file_is_new_and_the_count_is_said(app: pathlib.Path) -> None:
    project(app, {"lib/other.py": BARE})
    assert written(app)[0] == 0
    (app / "app" / "m.py").write_text(BARE * 3 + "y = 2  # type: ignore[arg-type]\n", encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1, said
    # Which of the three is the new one cannot be told: the three of that file are shown, with what grew, and no other file's.
    assert "accepted 2" in said and "this run finds 3" in said and "app/m.py" in said, said
    assert all(f"app/m.py:{line}" in said for line in (1, 2, 3)) and "app/m.py:4" not in said and "lib/other.py" not in said, said
    assert "2 held back by the baseline" in said, said


def test_mending_one_and_adding_one_of_the_same_text_in_a_file_stays_green(app: pathlib.Path) -> None:
    """The limit that stays: a finding is known by its file and its text, so one mended and one added there are the count
    the baseline holds."""
    assert written(app)[0] == 0
    (app / "app" / "m.py").write_text("z = 0\n" + BARE + "w = 3\n" + BARE + "y = 2  # type: ignore[arg-type]\n", encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 0 and "3 held back by the baseline" in said, said


def test_328_findings_of_one_rule_behind_a_baseline_and_a_new_one_fails(tmp_path: pathlib.Path) -> None:
    app = project(tmp_path, {f"app/m{n}.py": "".join(f"v{i} = {i}  # type: ignore\n" for i in range(8)) for n in range(41)})
    code, said = check(app)
    assert code == 1 and "328 violations" in said, said[-400:]
    code, said = written(app)
    assert code == 0 and "328 entries accepted" in said, said
    assert json.loads((app / "base.json").read_text(encoding="utf-8"))["count"] == 328
    code, said = check(app, "--baseline", "base.json")
    assert code == 0 and "0 failing · 328 held back by the baseline" in said, said[-400:]
    (app / "app" / "fresh.py").write_text("v0 = 0  # type: ignore\n", encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "app/fresh.py:1" in said and "1 violation · 328 held back by the baseline" in said, said[-600:]


def test_a_moved_line_is_known_and_a_moved_file_is_new_until_the_baseline_is_written_again(app: pathlib.Path) -> None:
    project(app, {"lib/other.py": BARE})
    assert written(app)[0] == 0
    (app / "app" / "m.py").write_text("import os\n\n\n" + (app / "app" / "m.py").read_text(encoding="utf-8"), encoding="utf-8")
    assert check(app, "--baseline", "base.json")[0] == 0
    # A file moved: its findings are new where it is now, and the entries of where it was match nothing, which the next
    # `eess baseline` counts as it replaces them.
    (app / "app" / "m.py").rename(app / "app" / "renamed.py")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "app/renamed.py" in said and "3 violations · 1 held back by the baseline" in said, said
    code, said = written(app)
    assert code == 0 and "Baseline updated: 4 → 4 entries (+3, −3)" in said, said
    assert check(app, "--baseline", "base.json")[0] == 0


def test_every_file_moved_is_said_with_its_cause(app: pathlib.Path) -> None:
    assert written(app)[0] == 0
    (app / "app").rename(app / "src")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "matched 0 of its 2 entries" in said, said
    assert "the files were moved or renamed: this baseline knows a finding by its file" in said, said
    assert "`eess baseline <your-rule-files> --output " in said and "withBaseline" not in said and "npx" not in said, said


def test_a_baseline_goes_with_the_project_to_another_folder(app: pathlib.Path, tmp_path_factory: pytest.TempPathFactory) -> None:
    assert written(app)[0] == 0
    elsewhere = tmp_path_factory.mktemp("ci") / "checkout"
    shutil.copytree(app, elsewhere)
    code, said = check(elsewhere, "--baseline", "base.json")
    assert code == 0 and "3 held back by the baseline" in said, said


def test_the_delta_of_a_baseline_written_again_counts_entries_as_its_arrow_does(tmp_path: pathlib.Path) -> None:
    """Bug 1097: `(+, −)` counted each text of a file once, however many entries held it, beside an arrow that counts entries.
    One more finding of a text the file already held was written into the baseline as `(+0, −0)`, with no word that the file
    now accepts it; two of three mended were `−0`. The pair counts entries."""
    here = project(tmp_path, {"app/m.py": BARE + BARE + BARE, "app/n.py": BARE})
    code, said = written(here)
    assert code == 0 and "Baseline created: 4 entries accepted" in said, said
    # Two of one file's three mended, then the last.
    (here / "app" / "m.py").write_text("x = 1\nx = 1\n" + BARE, encoding="utf-8")
    assert "Baseline updated: 4 → 2 entries (+0, −2).\n" in written(here)[1]
    (here / "app" / "m.py").write_text("x = 1\n", encoding="utf-8")
    assert "Baseline updated: 2 → 1 entry (+0, −1).\n" in written(here)[1]
    # One more of the text the file holds: the run fails on it, and a baseline written over it says that it took it in.
    (here / "app" / "n.py").write_text(BARE + BARE, encoding="utf-8")
    code, said = check(here, "--baseline", "base.json")
    assert code == 1 and "accepted 1 of" in said and "finds 2" in said, said
    code, said = written(here)
    assert code == 0, said
    assert "Baseline updated: 1 → 2 entries (+1, −0). The +1 are findings this file now accepts that it did not before." in said, said
    # Nothing changed: nothing counted.
    assert "Baseline updated: 2 → 2 entries (+0, −0).\n" in written(here)[1]


THREE = '''from eess_py import calls, modules, modules_named, project, references

p = project()
RULES = [
    references(p).that().reside_in("lending/**").and_().do_not_reside_in("lending/desk.py")
    .should().not_read("os.environ", "os.getenv").rule(id="lending/one-desk"),
    calls(p).that().reside_in("lending/**").should().not_call("print").rule(id="lending/no-print"),
    modules(p).that().reside_in("lending/**").should().not_import(modules_named("sqlite3")).rule(id="lending/one-driver"),
]
'''


def test_the_summary_counts_as_failing_only_a_rule_with_a_finding_left(tmp_path: pathlib.Path) -> None:
    """Bug 1088: three rules, two with an old finding each. What the line reads for: nothing held back; some held back and none
    new; some held back and one new, of the third rule, where it said "3 of 3 rules failing · 1 violation"."""
    here = project(tmp_path, {
        "lending/__init__.py": "",
        "lending/desk.py": 'import os\n\nHOME = os.environ["HOME"]\n',
        "lending/loans.py": 'import os\n\nBRANCH = os.getenv("BRANCH")\nprint(BRANCH)\n',
        "lending/shelf.py": "SHELF = None\n",
    }, THREE)
    code, said = check(here)
    assert code == 1 and "✗ eess — 3 rules across 1 file · 2 of 3 rules failing · 2 violations (" in said, said
    assert written(here)[0] == 0
    code, said = check(here, "--baseline", "base.json")
    assert code == 0 and "✓ eess — 3 rules across 1 file · 0 failing · 2 held back by the baseline (" in said, said
    (here / "lending" / "shelf.py").write_text("import sqlite3\n", encoding="utf-8")
    code, said = check(here, "--baseline", "base.json")
    assert code == 1 and "lending/one-driver" in said, said
    assert "✗ eess — 3 rules across 1 file · 1 of 3 rules failing · 1 violation · 2 held back by the baseline (" in said, said


def unheld(folder: pathlib.Path, marker: str | None = "pyproject.toml") -> pathlib.Path:
    """A project no repository holds (an unpacked archive, a copy made for a trial), its rules and its baseline kept in `tools/`."""
    rules = RULES.replace("project()", "project(str(pathlib.Path(__file__).resolve().parents[1]))").replace("from eess_py", "import pathlib\n\nfrom eess_py")
    for name, text in {"tools/rules.py": rules, "app/m.py": BARE + BARE, "lib/o.py": BARE}.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    if marker is not None:
        (folder / marker).write_text("", encoding="utf-8")
    return folder


def entries(file: pathlib.Path) -> list[tuple[str, str]]:
    return [(entry["file"], entry["hash"]) for entry in json.loads(file.read_text(encoding="utf-8"))["violations"]]


@pytest.mark.parametrize("marker", ["pyproject.toml", "setup.cfg"])
def test_a_baseline_in_a_subfolder_of_a_project_no_repository_holds_names_no_folder_of_this_machine(
        tmp_path: pathlib.Path, tmp_path_factory: pytest.TempPathFactory, marker: str) -> None:
    """Bug 1087: the baseline's root is the folder of the project's own file where no repository is above it, so every finding's
    file is written from the project, the project copied elsewhere still matches, and `git init` moves no entry. A `setup.py` marks
    the root too, which the kernel's own test shows: eess-py judges no project whose layout a `setup.py` alone may state."""
    here = unheld(tmp_path / "one", marker)
    ran = eess(here, "baseline", "tools/rules.py", "--output", "tools/base.json")
    assert ran.returncode == 0 and "Baseline created: 3 entries accepted" in ran.stdout, ran.stdout + ran.stderr
    text = (here / "tools" / "base.json").read_text(encoding="utf-8")
    assert str(tmp_path) not in text and json.loads(text)["root"] == "..", text
    assert [file for file, _ in entries(here / "tools" / "base.json")] == ["app/m.py", "app/m.py", "lib/o.py"], text
    # Written beside the project's file, it holds the same entries.
    assert eess(here, "baseline", "tools/rules.py", "--output", "beside.json").returncode == 0
    assert entries(here / "beside.json") == entries(here / "tools" / "base.json")
    # The project copied to another folder: every entry matches.
    elsewhere = tmp_path_factory.mktemp("moved") / "copy"
    shutil.copytree(here, elsewhere)
    ran = eess(elsewhere, "check", "--format", "terminal", "tools/rules.py", "--baseline", "tools/base.json")
    assert ran.returncode == 0 and "3 held back by the baseline" in ran.stderr, ran.stdout + ran.stderr
    # A repository made of the folder, and nothing else: no entry moves.
    (here / ".git").mkdir()
    ran = eess(here, "baseline", "tools/rules.py", "--output", "tools/base.json")
    assert ran.returncode == 0 and "Baseline updated: 3 → 3 entries (+0, −0)." in ran.stdout, ran.stdout + ran.stderr


def test_a_baseline_whose_root_does_not_hold_a_finding_s_file_is_refused_and_not_written(tmp_path: pathlib.Path) -> None:
    """Bug 1087: no path of this machine is ever written. Where neither a repository nor a project's file is found above the
    baseline, its own folder is its root; a finding outside it is refused by name, with the root taken and what to do."""
    here = unheld(tmp_path / "one", None)
    ran = eess(here, "baseline", "tools/rules.py", "--output", "tools/base.json")
    said = ran.stdout + ran.stderr
    assert ran.returncode == 1 and "baseline-root-holds-not-every-file" in said, said
    assert not (here / "tools" / "base.json").exists(), said
    assert f"{here}/app/m.py" in said and f"{here}/tools" in said and "pyproject.toml" in said, said
    assert "--output" in said and "Written to" not in said, said
    # Written where the message says, the folder that holds the files: relative, and read back.
    ran = eess(here, "baseline", "tools/rules.py", "--output", "base.json")
    assert ran.returncode == 0 and [file for file, _ in entries(here / "base.json")] == ["app/m.py", "app/m.py", "lib/o.py"], ran.stdout + ran.stderr
    ran = eess(here, "check", "--format", "terminal", "tools/rules.py", "--baseline", "base.json")
    assert ran.returncode == 0 and "3 held back by the baseline" in ran.stderr, ran.stdout + ran.stderr
    # A baseline that was there is left as it was.
    (here / "tools" / "base.json").write_text("kept", encoding="utf-8")
    assert eess(here, "baseline", "tools/rules.py", "--output", "tools/base.json").returncode == 1
    assert (here / "tools" / "base.json").read_text(encoding="utf-8") == "kept"


def test_a_rule_that_examined_nothing_is_in_no_baseline_and_fails_both(app: pathlib.Path) -> None:
    project(app, {}, RULES.replace("comments(p).that()", 'comments(p).that().reside_in("nowhere/**").and_()'))
    code, said = written(app)
    assert code == 1 and "1 finding(s) could NOT be baselined" in said, said
    assert json.loads((app / "base.json").read_text(encoding="utf-8"))["count"] == 0
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "0 held back by the baseline" in said, said


def test_what_cannot_be_judged_is_in_no_baseline_and_fails_both(app: pathlib.Path) -> None:
    project(app, {"app/n.py": "import no_such_yaml\n"}, RULES.replace(
        "RULES = [", 'RULES = [modules(p).should().not_import(modules_named("yaml")).rule(id="app/no-yaml"), '))
    code, said = written(app)
    assert code == 1 and "could NOT be baselined" in said and "no_such_yaml" in said, said
    assert json.loads((app / "base.json").read_text(encoding="utf-8"))["count"] == 3
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "no_such_yaml" in said and "3 held back by the baseline" in said, said


@pytest.mark.parametrize("rules", [
    "raise RuntimeError('no')\n",
    RULES.replace("project()", "project('nowhere')"),
    RULES.replace("comments(p).that()", 'comments(p).that().reside_in("nowhere/**").and_()'),
], ids=["a rule file that did not load", "a project that is refused", "a rule that examined nothing"])
def test_a_baseline_is_left_as_it_was_where_a_run_could_not_judge(app: pathlib.Path, rules: str) -> None:
    """Bug 1163: the run found nothing, since nothing was judged, and the three accepted findings were dropped."""
    assert written(app)[0] == 0
    accepted = (app / "base.json").read_text(encoding="utf-8")
    project(app, {}, rules)
    code, said = written(app)
    assert code == 1 and "Baseline NOT written: base.json is as it was, 3 entries." in said, said
    assert (app / "base.json").read_text(encoding="utf-8") == accepted


def test_a_comment_that_waives_a_finding_still_waives_it_and_is_in_no_baseline(app: pathlib.Path) -> None:
    waived = "# eess-exclude app/reasons: the stub is wrong\ny = 2  # type: ignore[arg-type]\n"
    (app / "app" / "m.py").write_text(BARE + BARE + waived, encoding="utf-8")
    code, said = written(app)
    assert code == 0 and "2 entries accepted" in said, said
    code, said = check(app, "--baseline", "base.json")
    assert code == 0 and "2 held back by the baseline" in said, said
    # The comment taken out, its finding is new: the baseline never held it.
    (app / "app" / "m.py").write_text(BARE + BARE + "y = 2  # type: ignore[arg-type]\n", encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "app/m.py:3" in said and "1 violation · 2 held back by the baseline" in said, said


def test_an_edited_rule_is_said_with_what_a_python_author_runs(app: pathlib.Path) -> None:
    assert written(app)[0] == 0
    project(app, {}, RULES.replace("comments(p).that()", 'comments(p).that().reside_in("app/**").and_()'))
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "whose description changed" in said, said
    assert "`eess baseline <your-rule-files> --output " in said and "npx" not in said and "withBaseline" not in said, said


def test_a_baseline_another_tool_wrote_is_said_and_not_read(app: pathlib.Path) -> None:
    assert written(app)[0] == 0
    file = json.loads((app / "base.json").read_text(encoding="utf-8"))
    assert file["identity"] == "file-and-count" and file["hashVersion"] == 5 and file["root"] == ".", file
    del file["identity"]
    (app / "base.json").write_text(json.dumps(file), encoding="utf-8")
    code, said = check(app, "--baseline", "base.json")
    assert code == 1 and "was not written by `eess baseline`" in said and "0 held back by the baseline" in said, said
    assert "4 violations" in said, said


def test_a_baseline_that_is_not_there_or_not_json_is_no_pass(app: pathlib.Path) -> None:
    code, said = check(app, "--baseline", "nowhere.json")
    assert code == 1 and "3 violations" in said, said
    (app / "broken.json").write_text("{", encoding="utf-8")
    code, said = check(app, "--baseline", "broken.json")
    assert code == 1 and "baseline-not-read" in said and "broken.json" in said, said


@pytest.mark.parametrize(("args", "said"), [
    (("check", "rules.py", "--baseline"), "--baseline takes a value"),
    (("check", "rules.py", "--baseline="), "name the baseline's file"),
    (("check", "rules.py", "--output", "b.json"), 'Unknown option "--output"'),
    (("baseline", "rules.py", "--baseline", "b.json"), 'Unknown option "--baseline"'),
    (("baseline", "--output", "b.json"), "name the rule files: eess baseline <rules.py>..."),
])
def test_an_option_the_command_does_not_take_is_an_error(app: pathlib.Path, args: tuple[str, ...], said: str) -> None:
    ran = eess(app, *args)
    assert ran.returncode == 1 and said in ran.stderr and not (app / "b.json").exists(), ran.stdout + ran.stderr


def test_baseline_writes_arch_baseline_json_where_no_output_is_named(app: pathlib.Path) -> None:
    ran = eess(app, "baseline", "rules.py")
    assert ran.returncode == 0 and "Written to: arch-baseline.json" in ran.stdout, ran.stdout + ran.stderr
    assert (app / "arch-baseline.json").exists()
