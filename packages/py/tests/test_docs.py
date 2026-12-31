"""`docs/python.md` says what eess-py finds and what it does not see: each section's examples are judged by the rule the
section is named after, from the page's own rule file, and a finding stands on each line marked `# found` and on no other.
A limit that is closed turns its line red here, so the page is changed with it.

The report the README shows is the one its own rule file gives. Where eess-py says it otherwise, write it again:

    python packages/py/tests/test_docs.py
"""

import pathlib
import re
import subprocess
import sys
import tempfile
import typing

import pytest

from eess_py import calls, functions, project, rules_of
from eess_py._runtime import Terminals

REPO = pathlib.Path(__file__).resolve().parents[3]
README = REPO / "packages/py/README.md"
#: The README's report: the block that begins as every report does.
REPORT = re.compile(r"(?<=^```\n)Architecture Violation.*?(?=^```$)", re.M | re.S)
PAGE = (REPO / "docs/python.md").read_text(encoding="utf-8")
#: Each section named after a rule, with its text.
SECTIONS = dict(re.findall(r"^### `([^`\n]+)`\n(.*?)(?=^##|\Z)", PAGE, re.M | re.S))
#: A line with a finding says so in a comment, or, where the comment is what is judged, in its text.
FOUND = re.compile(r'# found\b|"found"')
#: eess-py's own rule file, which says where it is kept. The other dialects' are run by `native/ci/docs_python.py`.
RULE_FILE, = re.findall(r"^```python\n(# tools/eess/arch_rules\.py\n.*?)^```", PAGE, re.M | re.S)


def rules(folder: pathlib.Path) -> list[Terminals]:
    held: dict[str, typing.Any] = {}
    exec(compile(RULE_FILE, str(folder / "arch_rules.py"), "exec"), held)
    return rules_of(held["RULES"])


def files_of(section: str) -> dict[str, str]:
    """The section's files, each named by its block's first line."""
    blocks = re.findall(r"^```python\n(# (\S+\.py)\n.*?)^```", section, re.M | re.S)
    return {name: text for text, name in blocks}


def test_each_rule_of_the_page_has_a_section_with_something_found(tmp_path: pathlib.Path) -> None:
    assert [rule.id for rule in rules(tmp_path)] == list(SECTIONS)
    assert [name for name, section in SECTIONS.items() if not FOUND.search(section)] == []


@pytest.mark.parametrize("name", SECTIONS)
def test_a_section_says_what_its_rule_finds_and_what_it_does_not_see(
    name: str, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    written = files_of(SECTIONS[name])
    for file, text in written.items():
        (tmp_path / file).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / file).write_text(text, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    rule, = (rule for rule in rules(tmp_path) if rule.id == name)
    found = rule.violations()
    said = "\n".join(f"{each.file}:{each.line}: {each.message}" for each in found)
    marked = {(file, at) for file, text in written.items() for at, line in enumerate(text.splitlines(), 1) if FOUND.search(line)}
    assert {(str(pathlib.Path(each.file).relative_to(tmp_path)), each.line) for each in found} == marked, said


def part(heading: str) -> str:
    """A section of the page that is named after no rule."""
    return PAGE.split(f"\n### {heading}\n")[1].split("\n### ")[0]


def write(folder: pathlib.Path, texts: dict[str, str]) -> None:
    for name, text in texts.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")


def test_the_rule_of_a_call_that_an_async_function_may_not_make_finds_the_lines_the_page_marks(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    here = files_of(part("A call that a function of one kind may not make"))
    pages = here["app/pages.py"]
    write(tmp_path, {"app/pages.py": pages, "app/db.py": files_of(part("What a call is given"))["app/db.py"]})
    monkeypatch.chdir(tmp_path)
    held: dict[str, typing.Any] = {}
    exec(here["async_rules.py"], held)
    rule, = rules_of(held["RULES"])
    found = {(pathlib.Path(each.file).name, each.line) for each in rule.violations()}
    assert found == {("pages.py", at) for at, line in enumerate(pages.splitlines(), 1) if FOUND.search(line)}
    # Every form is there: three are found, and the two that are wrong to pass are said to.
    assert (len(found), pages.count("# not seen"), len(re.findall(r"^(?:async )?def ", pages, re.M))) == (3, 2, 9)


def test_a_call_that_is_not_settled_is_among_the_findings_a_duty_would_count(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Why the page says not to write "every page calls `authorize`" over the findings of a rule over `calls`."""
    page = "from app.not_generated_yet import *\n\n\ndef page():\n    authorize()\n"
    write(tmp_path, {"app/__init__.py": "", "app/auth.py": "def authorize(): ...\n", "app/page.py": page})
    monkeypatch.chdir(tmp_path)
    found = calls(project()).that().call("app.auth.authorize").should().not_exist().violations()
    assert [(each.line, "is not known" in each.message) for each in found] == [(5, True)]


def the_rule_of_a_decorator(here: dict[str, str]) -> Terminals:
    held: dict[str, typing.Any] = {}
    exec(here["decorator_rules.py"], held)
    written: list[Terminals] = rules_of(held["RULES"])
    return written[0]


def test_the_rule_that_asks_for_a_decorator_finds_the_lines_the_page_marks_and_passes_the_one_it_says_it_does(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    here = files_of(part("Ask that a function has a decorator"))
    # `web/fakes.py` is as the page says it: it hands the view back as it is.
    write(tmp_path, {**here, "web/fakes.py": "def login_required(view):\n    return view\n"})
    monkeypatch.chdir(tmp_path)
    orders = here["web/orders.py"]
    marked = [at for at, line in enumerate(orders.splitlines(), 1) if FOUND.search(line)]
    assert [each.line for each in the_rule_of_a_decorator(here).violations()] == marked
    # Every form is there: four are found, one is waived on its line, and the one that is wrong to pass is said to.
    assert (len(marked), orders.count("# eess-exclude web/login:"), orders.count("# not seen")) == (4, 1, 1)

    # What the page says of the names that eess-py follows: the other `login_required` is found under any name, and a
    # blueprint's `route` keeps the routes of that blueprint alone.
    also = "from web.fakes import login_required as signed_in\n\n\n@signed_in\ndef another(): ...\n"
    # A reader has Flask-Login installed, and this environment may not: a name of a module that is not there is not known.
    write(tmp_path, {"web/also.py": also, "flask_login.py": "def login_required(view): ...\n"})

    def having(name: str) -> list[str]:
        return [each.element for each in functions(project()).that().have_decorator(name).should().not_exist().violations()]

    assert having("web.fakes.login_required") == ["another", "drafts"]
    assert having("web.orders.orders.route") == ["every_order", "one_order", "login", "late", "drafts", "totals"]
    assert having("web.orders.returns.route") == ["every_return"]


@pytest.mark.parametrize(
    ("written", "passes"),
    [
        ("@login_required", True),
        ('@login_required\n@orders.route("/two")', False),
        ("@flask_login.login_required", True),
        ('@login_required(role="clerk")', True),
        ("", False),
        ("@signed_in", False),
        ("@guards[0]", False),
        ("@fakes.login_required", True),
    ],
)
def test_a_decorator_is_asked_for_by_its_last_name_under_the_route_as_the_pages_table_says(
    written: str, passes: bool, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    here = files_of(part("Ask that a function has a decorator"))
    write(tmp_path, {"web/one.py": f'@orders.route("/one")\n{written}\ndef one(): ...\n'})
    monkeypatch.chdir(tmp_path)
    assert [each.line for each in the_rule_of_a_decorator(here).violations()] == ([] if passes else [1])


def test_what_a_module_loads_is_found_over_all_the_modules_and_by_the_pages_own_test(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    here = files_of(PAGE.split("\n## What a module loads\n")[1].split("\n## ")[0])
    write(tmp_path, here)
    monkeypatch.chdir(tmp_path)
    held: dict[str, typing.Any] = {}
    exec(here["load_rules.py"], held)
    found = {rule.id: [(pathlib.Path(each.file).name, each.line) for each in rule.violations()] for rule in rules_of(held["RULES"])}
    assert found == {"cli/no-database": [], "app/no-database": [("totals.py", 2)]}
    # The page's own test, run as a reader runs it: red over the module that loads the database, green over the one that does not.
    run = [sys.executable, "-m", "pytest", "-v", "-p", "no:cacheprovider", "test_loads.py"]
    said = subprocess.run(run, capture_output=True, text=True, check=False).stdout
    assert dict(re.findall(r"^\S+\[(\S+)\] (PASSED|FAILED)", said, re.M)) == {"app.cli": "FAILED", "app.usage": "PASSED"}, said
    assert "AssertionError: assert 'sqlite3' not in" in said, said


def test_a_function_that_passes_an_option_on_leaves_it_out_as_the_readme_does() -> None:
    written, = re.findall(r"^```python\n(def typed\(.*?)^```", README.read_text(encoding="utf-8"), re.M | re.S)
    held: dict[str, typing.Any] = {"functions": functions}
    exec(written, held)
    left_out, given = held["typed"](project(".")), held["typed"](project("."), refuse_any=True)
    assert left_out.plan() == functions(project(".")).should().have_type_hints().plan()
    assert given.plan() == functions(project(".")).should().have_type_hints(refuse_any=True).plan() != left_out.plan()


def report(folder: pathlib.Path) -> str:
    """What `eess check` prints of the README's first rule file over the two modules it is about."""
    first, _ = rule_files()
    said, _, summary = checked(folder, {"tools/eess/arch_rules.py": first, "app/api.py": "import sqlite3\n"}).partition("\n✗ eess")
    assert said.startswith("Architecture Violation [1 of 1]\n") and summary, said
    return said.strip("\n") + "\n"


def rule_files() -> list[str]:
    """The README's rule files, each a block that says where it is kept: section 2's, and the one with a rule of the reader's own."""
    return re.findall(r"^```python\n(# tools/eess/arch_rules\.py\n.*?)^```", README.read_text(encoding="utf-8"), re.M | re.S)


def checked(folder: pathlib.Path, texts: dict[str, str], rules: str = "tools/eess/arch_rules.py") -> str:
    """What `eess check` says of a rule file of the README's in a project of these files, and the module that owns its database."""
    for name, text in {"app/db.py": "import sqlite3\n", **texts}.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text, encoding="utf-8")
    # The format of a terminal, said: on GitHub's runners the report is annotations where no format is given.
    check = [sys.executable, "-m", "eess", "check", rules, "--format", "terminal"]
    ran = subprocess.run(check, cwd=folder, capture_output=True, text=True)
    assert ran.returncode == 1, ran.stdout + ran.stderr
    return ran.stderr


def test_the_readme_shows_the_report_its_rule_file_gives(tmp_path: pathlib.Path) -> None:
    assert REPORT.findall(README.read_text(encoding="utf-8")) == [report(tmp_path)]


@pytest.mark.parametrize("pasted", ["over the first", "under the first"])
def test_the_readmes_rule_of_your_own_is_judged_where_a_reader_pastes_it(pasted: str, tmp_path: pathlib.Path) -> None:
    first, own = rule_files()
    text = files_of(README.read_text(encoding="utf-8"))["app/fetch.py"]
    said = checked(tmp_path, {"tools/eess/arch_rules.py": own if pasted == "over the first" else f"{first}\n\n{own}", "app/fetch.py": text})
    # Both rules are judged, and the reader's own finds the lines the README marks.
    assert "✗ eess — 2 rules across 1 file · 1 of 2 rules failing" in said and "Rule: api/flags — " in said, said
    marked = [str(at) for at, line in enumerate(text.splitlines(), 1) if FOUND.search(line)]
    assert re.findall(r"^  app/fetch\.py:(\d+) — ", said, re.M) == marked, said


def test_the_readmes_rules_of_what_a_call_is_given_find_the_lines_it_marks(tmp_path: pathlib.Path) -> None:
    written = files_of(README.read_text(encoding="utf-8"))
    rules, jobs = "tools/eess/call_rules.py", written["app/jobs.py"]
    store = "class Store:\n    def fetch(self, role, query): ...\n\n\nstore = Store()\n"
    # Two more that nobody can judge, which the README says in words alone.
    more = "from app.db import store\n\nstore.fetch(*[])\nstore.fetch(**{})\n"
    said = checked(tmp_path, {rules: written[rules], "app/jobs.py": jobs, "app/more.py": more, "app/db.py": store}, rules)
    assert "✗ eess — 2 rules across 1 file · 2 of 2 rules failing · 7 violations" in said, said
    assert said.count("its role comes from a `*` or a `**`: write it out") == 2, said
    assert said.count("its keywords come from a `**`: write `check=` beside it") == 1, said
    marked = [str(at) for at, line in enumerate(jobs.splitlines(), 1) if FOUND.search(line)]
    assert re.findall(r"^  app/jobs\.py:(\d+) — (?:run|store\.fetch)$", said, re.M) == marked, said
    # One version of each function: the guide's.
    guide = (REPO / "docs/python.md").read_text(encoding="utf-8")
    functions = re.findall(r"^def .*?(?=\n\n\n)", written[rules], re.M | re.S)
    assert len(functions) == 2 and all(f"{function}\n\n\n" in guide for function in functions), functions


#: The page of 2.0's errors. Its TypeScript half is run by `packages/ts/tests/docs/the-migration-to-2-0-runs.test.ts`.
MIGRATION = (REPO / "docs/migrating-to-2.0.md").read_text(encoding="utf-8")


def of_the_migration(heading: str, language: str, begins: str) -> str:
    """The one block of the section in this language that begins so."""
    section = MIGRATION.partition(f"\n## {heading}\n")[2].partition("\n## ")[0]
    blocks: list[str] = re.findall(rf"^```{language}\n(.*?)^```$", section, re.M | re.S)
    block, = [text for text in blocks if text.lstrip().startswith(begins)]
    return block


def run_in(folder: pathlib.Path, *command: str) -> tuple[int, str]:
    ran = subprocess.run([sys.executable, "-m", *command], cwd=folder, capture_output=True, text=True)
    return ran.returncode, ran.stdout + ran.stderr


def assert_said(shown: str, said: str) -> None:
    """Each line that the page shows is a line of the run, and where the page cuts it with `…`, a part of one."""
    def timed(text: str) -> str:
        return re.sub(r"\([\d.]+m?s\)", "(T)", text)
    lines = timed(said).split("\n")
    for line in filter(None, timed(shown).split("\n")):
        part = line.removesuffix("…").rstrip()
        assert any(part in run for run in lines) if line.endswith("…") else line in lines, f"the run does not say: {line}\n\n{said}"


def test_the_migration_to_2_0_shows_what_the_runs_say_and_each_way_out_is_green(tmp_path: pathlib.Path) -> None:
    looks, too_little = "What the errors look like", "The entry is right, and the rule looks at too little"
    rules = of_the_migration(looks, "python", "# arch_rules.py")
    comment, orders = of_the_migration(looks, "python", "# eess-exclude"), "from shop.service import orders\n\npage = orders\n"
    check = ("eess", "check", "arch_rules.py", "--format", "terminal")
    mypy = ("mypy", "--config-file=", "--no-incremental", "--no-error-summary", "arch_rules.py")
    reads_the_database = "from shop.db.orders import all_orders\n\nadmin = all_orders\n"
    write(tmp_path, {
        "arch_rules.py": rules,
        "shop/db/orders.py": "def all_orders() -> list[str]:\n    return []\n",
        "shop/service.py": "from shop.db.orders import all_orders\n\norders = all_orders\n",
        "shop/web/orders.py": comment + orders,
        "shop/web/report.py": "from shop.service import orders\n\nreport = orders\n",
        "shop/web/admin.py": reads_the_database,
    })
    status, said = run_in(tmp_path, *check)
    assert status == 1 and "admin" not in said
    assert_said(of_the_migration(looks, "text", "This exclusion excludes nothing: pattern("), said)
    assert run_in(tmp_path, *mypy) == (1, of_the_migration(looks, "text", "arch_rules.py:"))

    # The comment and the entry go, and `silent()` comes off.
    entry = re.compile(r"^ +\.excluding\(.*\n", re.M)
    mended = entry.sub(lambda _: of_the_migration(looks, "python", ".excluding("), rules).replace(", silent", "")
    write(tmp_path, {"arch_rules.py": mended, "shop/web/orders.py": orders})
    assert run_in(tmp_path, *mypy) == (0, "")
    assert run_in(tmp_path, *check)[0] == 0

    # The page moves a folder down, and the rule still looks at one level.
    (tmp_path / "shop/web/admin.py").unlink()
    chain = of_the_migration(too_little, "python", "modules(p)").strip()
    narrow = re.sub(r"modules\(p\).*?(?=\n    \.expect_all)", lambda _: chain, mended, flags=re.S)
    write(tmp_path, {"shop/web/admin/page.py": reads_the_database, "arch_rules.py": narrow})
    status, said = run_in(tmp_path, *check)
    assert status == 1
    assert_said(of_the_migration(too_little, "text", "Either the rule"), said)
    # Without the entry, over the same selection, nothing is said of the page that reads the database.
    write(tmp_path, {"arch_rules.py": re.sub(r"\.excluding\(.*\n +\.expect_all_excluded\(\)", "", narrow)})
    assert run_in(tmp_path, *check)[0] == 0
    write(tmp_path, {"arch_rules.py": narrow.replace("shop/web/*.py", "shop/web/**")})
    status, said = run_in(tmp_path, *check)
    assert status == 0 and "looked at 3 of the 6 Python files read" in said, said


def test_the_migrations_one_list_for_several_packages_is_green_in_one_run_and_where_it_is_declared(tmp_path: pathlib.Path) -> None:
    several = "One list for several packages"
    rules = of_the_migration(several, "python", "# all_rules.py")
    apart = rules.replace("project(name)", "project()").replace('    for name in ("api", "web")\n', "")
    declared = re.sub(r"^ +\.excluding\(.*\n", lambda _: of_the_migration(several, "python", ".excluding(silent("), apart, flags=re.M)
    write(tmp_path, {
        "all_rules.py": rules,
        "each_rules.py": apart,
        "declared_rules.py": declared.replace(", project", ", project, silent"),
        "api/worker.py": "import sqlite3\n",
        "api/main.py": "",
        "web/main.py": "",
    })
    assert run_in(tmp_path, "eess", "check", "all_rules.py")[0] == 0
    told = {file: [run_in(tmp_path / name, "eess", "check", f"../{file}")[0] for name in ("api", "web")] for file in ("each_rules.py", "declared_rules.py")}
    assert told == {"each_rules.py": [0, 1], "declared_rules.py": [0, 0]}
    (tmp_path / "api/worker.py").unlink()
    assert run_in(tmp_path, "eess", "check", "all_rules.py")[0] == 1
    assert run_in(tmp_path, "mypy", "--config-file=", "--no-incremental", "--no-error-summary", "declared_rules.py") == (0, "")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as made:
        given = report(pathlib.Path(made))
    README.write_text(REPORT.sub(lambda _: given, README.read_text(encoding="utf-8")), encoding="utf-8")
