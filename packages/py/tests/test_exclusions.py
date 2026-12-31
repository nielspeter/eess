"""An entry of `.excluding()` that matches no finding of its rule is an error of that rule (ADR-028 clause 6, bug 1124), made in
the kernel for every dialect: at `rule.check()`, `.warn()` and `.violations()`, in pytest, and by `eess check` and `eess baseline`,
which see the whole run and take an entry that one rule of an id uses to be in use for every rule of it. `silent(pattern, reason)`
declares that an entry may match nothing."""

from __future__ import annotations

import json
import os
import pathlib
import subprocess
import sys
import textwrap

import eess_binding
import pytest

from eess_py import ArchRuleError, Pattern, Rule, SilentExclusion, files, modules, pattern, project, silent, stdlib

ID = "app/no-stdlib"
SAID = "This exclusion excludes nothing: "


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def app(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A project of two folders, each with one module that imports the standard library, run from its folder."""
    for folder, name in (("app", "a"), ("tools", "b")):
        (tmp_path / folder).mkdir()
        (tmp_path / folder / f"{name}.py").write_text("import os\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


def excluding(*entries: str | Pattern | SilentExclusion, folder: str = "app/**", rule_id: str | None = ID) -> Rule:
    rule = modules(project()).that().reside_in(folder).should().not_import(stdlib()).excluding(*entries).expect_all_excluded()
    return rule if rule_id is None else rule.rule(id=rule_id)


def said(rule: Rule) -> tuple[list[str], int]:
    """The entries `rule.check()` says exclude nothing, and how many findings it raises beside them."""
    try:
        rule.check()
    except ArchRuleError as failed:
        stale = [found.element for found in failed.violations if found.message.startswith(SAID)]
        return stale, len(failed.violations) - len(stale)
    return [], 0


def eess(app: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"}
    return subprocess.run([sys.executable, "-m", "eess", *args], cwd=app, capture_output=True, text=True, env=env)


def test_an_entry_that_matches_no_finding_fails_its_rule_at_each_terminal(app: pathlib.Path, recwarn: pytest.WarningsRecorder) -> None:
    rule = excluding("app.a", "app.gone")
    assert said(rule) == (['"app.gone"'], 0) and said(excluding("app.a")) == ([], 0)
    with pytest.raises(ArchRuleError):
        rule.warn()
    [found] = rule.violations()
    assert found.rule_id == ID and found.element == '"app.gone"'
    # Beside a finding that stays, and in a rule that finds nothing.
    assert said(excluding("app.gone")) == (['"app.gone"'], 1)
    (app / "app" / "a.py").write_text("X = 1\n", encoding="utf-8")
    assert said(excluding("app.a")) == (['"app.a"'], 0)
    assert [str(w.message) for w in recwarn if "Unused exclusion" in str(w.message)] == []


def test_the_finding_names_the_entry_as_written_and_says_what_to_do(app: pathlib.Path) -> None:
    text, held = excluding("app.a", "app.gone", pattern(r"_pb2\.py$", "i")).violations()
    assert text.message.startswith(f"{SAID}\"app.gone\" matches no finding of '{ID}'."), text.message
    assert held.element == r'pattern(r"_pb2\.py$", "i")'
    assert text.suggestion is not None and held.suggestion is not None
    for part in (
        "First see whether what the entry is for is still in the code: where it is and the rule no longer looks at it, mend what the rule selects (its `.that()`, or the "
        "folders, slices or sides it was given) and keep the entry",
        "Else take it out of this rule's exclusions, or correct it",
        "give each rule the entries it uses",
        f"If another rule shares the id '{ID}' and uses it, check the two together (one rule file under `eess check`)",
        'silent("app.gone", "<why it may match nothing here>")',
        "No waiver applies to this.",
    ):
        assert part in text.suggestion, text.suggestion
    assert "does not look at what it was written for any more: it examined 1 subject;" in text.message, text.message
    assert r'silent(pattern(r"_pb2\.py$", "i"), "<why it may match nothing here>")' in held.suggestion, held.suggestion
    [nameless] = excluding("app.a", "app.gone", rule_id=None).violations()
    assert "matches no finding of this rule" in nameless.message and "shares the id" not in (nameless.suggestion or "")


def test_an_entry_of_a_rule_that_looks_at_nothing_is_said_in_words_true_of_it(app: pathlib.Path) -> None:
    nothing = modules(project()).that().reside_in("app/**").do_not_reside_in("app/a.py").should().not_import(stdlib())
    assert nothing.expect_empty().violations() == []
    [found] = nothing.excluding("app.gone").expect_empty().violations()
    assert found.element == '"app.gone"' and "that it looks at nothing" in found.message, found.message
    assert found.suggestion is not None and "once it looks at something" in found.suggestion, found.suggestion


def test_an_entry_whose_finding_another_entry_takes_is_in_use(app: pathlib.Path) -> None:
    assert said(excluding("app.a", pattern(r"^app\.a$"))) == ([], 0)
    assert said(excluding(pattern(r"^app\.a$"), "app.a")) == ([], 0)


def test_silent_declares_with_a_reason(app: pathlib.Path) -> None:
    why = "written by the build, which not every checkout has run"
    assert said(excluding(silent("app.a", why), silent("app.gone", why), silent(pattern("gone$"), why))) == ([], 0)
    bare = excluding("app.a", silent("app.gone", " "))
    assert said(bare) == (['"app.gone"'], 0)
    [found] = bare.violations()
    assert "states no reason" in found.message and "give `silent()` the reason" in (found.suggestion or "")


def test_silent_without_a_reason_is_judged_as_any_other_entry_and_stops_no_rule(app: pathlib.Path) -> None:
    """As in TypeScript: the type asks for the reason, and a call without one runs. A rule file written for 1.x, whose `silent()` took
    none, is judged whole, so the first thing its author sees is which entries match nothing."""
    text = '''
        from eess_py import modules, project, silent, stdlib
        RULES = [
            modules(project()).that().reside_in("app/**").should().not_import(stdlib()).excluding({}).expect_all_excluded().rule(id="app/no-stdlib"),
            modules(project()).that().reside_in("tools/**").should().not_import(stdlib()).rule(id="tools/no-stdlib"),
        ]
    '''

    def ran(entries: str) -> list[tuple[str, str]]:
        (app / "arch_rules.py").write_text(textwrap.dedent(text).replace("{}", entries), encoding="utf-8")
        done = eess(app, "check", "--format", "json", "arch_rules.py")
        assert done.returncode == 1, done.stdout + done.stderr
        return [(v["ruleId"], v["element"]) for v in json.loads(done.stdout)["violations"]]

    other = ("tools/no-stdlib", "tools.b")
    # In use: green without a reason, and the other rule of the file is judged.
    assert ran('silent("app.a")') == [other]
    # Dead: a finding of its own, and the other rule is judged beside it.
    assert ran('silent("app.a"), silent("app.gone")') == [("app/no-stdlib", '"app.gone"'), other]
    assert ran('silent("app.a"), silent("app.gone", "the build writes it")') == [other]
    [found] = excluding("app.a", silent("app.gone")).violations()  # type: ignore[call-arg]
    assert "states no reason" in found.message and "give `silent()` the reason" in (found.suggestion or ""), found


def test_a_rule_that_did_not_judge_says_nothing_of_its_list(app: pathlib.Path) -> None:
    assert said(excluding("app.a", folder="ap/**")) == ([], 1)
    undeclared = modules(project()).that().reside_in("app/**").should().not_import(stdlib()).excluding("app.a", "app.gone").rule(id=ID)
    assert said(undeclared) == ([], 1)


def test_a_list_beside_a_declaration_is_read_as_any_other(app: pathlib.Path) -> None:
    """`.expect_missing()` says that what the rule forbids is not there. It excuses no entry left over, and while it is wrong the
    rule is told of that alone."""
    def rule(target: str, declared: str) -> Rule:
        forbids = modules(project()).that().reside_in("app/**").should().not_import(files(target), stdlib()).excluding("app.a", "app.gone")
        return forbids.expect_all_excluded().expect_missing(declared).rule(id=ID)

    assert said(rule("app/old/**", "app/old/**")) == (['"app.gone"'], 0)
    assert said(rule("tools/**", "tools/**")) == ([], 1)


SHARED = '''
    from eess_py import modules, project, stdlib
    RULES = [
        modules(project()).that().reside_in(folder).should().not_import(stdlib()).excluding(*{entries}).expect_all_excluded().rule(id={ids}[at])
        for at, folder in enumerate({folders})
    ]
'''


def rules(app: pathlib.Path, entries: list[str], ids: tuple[str, str] = (ID, ID), folders: tuple[str, ...] = ("app/**", "tools/**"),
          name: str = "arch_rules.py") -> None:
    text = SHARED.replace("{entries}", repr(entries)).replace("{ids}", repr(ids)).replace("{folders}", repr(folders))
    (app / name).write_text(textwrap.dedent(text), encoding="utf-8")


def test_an_entry_that_a_rule_of_its_id_uses_is_in_use_wherever_the_whole_run_is_seen(app: pathlib.Path) -> None:
    rules(app, ["app.a", "tools.b"])
    ran = eess(app, "check", "--format", "terminal", "arch_rules.py")
    out = ran.stdout + ran.stderr
    assert ran.returncode == 0 and SAID not in out and "2 rules across 1 file · 0 failing" in out, out
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    assert ran.returncode == 0 and "could NOT be baselined" not in ran.stdout, ran.stdout + ran.stderr
    rules(app, ["app.a", "tools.b", "app.gone"])
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    found = json.loads(ran.stdout)["violations"]
    assert ran.returncode == 1 and [(v["element"], v["file"]) for v in found] == [('"app.gone"', "arch_rules.py")], found
    ran = eess(app, "baseline", "arch_rules.py", "--output", "known.json")
    assert ran.returncode == 1 and "1 exclusion(s) could NOT be baselined" in ran.stdout, ran.stdout + ran.stderr
    assert "  - arch_rules.py: app/no-stdlib: " in ran.stdout and "    Fix: First see whether what the entry is for" in ran.stdout, ran.stdout


def test_rules_of_different_ids_are_each_told_of_what_they_do_not_use(app: pathlib.Path) -> None:
    rules(app, ["app.a", "tools.b"], ids=("app/one", "app/two"))
    ran = eess(app, "check", "--format", "json", "arch_rules.py")
    found = json.loads(ran.stdout)["violations"]
    assert [(v["ruleId"], v["element"]) for v in found] == [("app/one", '"tools.b"'), ("app/two", '"app.a"')], found


@pytest.mark.parametrize("holder", ["misspelt", "a rule file that did not load", "a module half written"])
def test_none_is_said_of_an_id_of_which_a_rule_did_not_judge(app: pathlib.Path, holder: str) -> None:
    files = ["arch_rules.py"]
    if holder == "misspelt":
        rules(app, ["app.a", "tools.b"], folders=("app/**", "toolz/**"))
    elif holder == "a module half written":
        rules(app, ["app.a", "tools.b"])
        (app / "tools" / "b.py").write_text("import os\ndef half(:\n", encoding="utf-8")
    else:
        rules(app, ["app.a", "tools.b"], folders=("app/**",))
        (app / "more_rules.py").write_text("raise RuntimeError('no registry')\n", encoding="utf-8")
        files.append("more_rules.py")
    for command in (["check", "--format", "terminal", *files], ["baseline", *files, "--output", "known.json"]):
        ran = eess(app, *command)
        assert ran.returncode == 1 and SAID not in ran.stdout + ran.stderr, ran.stdout + ran.stderr


def test_pytest_fails_the_rules_test_and_names_the_entry(app: pathlib.Path) -> None:
    rules(app, ["app.a", "app.gone"], folders=("app/**",))
    (app / "test_arch.py").write_text("from arch_rules import RULES\nfrom eess_py import rules_test\n\ntest_architecture = rules_test(RULES)\n", encoding="utf-8")
    run = [sys.executable, "-m", "pytest", "-p", "no:cacheprovider", "test_arch.py"]
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "NO_COLOR": "1"}
    ran = subprocess.run(run, cwd=app, capture_output=True, text=True, env=env)
    assert ran.returncode == 1 and "1 failed" in ran.stdout, ran.stdout + ran.stderr
    assert f'{SAID}"app.gone"' in ran.stdout and "Else take it out of this rule's exclusions" in ran.stdout, ran.stdout
    rules(app, ["app.a"], folders=("app/**",))
    ran = subprocess.run(run, cwd=app, capture_output=True, text=True, env=env)
    assert ran.returncode == 0 and "1 passed" in ran.stdout, ran.stdout + ran.stderr
