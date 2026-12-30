"""`.expect_missing()` of an import that nothing holds (plan 0686, task 92, its second step; spike 1048's table). Only a name
whose first part nothing holds can be declared. Declared, an import is settled by its name in three cells that pass, is a
finding in five, and stays a cause under `not_import(files(…))` and `only_import(third_party())`, which would pass on
elimination. A declaration that the project contradicts, that names what a package that is there gives, that has expired or
that no import has is a finding of the rule itself, which nothing lowers, and settles nothing in the same run. Each through
`rule.check()`."""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
import sys
import textwrap
import warnings
from collections.abc import Callable, Mapping

import eess_binding
import pytest

from eess import _cli
from eess_py import ArchRuleError, ArchWarning, ModulesRule, files, modules, modules_named, project, silent, stdlib, third_party
from eess_py._runtime import Made, Project


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


Write = Callable[[Mapping[str, str]], Project]
USER = "app/domain/user.py"
APP = {"app/__init__.py": "", "app/domain/__init__.py": "", "app/secret/db.py": "", USER: "import MySQLdb\n"}


@pytest.fixture
def at(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Write:
    """Writes a project in a folder of its own, and stands in it."""
    made = 0

    def write(texts: Mapping[str, str]) -> Project:
        nonlocal made
        made += 1
        folder = tmp_path / f"p{made}"
        for name, text in texts.items():
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(text, encoding="utf-8")
        monkeypatch.chdir(folder)
        return project()

    return write


def domain(p: Project) -> ModulesRule | object:
    return modules(p).that().reside_in("app/domain/**").should()


NOT_KNOWN = "what `import MySQLdb` imports is not known"
DECLARED = "`import MySQLdb` imports `MySQLdb` (declared missing: nothing holds it)"
#: Each cell of the table: the condition, its targets, what the import is without the declaration, and with it. `None` is a pass.
CELLS: list[tuple[str, str, Callable[[], tuple[Made, ...]], str | None, str | None]] = [
    ("the name forbidden", "not_import", lambda: (modules_named("MySQLdb"),), "which the rule forbids", f"{DECLARED}, which the rule forbids"),
    ("another name forbidden", "not_import", lambda: (modules_named("subprocess"),), None, None),
    ("files forbidden", "not_import", lambda: (files("app/secret/**"),), NOT_KNOWN, NOT_KNOWN),
    ("the standard library forbidden", "not_import", lambda: (stdlib(),), NOT_KNOWN, None),
    ("third-party modules forbidden", "not_import", lambda: (third_party(),), NOT_KNOWN, f"{DECLARED}, which the rule forbids: third-party modules"),
    ("the name allowed", "only_import", lambda: (modules_named("MySQLdb"),), NOT_KNOWN, None),
    ("another name allowed", "only_import", lambda: (modules_named("os"),), NOT_KNOWN, f"{DECLARED}, which is none of what the rule allows"),
    ("files allowed", "only_import", lambda: (files("app/**"),), NOT_KNOWN, f"{DECLARED}, which is none of what the rule allows"),
    ("the standard library allowed", "only_import", lambda: (stdlib(),), NOT_KNOWN, f"{DECLARED}, which is none of what the rule allows"),
    ("third-party modules allowed", "only_import", lambda: (third_party(),), NOT_KNOWN, NOT_KNOWN),
    ("its name allowed beside third-party modules", "only_import", lambda: (third_party(), modules_named("MySQLdb")), NOT_KNOWN, None),
    ("files forbidden beside another name", "not_import", lambda: (files("app/secret/**"), modules_named("subprocess")), NOT_KNOWN, NOT_KNOWN),
]


def of_the_import(rule: ModulesRule) -> list[str]:
    """What the rule says of the import on the first line of the module, and no finding of the rule itself."""
    return [each.message for each in rule.violations() if each.line == 1]


@pytest.mark.parametrize(("condition", "targets", "undeclared", "declared"), [pytest.param(*cell[1:], id=cell[0]) for cell in CELLS])
def test_a_cell_of_the_table(at: Write, condition: str, targets: Callable[[], tuple[Made, ...]], undeclared: str | None,
                             declared: str | None) -> None:
    p = at(APP)
    rule: ModulesRule = getattr(domain(p), condition)(*targets())
    for judged, says in ((rule, undeclared), (rule.expect_missing("MySQLdb"), declared)):
        said = of_the_import(judged)
        assert (said == []) if says is None else (len(said) == 1 and says in said[0]), said
    # What stays a cause is lowered by nothing, declared or not; what is a finding by the declaration is one a rule may waive.
    if declared == NOT_KNOWN:
        with pytest.raises(ArchRuleError, match="No waiver applies to this"):
            rule.expect_missing("MySQLdb").warn()


#: A from-import of a declared module is judged by the module and by the submodule it names; so is the same by a fromlist.
SUBMODULES: list[tuple[str, str, str, tuple[str, ...], str | None]] = [
    ("the submodule forbidden", "from ghost import db\n", "not_import", ("ghost.db",), "which the rule forbids: modules named 'ghost.db'"),
    ("the submodule forbidden, by a fromlist", 'found = __import__("ghost", fromlist=["db"])\n', "not_import", ("ghost.db",),
     "which the rule forbids: modules named 'ghost.db'"),
    ("another submodule forbidden", "from ghost import db\n", "not_import", ("ghost.core",), None),
    ("the module allowed", "from ghost import db\n", "only_import", ("ghost",), None),
    ("the submodule alone allowed", "from ghost import db\n", "only_import", ("ghost.db",), "imports is not known"),
    ("another submodule allowed", "from ghost import db\n", "only_import", ("ghost.core",), "which is none of what the rule allows"),
]


@pytest.mark.parametrize(("written", "condition", "names", "says"), [pytest.param(*row[1:], id=row[0]) for row in SUBMODULES])
def test_a_from_import_of_a_declared_module_is_judged_by_its_submodule_too(at: Write, written: str, condition: str,
                                                                          names: tuple[str, ...], says: str | None) -> None:
    rule: ModulesRule = getattr(domain(at({**APP, USER: written})), condition)(modules_named(*names)).expect_missing("ghost")
    said = of_the_import(rule)
    assert (said == []) if says is None else (len(said) == 1 and says in said[0]), said


def not_subprocess(p: Project) -> ModulesRule:
    rule: ModulesRule = getattr(domain(p), "not_import")(stdlib())
    return rule


#: A declaration that declares nothing: the module, the name declared, and what is said. What is there is `pytest`, which the
#: Python that judges has installed: its path is read as `python -I` gives it (ADR-026), so no variable can put a folder on it.
SPENT: list[tuple[str, str, str, str]] = [
    ("stale", "import os\n", "MySQLdb",
     '.expect_missing("MySQLdb") is stale: no condition of the rule has `MySQLdb` in modules_named(), no step of it asks for it, and no import of '
     "the modules it selects is of a module `MySQLdb` that nothing holds"),
    ("expired", "import pytest\n", "pytest", '.expect_missing("pytest") has expired: `pytest` is `'),
    ("contradicted by a file of the project", "import db\n", "db",
     '.expect_missing("db") declares a name that the project\'s `app/secret/db.py` bears: what the project holds is not missing'),
    ("of what a package of the project lacks", "import app.schema_pb2\n", "app.schema_pb2",
     '.expect_missing("app.schema_pb2") declares a name that the project\'s `app` bears: what the project holds is not missing'),
    ("of what a package that is there gives", "import pytest.nothing_of_its\n", "pytest.nothing_of_its",
     '.expect_missing("pytest.nothing_of_its") declares what cannot be missing: `pytest` is there, and what it gives as '
     "`pytest.nothing_of_its` is not read"),
]


@pytest.mark.parametrize(("written", "name", "says"), [pytest.param(*row[1:], id=row[0]) for row in SPENT])
def test_a_declaration_that_declares_nothing_is_a_finding_that_nothing_lowers_and_settles_nothing(at: Write, written: str, name: str,
                                                                                                  says: str) -> None:
    p = at({**APP, USER: written})
    declared = not_subprocess(p).expect_missing(name)
    undeclared = sorted(each.message for each in not_subprocess(p).violations())
    for judge in (declared.check, declared.warn):
        with pytest.raises(ArchRuleError) as failed:
            judge()
        of_itself = [each for each in failed.value.violations if each.line == 0]
        assert [each.message.startswith(f"this rule's {says}") for each in of_itself] == [True], [each.message for each in of_itself]
        assert (of_itself[0].suggestion or "").startswith("Remove the declaration.") and "No waiver applies to this" in (of_itself[0].suggestion or "")
    # It settles nothing: what the rule says of the module is what it says without the declaration.
    assert sorted(each.message for each in declared.violations() if each.line != 0) == undeclared
    with pytest.warns(ArchWarning, match="Unused exclusion"):
        kept = declared.excluding(of_itself[0].message).violations()
    assert of_itself[0].message in [each.message for each in kept]


def test_a_name_under_the_one_declared_is_declared_and_one_over_it_is_not(at: Write) -> None:
    p = at({**APP, USER: "import MySQLdb.cursors\n"})
    not_subprocess(p).expect_missing("MySQLdb").check()
    not_subprocess(p).expect_missing("MySQLdb.cursors").check()
    with pytest.raises(ArchRuleError, match="is stale"):
        not_subprocess(at(APP)).expect_missing("MySQLdb.cursors").check()


def test_a_pass_by_a_declaration_says_what_it_rests_on(at: Write) -> None:
    at({**APP, USER: "import MySQLdb\nimport MySQLdb.cursors\nimport psycopg2\n"})
    pathlib.Path("arch_rules.py").write_text(textwrap.dedent('''
        from eess_py import modules, project, stdlib
        RULES = [modules(project("app")).that().reside_in("domain/**").should().not_import(stdlib())
                 .expect_missing("MySQLdb", "psycopg2").rule(id="domain/no-stdlib")]
    '''), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "--format", "json", "arch_rules.py"], capture_output=True, text=True,
                         env={**os.environ, "PYTHONPATH": ""})
    assert ran.returncode == 0, ran.stdout + ran.stderr
    said = json.loads(ran.stdout)
    notes = [note["text"] for note in said["notes"]]
    assert "`domain/no-stdlib`: a condition let an import by 3 times on what the rule declares missing: `MySQLdb` (2), `psycopg2` (1)" in notes, notes
    # A program reads it on the rule's own entry, with no words to match.
    assert [rule.get("declaredMissing") for rule in said["rules"]] == [{"MySQLdb": 2, "psycopg2": 1}], said["rules"]


#: A declared target that declares nothing, where the first review's close left a pass (the second review, B1 and S1): the
#: files beside the project's own, the target, and what the rule says of its declaration.
TARGETS: list[tuple[str, Mapping[str, str], str, str]] = [
    ("a folder with no Python at the root has the name", {"gone/readme.txt": "", "lib/__init__.py": "", "lib/gone.py": ""}, "gone",
     '.expect_missing("gone") has expired: `gone` is `gone`.'),
    ("a file under a folder nobody gave would be the whole name", {"other/app/legacy.py": ""}, "app.legacy",
     '.expect_missing("app.legacy") declares a name that the project\'s `other/app/legacy.py` bears: what the project holds is not missing'),
    ("the package over it extends its own path",
     {"pathed/__init__.py": "from pkgutil import extend_path\n\n__path__ = extend_path(__path__, __name__)\n", "more/pathed/db.py": ""}, "pathed.db",
     '.expect_missing("pathed.db") declares what cannot be missing: `pathed` is there, and what it gives as `pathed.db` is not read'),
]


@pytest.mark.parametrize(("beside", "target", "says"), [pytest.param(*row[1:], id=row[0]) for row in TARGETS])
def test_a_declared_target_declares_nothing_where_the_name_is_there_or_borne(at: Write, beside: Mapping[str, str], target: str, says: str) -> None:
    p = at({**APP, USER: "import app\n", **beside})
    rule = modules(p).that().reside_in("app/domain/**").should().not_import(modules_named(target)).expect_missing(target)
    for judge in (rule.check, rule.warn):
        with pytest.raises(ArchRuleError) as failed:
            judge()
        assert f"this rule's {says}" in [each.message for each in failed.value.violations if each.line == 0]


INSTALL = "Install the package that provides it in this environment, or correct the name"
WHERE = "where no environment that runs these rules has it"
#: What a cause of an import that nothing holds says to do (spike 1048, its third step): the condition, its targets, and what
#: follows "install it, or correct the name".
ADVICE: list[tuple[str, str, Callable[[], tuple[object, ...]], str]] = [
    ("a cell a declaration settles", "not_import", lambda: (stdlib(),), f', or declare it missing with .expect_missing("MySQLdb") {WHERE}.'),
    ("files forbidden", "not_import", lambda: (files("app/secret/**"),),
     ", or give the folder it is imported from as a root, or forbid the module by its name, where a file of the project is meant."),
    ("only third-party modules allowed", "only_import", lambda: (third_party(),),
     f', or allow it by name too (modules_named("MySQLdb")) and declare it missing with .expect_missing("MySQLdb") {WHERE}.'),
]


@pytest.mark.parametrize(("condition", "targets", "says"), [pytest.param(*row[1:], id=row[0]) for row in ADVICE])
def test_a_cause_of_an_import_that_nothing_holds_says_what_a_declaration_would_do(at: Write, condition: str,
                                                                                  targets: Callable[[], tuple[object, ...]], says: str) -> None:
    """To install the package stays first. The project imports `pytest`, which this environment holds."""
    p = at({**APP, "app/tools.py": "import pytest\n"})
    rule: ModulesRule = getattr(domain(p), condition)(*targets())
    (cause,) = [each for each in rule.violations() if each.line == 1]
    assert (cause.suggestion or "").startswith(INSTALL + says), cause.suggestion


def test_no_declaration_is_offered_where_the_environment_holds_none_of_what_the_project_imports(at: Write) -> None:
    """In neither of its forms: under `only_import(third_party())` it would be offered beside allowing the name."""
    p = at(APP)
    for rule in (not_subprocess(p), getattr(domain(p), "only_import")(third_party())):
        (cause,) = [each for each in rule.violations() if each.line == 1]
        assert (cause.suggestion or "").startswith(INSTALL + ". "), cause.suggestion


def test_a_declared_target_that_nothing_bears_is_a_guard_still(at: Write) -> None:
    """The declaration's first use: a module that went, forbidden still."""
    p = at({**APP, USER: "import app\n"})
    modules(p).that().reside_in("app/domain/**").should().not_import(modules_named("app.legacy")).expect_missing("app.legacy").check()


def test_a_declared_target_that_the_project_bears_is_contradicted(at: Write) -> None:
    """A module of the project is missing only because a root was not given: the declaration may not quiet that (the review of
    the second step, B2). The rule without it says the same of its target."""
    p = at({**APP, USER: "import app\n", "lib/gone.py": "", "app/domain/b.py": "from lib import gone\n"})
    for condition in ("not_import", "only_import"):
        names = ("gone",) if condition == "not_import" else ("app", "gone")
        rule: ModulesRule = getattr(modules(p).that().reside_in("app/domain/**").should(), condition)(modules_named(*names))
        for judge in (rule.expect_missing("gone").check, rule.expect_missing("gone").warn):
            with pytest.raises(ArchRuleError) as failed:
                judge()
            said = [each.message for each in failed.value.violations if each.line == 0]
            assert said == ["this rule's .expect_missing(\"gone\") declares a name that the project's `lib/gone.py` bears: what the project "
                            "holds is not missing"], said


#: A project whose `app/ui` imports `app/infra`.
LAYERS = {"app/ui/view.py": "from app.infra import db\n", "app/infra/db.py": "", "app/api/v2/a.py": ""}


def forbids(p: Project, *globs: str) -> ModulesRule:
    return modules(p).should().not_import(files(*globs))


def test_a_glob_that_no_file_meets_is_declared(at: Write) -> None:
    p = at(LAYERS)
    with pytest.raises(ArchRuleError, match=re.escape('Where it is meant to name nothing here, declare it with .expect_missing("app/old/**")')):
        forbids(p, "app/old/**").check()
    forbids(p, "app/old/**").expect_missing("app/old/**").check()
    modules(p).should().only_import(files("app/**", "lib/**")).expect_missing("lib/**").check()
    for others in ("app/api/v2", ["app/api/v2", "app/api/v3"]):
        forbids(p, "app/api/v1/**").expect_missing("app/api/v1/**", not_=others).check()
    # It turns nothing off.
    found, = forbids(p, "app/infra/**", "app/old/**").expect_missing("app/old/**").violations()
    assert "which the rule forbids" in found.message, found


#: A declared glob that is not as declared: the glob the rule forbids, what is declared, and what is said.
WRONG: list[tuple[str, str, str, str]] = [
    ("stale", "app/old/**", "app/odl/**", '.expect_missing("app/odl/**") is stale: the rule names "app/old/**", and not "app/odl/**"'),
    ("expired", "app/infra/**", "app/infra/**", '.expect_missing("app/infra/**") has expired: app/infra/db.py is there'),
    ("of a folder", "**/infra", "**/infra", "has expired: the folder app/infra is there, and the glob matches it and nothing in it"),
    ("near", "app/infar/**", "app/infar/**", '.expect_missing("app/infar/**") has a near name: "app/infra" is there (app/infra)'),
    ("written from another folder", "infra/**", "infra/**", '.expect_missing("infra/**") hides app/infra/db.py, which is there: a glob is read from the'),
]


@pytest.mark.parametrize(("glob", "declared", "says"), [pytest.param(*row[1:], id=row[0]) for row in WRONG])
def test_a_wrong_declaration_of_a_glob_is_lowered_by_nothing(at: Write, glob: str, declared: str, says: str) -> None:
    rule = forbids(at(LAYERS), glob).expect_missing(declared)
    message, = (each.message for each in rule.violations() if each.data.get("bypassFilters") and says in each.message)
    for judge in (rule.check, rule.warn):
        with pytest.raises(ArchRuleError) as failed:
            judge()
        assert message in [each.message for each in failed.value.violations], failed.value
    for waived in (message, silent(message)):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore", ArchWarning)
            assert message in [each.message for each in rule.excluding(waived).violations()]


#: A project whose modules are imported from `src`, and one of which is imported from `lib`.
BEHIND = {"src/shop/app.py": "from shop.legacy.db import x\n", "src/shop/legacy/db.py": "x = 1\n", "lib/kept/db.py": "",
          "kept/README.md": "What was here is in lib.\n"}


@pytest.mark.parametrize(("roots", "glob", "meant"), [
    (["src"], "shop/legacy/**", "src/shop/legacy/**"), (["src"], "shop/legacy", "src/shop/legacy/**"),
    (["src"], "shop.legacy", "src/shop/legacy/**"), (["src", "lib"], "kept/**", "lib/kept/**")])
def test_a_glob_written_from_a_source_root_is_never_a_pass(at: Write, roots: list[str], glob: str, meant: str) -> None:
    """The ban reaches nothing by such a glob, so a declaration that quieted it would pass with the banned import there."""
    at({**BEHIND, "lib/use.py": "import kept.db\n"} if "lib" in roots else BEHIND)
    p = project(script_dirs=roots)
    for rule in (forbids(p, glob), forbids(p, glob).expect_missing(glob), forbids(p, glob).expect_missing(glob, not_=meant)):
        said, = rule.violations()
        assert f"and not from `{roots[-1]}`, which modules are imported from: write '{meant}'" in said.message, said
        assert "expect_missing" not in f"{said.suggestion}", said
    found, = forbids(p, meant).violations()
    assert "which the rule forbids" in found.message, found


def test_what_is_there_is_told_with_the_declaration_that_stands(at: Write) -> None:
    at(BEHIND)
    p = project(script_dirs=["src"])
    said, = forbids(p, "legacy/**").violations()
    stands = '.expect_missing("legacy/**", not_="src/shop/legacy/**")'
    assert stands in f"{said.suggestion}" and '"src/shop/legacy/**" names src/shop/legacy/db.py' in f"{said.suggestion}", said
    missed, = forbids(p, "legacy/**").expect_missing("legacy/**").violations()
    assert stands in f"{missed.suggestion}", missed
    forbids(p, "legacy/**").expect_missing("legacy/**", not_="src/shop/legacy/**").check()
    # A rule of absence looks past it too; where the folder at the top is meant, the other is ignored.
    gone = "and not from `src`, which modules are imported from: write 'src/shop/legacy/**'; or, where what lies outside that folder is meant"
    with pytest.raises(ArchRuleError, match=re.escape(gone)):
        modules(p).that().reside_in("shop/legacy/**").should().not_exist().check()
    modules(project(script_dirs=["src"], ignore=["src/**"])).that().reside_in("shop/legacy/**").should().not_exist().check()


def test_one_place_in_braces_is_declared_as_a_glob_of_its_own(at: Write) -> None:
    p = at(LAYERS)
    half, = forbids(p, "app/api/{v2,v1}/**").violations()
    assert 'write it as a glob of its own and declare that with .expect_missing("app/api/v1/**")' in f"{half.suggestion}", half
    forbids(p, "app/api/v2/**", "app/api/v1/**").expect_missing("app/api/v1/**", not_="app/api/v2").check()


def test_what_a_near_name_says_to_write_finds_what_was_meant(at: Write) -> None:
    p = at(LAYERS)
    near, = forbids(p, "**/infar/**").expect_missing("**/infar/**").violations()
    assert (near.suggestion or "").startswith('If "**/infra/**" is meant, write it in the rule and remove the declaration.'), near
    found, = forbids(p, "**/infra/**").violations()
    assert "which the rule forbids" in found.message, found


#: A rule file with a declared glob and a declared name, and room for one that is declared wrongly.
RULES = """
from eess_py import files, modules, modules_named, project

p = project()
RULES = [
    modules(p).should().not_import(files("app/old/**")).expect_missing("app/old/**").rule(id="app/no-old"),
    modules(p).should().not_import(modules_named("MySQLdb")).expect_missing("MySQLdb").rule(id="app/no-driver"),
]
"""
WRONGLY = 'RULES.append(modules(p).should().not_import(files("app/infar/**")).expect_missing("app/infar/**").rule(id="app/no-infra"))\n'


def eess(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run([sys.executable, "-m", "eess", *args], capture_output=True, text=True, env={**os.environ, "PYTHONPATH": ""})


def test_each_command_takes_a_declaration_and_says_it(at: Write) -> None:
    at(LAYERS)
    pathlib.Path("rules.py").write_text(RULES, encoding="utf-8")
    line = "the rules declare missing: `app/old/**` (`app/no-old`); `MySQLdb` (`app/no-driver`)"
    wrote = eess("baseline", "rules.py", "--output", "known.json")
    assert (wrote.returncode, json.loads(pathlib.Path("known.json").read_text(encoding="utf-8"))["violations"]) == (0, []), wrote
    for beside in ((), ("--baseline", "known.json")):
        for form in ("terminal", "github", "json"):
            ran = eess("check", "--format", form, *beside, "rules.py")
            assert ran.returncode == 0, ran
            if form != "json":
                assert line in ran.stdout + ran.stderr, ran
                continue
            said = json.loads(ran.stdout)
            assert line in [note["text"] for note in said["notes"]], said["notes"]
            assert {rule["ruleId"]: rule["declaredMissing"] for rule in said["rules"]} == {"app/no-old": {"app/old/**": 0}, "app/no-driver": {"MySQLdb": 0}}


def test_each_run_of_one_process_says_its_own(at: Write, capsys: pytest.CaptureFixture[str]) -> None:
    at(LAYERS)
    pathlib.Path("rules.py").write_text(RULES, encoding="utf-8")
    said = []
    for _ in range(2):
        assert _cli.main(["check", "--format", "json", "rules.py"]) == 0
        said.append(json.loads(capsys.readouterr().out))
    assert len(said[0]["rules"]) == 2 and said[1]["rules"] == said[0]["rules"], said


def test_no_command_takes_a_declaration_that_is_wrong(at: Write) -> None:
    at(LAYERS)
    pathlib.Path("rules.py").write_text(RULES + WRONGLY, encoding="utf-8")
    says = 'has a near name: "app/infra" is there'
    wrote = eess("baseline", "rules.py", "--output", "known.json")
    assert wrote.returncode == 1 and says in wrote.stdout + wrote.stderr, wrote
    for form in ("terminal", "github", "json"):
        ran = eess("check", "--format", form, "rules.py")
        said = json.loads(ran.stdout)["violations"][0]["message"] if form == "json" else ran.stdout + ran.stderr
        assert ran.returncode == 1 and says in said, ran
