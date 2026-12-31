"""eess-mermaid in Python (plan 0686, task 82): a rule about a class diagram, written and judged from Python. Each verdict is asked
through `rule.check()` or `rule.violations()`, as an author asks it. How every dialect's rules are held, written into their plan and
ended is the runtime's, whose tests are eess's own; that each step makes the plan TypeScript's makes is the case replay's."""

from __future__ import annotations

import json
import os
import pathlib
import pickle
import re
import subprocess
import sys
import textwrap
from typing import Any

import eess
import eess.internal
import eess_binding
import jsonschema
import pytest

import eess_mermaid
from eess_mermaid import (
    ArchConfigError,
    ArchRuleError,
    ArchWarning,
    CannotJudge,
    ConditionContext,
    Diagram,
    DiagramClass,
    EngineFault,
    Finding,
    Refused,
    _runtime,
    classes,
    define_condition,
    define_predicate,
    diagram,
    each,
    mermaid_parser,
    pattern,
    silent,
)
from eess_mermaid._steps import SPELLING

REPO = pathlib.Path(__file__).resolve().parents[4]
API: dict[str, Any] = json.loads((REPO / "native/api/eess-mermaid.json").read_text(encoding="utf-8"))
SCHEMA: dict[str, Any] = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))

#: Two repositories, one of them without the base of the other, and a service that uses each.
SHOP = """\
classDiagram
class BaseRepository {
  <<abstract>>
  +save()
}
class OrderRepository {
  <<repository>>
  +byNumber()
}
class MailRepository {
  <<repository>>
}
class OrderService {
  <<service>>
  +orders
  +place()
}
BaseRepository <|-- OrderRepository
OrderService --> OrderRepository
OrderService --> MailRepository
"""


@pytest.fixture(scope="module", autouse=True)
def library() -> None:
    assert eess_binding.available, eess_binding.why


@pytest.fixture
def folder(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> pathlib.Path:
    """A folder with a diagram in it, run from."""
    (tmp_path / "docs").mkdir()
    (tmp_path / "docs/architecture.mmd").write_text(SHOP, encoding="utf-8")
    monkeypatch.chdir(tmp_path)
    return tmp_path


# ---- a verdict ----------------------------------------------------------------------------------------------------------------------


def test_a_class_without_its_base_is_found_where_it_is_drawn(folder: pathlib.Path) -> None:
    rule = (
        classes(diagram("docs/architecture.mmd"))
        .that().have_stereotype("repository")
        .should().extend("BaseRepository")
        .rule(id="shop/repositories", because="the base saves")
    )
    with pytest.raises(ArchRuleError) as failed:
        rule.check()
    assert [(one.element, one.file, one.line, one.rule_id, one.because) for one in failed.value.violations] == [
        ("MailRepository", "docs/architecture.mmd", 10, "shop/repositories", "the base saves")]
    assert "MailRepository" in str(failed.value) and "BaseRepository" in str(failed.value)
    found = rule.violations()
    assert found == failed.value.violations and found.examined == 2
    with pytest.warns(ArchWarning, match="MailRepository"):
        rule.warn()


def test_a_diagram_is_its_text_or_its_file(folder: pathlib.Path) -> None:
    for given in (SHOP, "\n  " + SHOP, "docs/architecture.mmd", str(folder / "docs/architecture.mmd")):
        held = classes(diagram(given)).that().have_stereotype("service").should().depend_on("OrderRepository")
        held.check()
        assert held.violations() == [] and held.violations().examined == 1


def test_a_filter_selects_what_is_judged() -> None:
    every = classes(diagram(SHOP))
    for selected, names in (
        (every.that().have_stereotype("repository"), {"OrderRepository", "MailRepository"}),
        (every.that().have_name_matching(pattern("^order", "i")), {"OrderRepository", "OrderService"}),
        (every.that().have_name_starting_with("Mail"), {"MailRepository"}),
        (every.that().have_name_ending_with("Service"), {"OrderService"}),
        (every.that().have_member_named("orders"), {"OrderService"}),
        (every.that().have_method_named("save"), {"BaseRepository"}),
        (every.that().are_abstract(), {"BaseRepository"}),
        (every.that().have_at_least_one_method().and_().have_name_starting_with("Order"), {"OrderRepository", "OrderService"}),
        (every.that().have_no_members(), {"MailRepository"}),
        (every.that().extend_name("BaseRepository"), {"OrderRepository"}),
    ):
        found = selected.should().not_exist().violations()
        assert ({one.element for one in found}, found.examined) == (names, len(names)), selected.should().not_exist().plan()


def test_a_condition_finds_the_class_that_breaks_it() -> None:
    every = classes(diagram(SHOP))
    services = every.that().have_stereotype("service")
    for broken, held, names in (
        (services.should().have_stereotype("repository"), services.should().have_stereotype("service"), {"OrderService"}),
        (services.should().not_have_stereotype("service"), services.should().not_have_stereotype("repository"), {"OrderService"}),
        (services.should().depend_on("BaseRepository"), services.should().depend_on("MailRepository"), {"OrderService"}),
        (services.should().not_depend_on("MailRepository"), services.should().not_depend_on("BaseRepository"), {"OrderService"}),
        (services.should().not_depend_on_stereotype("repository"), services.should().not_depend_on_stereotype("abstract"), {"OrderService"}),
        (every.should().not_extend_stereotype("abstract"), every.should().not_extend_stereotype("service"), {"OrderRepository"}),
    ):
        assert {one.element for one in broken.violations()} == names, broken.plan()
        held.check()


def test_a_rule_about_nothing_fails() -> None:
    rule = classes(diagram(SHOP)).that().have_stereotype("controller").should().depend_on("OrderService")
    with pytest.raises(ArchRuleError, match="examined"):
        rule.check()
    rule.expect_empty().check()
    # A diagram with no class drawn in it is one of which every rule says the same.
    with pytest.raises(ArchRuleError):
        classes(diagram("classDiagram")).should().have_stereotype("service").check()


def test_an_exclusion_leaves_the_others() -> None:
    rule = classes(diagram(SHOP)).that().have_stereotype("repository").should().extend("Gone").rule(id="shop/gone")
    for one in ("MailRepository", pattern("^mail", "i"), silent("MailRepository", "only one of the diagrams has it")):
        (left,) = rule.excluding(one).violations()
        assert left.element == "OrderRepository"
    with pytest.raises(ArchRuleError, match="suppressed every one of them"):
        rule.excluding(pattern(".")).check()
    with pytest.raises(ArchRuleError, match="This exclusion excludes nothing: \"gone\" matches no finding of 'shop/gone'"):
        rule.excluding("gone").check()


# ---- the diagram --------------------------------------------------------------------------------------------------------------------


def test_a_diagram_that_does_not_parse_is_refused_where_it_is_read(folder: pathlib.Path) -> None:
    (folder / "broken.mmd").write_text("classDiagram\nclass {\n", encoding="utf-8")
    for given, said in (
        ("classDiagram\nclass {\n", "the diagram does not parse: "),
        ("broken.mmd", "the diagram in 'broken.mmd' cannot be read: "),
        ("docs", "the diagram in 'docs' cannot be read: "),
        # A path misspelt, which the engine reads as the text of a diagram.
        ("docs/architecure.mmd", "'docs/architecure.mmd' is no file from "),
        ("", "'' is no file from "),
    ):
        with pytest.raises(ArchConfigError) as refused:
            diagram(given)
        assert (refused.value.subject, refused.value.reason) == ("diagram", "diagram-not-read")
        assert str(refused.value).startswith(said), refused.value


def test_an_answer_that_says_neither_is_a_fault(monkeypatch: pytest.MonkeyPatch) -> None:
    neither: list[dict[str, object]] = [{}, {"ok": False}, {"ok": None, "errors": []}]
    for said in neither:
        monkeypatch.setattr(_runtime, "asked", lambda *a, said=said: said)
        with pytest.raises(EngineFault, match="diagram"):
            diagram(SHOP)


def test_a_rule_is_judged_on_the_diagram_as_it_is_then(folder: pathlib.Path) -> None:
    rule = classes(diagram("docs/architecture.mmd")).that().have_stereotype("service").should().depend_on("OrderRepository")
    rule.check()
    at = folder / "docs/architecture.mmd"
    at.write_text(SHOP.replace("OrderService --> OrderRepository\n", ""), encoding="utf-8")
    with pytest.raises(ArchRuleError, match="OrderService"):
        rule.check()
    at.write_text("classDiagram\nclass {\n", encoding="utf-8")
    with pytest.raises(Refused, match="the diagram does not parse"):
        rule.check()
    # What was a file is not read as a text when it is gone.
    at.unlink()
    with pytest.raises(Refused):
        rule.check()


def test_the_folder_is_the_one_a_diagram_was_read_from(folder: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    rules = [classes(diagram(given)).that().have_stereotype("repository").should().extend("BaseRepository")
             for given in ("docs/architecture.mmd", str(folder / "docs/architecture.mmd"), SHOP)]
    (folder / "elsewhere").mkdir()
    monkeypatch.chdir(folder / "elsewhere")
    for rule in rules:
        assert (len(rule.violations()), rule.violations().examined) == (1, 2)
        # Any process judges it alike: what it stands on is its text, or its path and the folder that was read from.
        assert pickle.loads(pickle.dumps(rule)).violations() == rule.violations()
    # Its path names no file from here, or another: it is written from here, as in TypeScript.
    assert [one.file for one in rules[0].violations()] == ["../docs/architecture.mmd"]
    with pytest.raises(ArchRuleError, match=r"\n  \.\./docs/architecture\.mmd:"):
        rules[0].check()


def test_a_diagram_is_what_a_rule_is_about() -> None:
    wrong: Any
    for wrong in (SHOP, None, 1):
        with pytest.raises((TypeError, ValueError)):
            classes(wrong)
    for wrong in (None, 1, pathlib.Path("docs/architecture.mmd"), [SHOP]):
        with pytest.raises(TypeError):
            diagram(wrong)


# ---- what is not judged ------------------------------------------------------------------------------------------------------------


def test_a_function_of_the_authors_reads_a_classs_fields_and_a_rule_fails_by_them(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    # Plan 0686, tasks 83 and 85: a class of a diagram is a typed record, and the engine's calls are answered.
    handed: list[DiagramClass] = []

    def stored(drawn: DiagramClass) -> bool:
        handed.append(drawn)
        return "repository" in drawn.stereotypes

    def has_methods(drawn: DiagramClass) -> bool:
        return bool(drawn.method_names) and drawn.name.endswith("Repository")

    rule = classes(diagram(SHOP)).that().satisfy(define_predicate("are stored", stored)).should().satisfy(define_condition("have methods", each(has_methods, "has none")))
    assert [(one.element, one.line, one.message) for one in rule.violations()] == [("MailRepository", 1, "has none")]
    assert [(one.name, one.stereotypes, one.method_names) for one in handed] == [
        ("BaseRepository", ("abstract",), ("save",)), ("OrderRepository", ("repository",), ("byNumber",)),
        ("MailRepository", ("repository",), ()), ("OrderService", ("service",), ("place",))]
    assert "orders" in handed[3].member_names
    with pytest.raises(ArchRuleError, match="has none"):
        rule.check()
    # A diagram read from a file: a finding of the author's names that file.
    (tmp_path / "shop.mmd").write_text(SHOP, encoding="utf-8")
    monkeypatch.chdir(tmp_path)

    def few(found: list[DiagramClass], context: ConditionContext) -> list[Finding]:
        return [Finding(rule=context["rule"], element=found[-1].name, file="shop.mmd", line=1, message=f"the last of {len(found)}")]

    [last] = classes(diagram("shop.mmd")).should().satisfy(define_condition("be few", few)).violations()
    assert (last.element, last.message) == ("OrderService", "the last of 4")
    [one, *_] = classes(diagram("shop.mmd")).should().satisfy(define_condition("be none", each(lambda drawn: False, "is one"))).violations()
    assert (one.element, pathlib.Path(one.file).name) == ("BaseRepository", "shop.mmd")


def test_an_unread_is_no_answer_here_and_refuses_the_rule() -> None:
    # The second review of pull request 453, B2: this dialect has no element that is read in part, and `Unread` raised by a function
    # was answered as "nothing known", which its engine reads as "not selected": one element left the rule, and nothing said so.
    def some(element: Any) -> bool:
        if element.name == "OrderService":
            raise eess.internal.Unread("x")
        return True

    every = classes(diagram(SHOP))
    fails: eess.Condition[Any] = define_condition("fail", each(lambda element: False, "fails"))
    for rule in (every.that().satisfy(define_predicate("p", some)).should().satisfy(fails), every.should().satisfy(define_condition("c", each(some, "fails")))):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match="raised Unread.*asked of `" + "OrderService" + "`.*so the rule judged nothing") as refused:
                judge()
            assert refused.value.reason == "author-function-raised"


def test_every_field_the_description_says_of_a_class_is_sent_and_no_other() -> None:
    # `check:api` names this test as what holds eess-mermaid's description of its element to its engine (`HELD_BY`, scripts/check-api.mjs).
    # The record is `ArchClass` there, and `DiagramClass` in Python.
    [record] = API["elements"]
    said = eess.internal.asked(_runtime.HOOK.engine.judge, _runtime._request("read", os.getcwd(), what="classes", text=SHOP), "diagram")
    sent = {field["name"] for field in record["fields"] if "host" not in field}
    assert len(said["value"]) == 4 and all(set(drawn) == sent for drawn in said["value"])
    # What TypeScript alone has of a class is its tree's node and the diagram, which are its own objects.
    assert {field["name"] for field in record["fields"] if "host" in field} == {"node", "project"}


def cannot(drawn: DiagramClass) -> bool:
    raise CannotJudge("its notes are not read")


@pytest.mark.parametrize(("test", "reason", "says"), [
    (lambda drawn: drawn.node, "author-function-raised", "raised AttributeError"),
    (lambda drawn: None, "author-function-answered-no-bool", "answered None"),
    (lambda drawn: 1, "author-function-answered-no-bool", "answered 1"),
    (lambda drawn: exit(0), "author-function-raised", "raised SystemExit"),
    # The kernel's rule over classes has no finding for what is not judged: said by name, never left out of the rule.
    (cannot, "cannot-judge-not-taken", 'raised CannotJudge\\("its notes are not read"\\)'),
])
def test_a_function_that_answers_no_bool_refuses_the_rule_and_never_passes(test: Any, reason: str, says: str) -> None:
    every = classes(diagram(SHOP))
    for rule in (every.that().satisfy(define_predicate("mine", test)).should().have_stereotype("service"),
                 every.should().satisfy(define_condition("fine", each(test, "is not")))):
        for judge in (rule.check, rule.warn, rule.violations):
            with pytest.raises(ArchConfigError, match=f"{says}.*asked of `BaseRepository`.*so the rule judged nothing") as refused:
                judge()
            assert refused.value.reason == reason
    for wrong in (lambda found, context: "none", lambda found, context: [found[0]], lambda found, context: found[9]):
        with pytest.raises(ArchConfigError, match="so the rule judged nothing"):
            every.should().satisfy(define_condition("fine", wrong)).check()  # type: ignore[arg-type]


def test_a_rule_file_that_asks_mermaids_own_parser_fails_the_run_by_name_and_the_native_grammar_judges_beside_it(tmp_path: pathlib.Path) -> None:
    # Plan 0686, task 86 (ADR-027 clause 5): the refusal fails `eess check` with its name and what to write, and a rule over a diagram
    # that eess's own grammar reads is judged in the same package, with no Node on the path.
    (tmp_path / "shop.mmd").write_text(SHOP, encoding="utf-8")
    env = {"PATH": "", "NO_COLOR": "1"}

    def check(rules: str) -> subprocess.CompletedProcess[str]:
        (tmp_path / "rules.py").write_text(textwrap.dedent(rules), encoding="utf-8")
        return subprocess.run([sys.executable, "-m", "eess", "check", "--format", "terminal", "rules.py"], cwd=tmp_path, capture_output=True, text=True, env=env)

    asked = check("""
        from eess_mermaid import classes, diagram, mermaid_parser

        PARSER = mermaid_parser()
        RULES = [classes(diagram("shop.mmd")).that().have_stereotype("repository").should().extend("BaseRepository").rule(id="shop/stored")]
        """)
    said = asked.stdout + asked.stderr
    assert asked.returncode == 1 and "mermaid_parser()" in said and "rule-kind-not-ported" in said and "only Node runs" in said, said
    assert 'write `classes(diagram("docs/a.mmd"))`' in said and "0 failing" not in said, said
    native = check("""
        from eess_mermaid import classes, diagram

        RULES = [classes(diagram("shop.mmd")).that().have_stereotype("repository").should().extend("BaseRepository").rule(id="shop/stored")]
        """)
    assert native.returncode == 1 and "MailRepository" in native.stdout + native.stderr and "1 of 1 rule failing" in native.stderr, native.stderr


def test_mermaids_own_parser_is_refused_by_name_and_starts_nothing(monkeypatch: pytest.MonkeyPatch) -> None:
    # ADR-027 clause 5: what only Node can answer fails the run here and says what to do instead, whatever a machine has installed.
    def started(*given: object, **more: object) -> None:
        raise AssertionError(f"a process was started: {given}")

    for door in ("Popen", "run"):
        monkeypatch.setattr(subprocess, door, started)
    for door in ("fork", "posix_spawn", "posix_spawnp", "system"):
        monkeypatch.setattr(os, door, started, raising=False)
    with pytest.raises(Refused, match="only Node runs") as refused:
        mermaid_parser()
    assert (refused.value.subject, refused.value.reason) == ("mermaid_parser()", "rule-kind-not-ported")
    assert 'write `classes(diagram("docs/a.mmd"))`' in str(refused.value)


# ---- its words ----------------------------------------------------------------------------------------------------------------------


def test_what_it_says_is_in_pythons_words() -> None:
    every = classes(diagram(SHOP))
    gone = every.should().extend("Gone")
    none = every.that().have_stereotype("controller")
    said = []
    for rule in (gone, gone.excluding("gone"), gone.excluding(pattern(".")), gone.expect_empty(), gone.expect_all_excluded(),
                 none.should().extend("Gone"), none.should().extend("Gone").expect_non_empty(), none.should().not_exist().expect_non_empty(),
                 every.should().not_exist(), every.should().not_depend_on_stereotype("repository")):
        with pytest.raises(ArchRuleError) as failed:
            rule.check()
        said.append(str(failed.value))
    text = "\n".join(said)
    assert ".expect_empty()" in text and ".excluding(" in text, text
    assert [name for name in SPELLING if re.search(rf"\b{name}\b", text)] == [], text


def test_a_plan_is_as_every_host_writes_it() -> None:
    schema = jsonschema.Draft202012Validator({"$ref": "#/$defs/plan-with-no-null", "$defs": SCHEMA["$defs"]})
    here = diagram(SHOP)
    rule = classes(here).that().have_name_matching(pattern("^Order")).should().not_depend_on("Gone").rule(id="a").excluding("x", silent("y", "why"))
    schema.validate(rule.plan())
    [head, *steps] = rule.plan()["chain"]
    assert head["from"] == "@nielspeter/eess-mermaid" and all("from" not in step for step in steps)
    assert isinstance(here, Diagram)


# ---- the package -------------------------------------------------------------------------------------------------------------------


def test_the_example_the_package_opens_with_is_a_rule(folder: pathlib.Path) -> None:
    example = textwrap.dedent("\n".join(line for line in (eess_mermaid.__doc__ or "").splitlines() if line.startswith("    ")))
    with pytest.raises(ArchRuleError, match="MailRepository"):
        exec(example, {})
    at = folder / "docs/architecture.mmd"
    at.write_text(SHOP + "BaseRepository <|-- MailRepository\n", encoding="utf-8")
    exec(example, {})


def test_one_dialect_is_enough_to_install() -> None:
    # Plan 0089: what a rule file needs of the kernel, its dialect hands on.
    assert {*eess.__all__} <= {*eess_mermaid.__all__} and len({*eess_mermaid.__all__}) == len(eess_mermaid.__all__)
    assert all(getattr(eess_mermaid, name) is getattr(eess, name) for name in eess.__all__)


def test_every_call_a_rule_is_written_with_is_offered() -> None:
    offered = {f["name"] for f in API["functions"] if f["role"] in ("entry", "value")}
    assert offered == {"classes", "diagram"} and all(hasattr(eess_mermaid, name) for name in offered)
