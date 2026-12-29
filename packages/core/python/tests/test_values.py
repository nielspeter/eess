"""What a rule is given (plan 0686, task 82): each value is kept as it was given and written as every host writes it, and what a
step does not take is refused at the author's line with the form to write, whether or not a type checker reads the rule. The
dialect here is a stand-in: a hook that records what it is asked and refuses a step it is told to."""

from __future__ import annotations

import inspect
import json
import pathlib
import re
import traceback
from collections.abc import Callable, Mapping
from typing import Any

import eess_binding
import pytest

import eess
from eess import (
    ArchConfigError,
    Condition,
    ConditionContext,
    Finding,
    Pattern,
    Predicate,
    and_,
    define_condition,
    define_predicate,
    not_,
    or_,
    pattern,
    silent,
)
from eess.internal import (
    FLAG,
    NUMBER,
    TEXT,
    UNSET,
    Chain,
    Dialect,
    Made,
    MadeFunction,
    OneOf,
    Shape,
    Takes,
    Value,
    Writing,
    given,
    host,
    referred,
    some,
    there,
)


class Told(Dialect):
    """A dialect whose engine refuses the steps of this name."""

    package = "@nielspeter/told"
    host = host({"noSuch": "no_such", "haveDepth": "have_depth"})

    def __init__(self, refuses: str = "") -> None:
        self.refuses, self.asked = refuses, list[Mapping[str, Any]]()

    @property
    def engine(self) -> eess_binding.Engine:
        raise AssertionError("nothing is judged here")

    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        raise AssertionError("nothing is judged here")

    sentence = request

    def refused(self, plan: Mapping[str, Any], writing: Writing) -> str | None:
        self.asked.append(plan)
        step = plan["chain"][-1]
        return f"{self.host['spelling'][step['name']]}: depth must be from 1 to 6, got {step['args'][0]}" if step["name"] == self.refuses else None


class Things(eess.Rule):
    def have_depth(self, depth: int) -> Things:
        __tracebackhide__ = True
        return self._step("haveDepth", NUMBER("depth", depth), asked=True)

    def given(self, *args: object) -> Things:
        return self._step("given", *args)


def things(hook: Dialect | None = None) -> Things:
    return Things._start(hook or Told(), "things")


def args_of(rule: Things) -> Any:
    return rule.plan()["chain"][-1]["args"]


# ---- what a step takes, and how what it does not take is refused -----------------------------------------------------

FIELD = Shape({"label": ("label", TEXT), "one_of": ("oneOf", Takes(listed=TEXT, value=eess.Pattern))}, needs=["label"])
OPTIONS = Shape({
    "depth": ("depth", NUMBER),
    "on": ("on", FLAG),
    "try_index": ("tryIndex", TEXT),
    "marks": ("marks", Takes(mapped=OneOf("open", "done"))),
    "report": ("report", OneOf("warn", raise_="throw")),
    "field": ("field", FIELD),
    "region": ("region", Takes(text=OneOf("header"), shape=Shape({"section": ("section", TEXT)}, needs=["section"]))),
    "key": ("key", Takes(called=True)),
    "names": ("names", Takes(listed=TEXT)),
})


def test_options_are_the_plans_names_and_one_left_out_is_absent() -> None:
    (plan,) = OPTIONS.given(try_index="index.md", depth=UNSET, report="raise", names=("a", "b"), field={"label": "S", "one_of": ["x"]})
    assert plan == {"tryIndex": "index.md", "report": "throw", "names": ["a", "b"], "field": {"label": "S", "oneOf": ["x"]}}
    assert OPTIONS.given(depth=UNSET, on=UNSET) == () and given(depth=("depth", UNSET)) == ()
    assert given(try_index=("tryIndex", "index.md"), depth=("depth", UNSET)) == ({"tryIndex": "index.md"},)
    assert OPTIONS.some("step", on=False) == {"on": False}
    assert there(TEXT, "name", UNSET) == () and there(TEXT, "name", "") == ("",)
    # A list keeps its order and what it holds twice, and is any sequence but a text.
    assert OPTIONS.given(names=["b", "a", "b"]) == ({"names": ["b", "a", "b"]},)
    assert Takes(listed=NUMBER)("tiers", range(1, 4)) == [1, 2, 3]
    # A dict that is the author's own keeps its keys, whatever they are.
    assert OPTIONS.given(marks={"one_of": "open"}) == ({"marks": {"one_of": "open"}},)


@pytest.mark.parametrize(("options", "says"), [
    ({"names": "a.md"}, '`names` takes a list, and was given one text: write `names=["a.md"]`'),
    ({"names": ["a", 1]}, "`names[1]` takes a text, and was given `1`"),
    ({"names": ["a", None]}, "`names[1]` is `None`, which is no value: leave it out"),
    ({"depth": "2"}, '`depth` takes a whole number, and was given "2"'),
    # `True` is an `int` in Python, and `1` is no answer to a question of yes or no.
    ({"depth": True}, "`depth` takes a whole number, and was given `True`"),
    ({"depth": 1.5}, "`depth` takes a whole number, and was given `1.5`"),
    ({"on": 1}, "`on` takes `True` or `False`, and was given `1`"),
    ({"report": "throw"}, '`report` takes "warn" or "raise", and was given "throw": write "raise"'),
    ({"report": "wrn"}, '`report` takes "warn" or "raise", and was given "wrn": write "warn"'),
    ({"marks": {"~": "opn"}}, '`marks[\'~\']` takes "open" or "done", and was given "opn": write "open"'),
    ({"marks": {"~": None}}, "`marks['~']` is `None`, which is no value: leave it out"),
    ({"marks": {1: "open"}}, "`marks` takes a dict of texts, and has the key 1"),
    ({"marks": ["~"]}, "`marks` takes a dict, and was given list"),
    ({"field": {"lable": "S"}}, "`field` has no key 'lable': write 'label'"),
    ({"field": {"label": "S", "oneOf": ["x"]}}, "`field` has no key 'oneOf': write 'one_of'"),
    ({"field": {"label": "S", "zzz": 1}}, "`field` has no key 'zzz': it takes `label` and `one_of`"),
    ({"field": {"one_of": ["x"]}}, "`field` needs 'label'"),
    ({"field": {"label": None}}, "`field['label']` is `None`, which is no value: leave the key out"),
    ({"field": {"label": 5}}, "`field.label` takes a text, and was given `5`"),
    ({"field": "S"}, '`field` takes a dict of `label` and `one_of`, and was given "S"'),
    ({"region": "footer"}, '`region` takes "header" or a dict of `section`, and was given "footer"'),
    ({"key": 3}, "`key` takes a function, and was given `3`"),
    ({"key": pattern("x")}, "`key` takes a function, and was given Pattern"),
])
def test_what_an_option_does_not_take_is_refused_with_what_it_takes(options: dict[str, object], says: str) -> None:
    with pytest.raises(TypeError) as refused:
        OPTIONS.given(**options)
    assert str(refused.value) == says


def test_a_step_that_needs_an_option_says_so_of_none() -> None:
    with pytest.raises(TypeError, match=r"^`label` is `None`, and the step needs it$"):
        FIELD.given(label=None, one_of=["x"])
    with pytest.raises(TypeError, match=r"^mark\(\) takes at least one of label, one_of, by name$"):
        Shape({"label": ("label", TEXT), "one_of": ("oneOf", TEXT)}).some("mark", label=UNSET, one_of=UNSET)


def test_none_is_given_and_is_no_value() -> None:
    """Whatever a rule's options are read by: a computed one that was lost is never one left out (ADR-009, ADR-027 clause 4)."""
    read: list[Callable[[], object]] = [
        lambda: OPTIONS.given(depth=None, on=True), lambda: OPTIONS.some("mark", depth=None), lambda: there(NUMBER, "depth", None),
        lambda: given(depth=("haveDepth", None)), lambda: some("mark", depth=("haveDepth", None), on=("on", True))]
    for each in read:
        with pytest.raises(TypeError, match=r"^`depth` is `None`, which is no value: leave it out, or give it one$"):
            each()


def test_an_option_of_the_kernels_own_is_read_as_a_dialects() -> None:
    lost: Any = None
    rule = things().have_depth(2)
    written: list[tuple[str, Callable[[], object]]] = [
        ("flags", lambda: pattern("a", lost)), ("flags", lambda: eess.Pattern("a", lost)), ("id", lambda: rule.rule(because="why", id=lost)),
        ("because", lambda: rule.rule(id="a/b", because=lost)), ("format", lambda: rule.check(format=lost)), ("format", lambda: rule.warn(format=lost))]
    for name, write in written:
        with pytest.raises(TypeError, match=f"^`{name}` is `None`, which is no value: leave it out, or give it one$"):
            write()
    with pytest.raises(ValueError, match="never as null"):  # what a dialect's own code puts in a plan, where it is no option
        Made("project", ({"root": None},)).chain()
    assert pattern("a").in_plan() == pattern("a", "").in_plan() == {"regex": "a", "flags": ""}


def test_a_signature_says_that_an_option_can_be_left_out() -> None:
    assert str(inspect.signature(pattern)) == "(text: 'str', flags: 'str' = <not given>) -> 'Pattern'"


def test_a_pattern_of_res_is_refused_with_the_pattern_to_write() -> None:
    with pytest.raises(TypeError, match=r'write `pattern\(r"a\\\.b", "i"\)`'):
        Takes(value=eess.Pattern, text=True)("name", re.compile(r"a\.b", re.I))
    with pytest.raises(TypeError, match=r"^`label` takes a text, and was given Pattern$"):
        TEXT("label", re.compile("a"))


# ---- a rule keeps what it is given ------------------------------------------------------------------------------------


def test_a_rule_keeps_each_value_it_was_given_wherever_it_stands() -> None:
    corpus = Value(Made("corpus", ("a",), "@nielspeter/told"))
    key = str.lower
    rule = things().given(corpus, *Shape({"in": ("in", Takes(shape=Shape({"of": ("of", Takes(value=Value))})))}).given(**{"in": {"of": corpus}}),
                          Takes(called=True)("key", key))
    held = rule._steps[-1][1]
    assert held[0] is corpus and held[1]["in"]["of"] is corpus and held[2].call is key


def test_what_the_author_changes_afterwards_is_not_in_the_rule() -> None:
    names = ["a"]
    field: dict[str, object] = {"label": "S", "one_of": names}
    rule = things().given(*OPTIONS.given(field=field, names=names))
    names.append("b")
    field["label"] = "T"
    assert args_of(rule) == [{"field": {"label": "S", "oneOf": ["a"]}, "names": ["a"]}]


def test_the_functions_and_the_elements_of_a_plan_are_numbered_in_its_order() -> None:
    mine: list[Callable[[Any], Any]] = [lambda x: 1, lambda x: 2, lambda x: 3]
    called = Takes(called=True)
    rule = (things()
            .given(called("a", mine[0]), [called("b", mine[1])])
            .given(define_predicate("is mine", mine[2]), Takes(listed=referred)("records", ["r", {"key": 1}])))
    writing = Writing()
    first, second = rule._chain(writing)[1:]
    assert first["args"] == [{"host": 0, "as": "function", "description": ""}, [{"host": 1, "as": "function", "description": ""}]]
    assert second["args"] == [{"host": 2, "as": "predicate", "description": "is mine"}, [{"$host": 0}, {"$host": 1}]]
    assert writing.functions == mine and writing.values == ["r", {"key": 1}]
    # Each writing of the plan numbers them afresh, so a rule judged twice has one plan.
    assert rule.plan() == rule.plan()


def test_the_kernels_values_are_written_as_its_calls() -> None:
    has, is_ = define_predicate("has", bool), define_predicate("is", bool)
    kernel = "@nielspeter/eess"

    def host(number: int, description: str) -> dict[str, Any]:
        return {"host": number, "as": "predicate", "description": description}

    assert args_of(things().given(and_(has, or_(is_, not_(has))))) == [{"chain": [{"name": "and", "from": kernel, "args": [
        host(0, "has"),
        {"chain": [{"name": "or", "from": kernel, "args": [
            host(1, "is"), {"chain": [{"name": "not", "from": kernel, "args": [host(2, "has")]}]}]}]},
    ]}]}]
    assert args_of(things().given(define_condition("holds", lambda found, context: []))) == [{"host": 0, "as": "condition", "description": "holds"}]
    assert args_of(things().excluding("a", pattern("b", "i"), silent("c", "why"))) == [
        "a", {"regex": "b", "flags": "i"}, {"chain": [{"name": "silent", "from": kernel, "args": ["c", "why"]}]}]
    # With no reason, which its type asks for, the plan has none, and the engine tells its author (ADR-028 clause 6).
    assert args_of(things().excluding(silent("c"))) == [{"chain": [{"name": "silent", "from": kernel, "args": ["c"]}]}]  # type: ignore[call-arg]


# What no plan that a dialect replays has of the kernel's (`scripts/api/not-replayed.json`): each, by the name it has there, as a rule is
# given it, and the step or the value its plan has.
def _side(label: str) -> eess.SelectionDict[str]:
    return {"elements": [label], "label": label, "identify": lambda name: {"name": name}}


def _corresponding() -> eess.Correspondence[str, str]:
    return eess.correspondence(left=_side("l"), right=_side("r"))


def _function(number: int) -> dict[str, Any]:
    return {"host": number, "as": "function", "description": ""}


NOT_REPLAYED: dict[str, tuple[Callable[[Things], Chain], dict[str, Any]]] = {
    # The kernel's own rule: its two sides, each element named and none copied, and each function of the author's by its number.
    "correspondence": (lambda rule: eess.correspondence(left=_side("l"), right=_side("r"), key_by=str, match_by=lambda l, r: l == r, suggest={"left": lambda info, other: "x"}), {
        "name": "correspondence", "from": "@nielspeter/eess", "args": [{
            "left": {"elements": [{"$host": 0}], "label": "l", "identify": _function(0)},
            "right": {"elements": [{"$host": 1}], "label": "r", "identify": _function(1)},
            "keyBy": _function(2), "matchBy": _function(3), "suggest": {"left": _function(4)}}]}),
    "CorrespondenceBuilder.should": (lambda rule: _corresponding().should(), {"name": "should", "args": []}),
    "CorrespondenceBuilder.andShould": (lambda rule: _corresponding().be_complete().and_should(), {"name": "andShould", "args": []}),
    "CorrespondenceBuilder.beComplete": (lambda rule: _corresponding().be_complete(direction="left-to-right"), {
        "name": "beComplete", "args": [{"direction": "left-to-right"}]}),
    "CorrespondenceBuilder.preserveRelations": (lambda rule: _corresponding().preserve_relations(left=lambda l: [l], right=lambda r: [r], direction="both"), {
        "name": "preserveRelations", "args": [{"left": _function(2), "right": _function(3), "direction": "both"}]}),
    "TerminalBuilder.because": (lambda rule: rule.because("why"), {"name": "because", "args": ["why"]}),
    "TerminalBuilder.expectNonEmpty": (lambda rule: rule.expect_non_empty(), {"name": "expectNonEmpty", "args": []}),
    "TerminalBuilder.expectAllExcluded": (lambda rule: rule.expect_all_excluded(), {"name": "expectAllExcluded", "args": []}),
    "TerminalBuilder.rule docs": (lambda rule: rule.rule(docs="there"), {"name": "rule", "args": [{"docs": "there"}]}),
    "TerminalBuilder.rule imperative": (lambda rule: rule.rule(imperative="Do so."), {"name": "rule", "args": [{"imperative": "Do so."}]}),
    "silent": (lambda rule: rule.excluding(silent("c", "why")), {"name": "excluding", "args": [
        {"chain": [{"name": "silent", "from": "@nielspeter/eess", "args": ["c", "why"]}]}]}),
    "definePredicate": (lambda rule: rule.given(define_predicate("has", bool)), {"name": "given", "args": [
        {"host": 0, "as": "predicate", "description": "has"}]}),
    "defineCondition": (lambda rule: rule.given(define_condition("holds", lambda found, context: [])), {"name": "given", "args": [
        {"host": 0, "as": "condition", "description": "holds"}]}),
}


@pytest.mark.parametrize("name", NOT_REPLAYED)
def test_what_no_replayed_plan_has_of_the_kernels_is_written_as_typescripts(name: str) -> None:
    write, step = NOT_REPLAYED[name]
    assert write(things())._chain()[-1] == step


def test_each_that_no_plan_has_and_python_offers_is_written_here() -> None:
    listed = json.loads((pathlib.Path(__file__).resolve().parents[4] / "scripts/api/not-replayed.json").read_text(encoding="utf-8"))["python"]["kernel"]

    def snake(name: str) -> str:
        return re.sub(r"(?=[A-Z])", "_", name).lower()

    def offered(name: str) -> bool:
        call, _, option = name.partition(" ")
        owner, _, method = call.rpartition(".")
        owners: dict[str, tuple[object, ...]] = {"": (eess,), "TerminalBuilder": (eess.Rule,), "CorrespondenceBuilder": (
            eess.Correspondence, eess.CorrespondenceConditions, eess.CorrespondenceRule)}
        made = next((found for of in owners.get(owner, ()) if (found := getattr(of, snake(method), None)) is not None), None)
        return made is not None and (not option or snake(option) in inspect.signature(made).parameters)

    assert {name for name in [*listed["calls"], *listed["options"]] if offered(name)} == set(NOT_REPLAYED)


def test_a_dialect_whose_engine_selects_nothing_refuses_a_selection_by_name() -> None:
    # `select()` is offered by a dialect's generated builder; the runtime's half of it refuses where the dialect has no engine to
    # ask, and never hands back a side of nothing.
    with pytest.raises(eess.Refused, match="selects no elements") as refused:
        things()._selected({"label": "thing", "identify": len})
    assert refused.value.reason == "rule-kind-not-ported"


def test_what_is_no_predicate_is_refused_where_it_is_given() -> None:
    wrong: Any
    # A function by itself is what an author writes first: it has no sentence for the rule, so it is told how to give it one.
    with pytest.raises(TypeError, match=r'takes a `Predicate`, and was given a function: write `define_predicate\("what it says", …\)`$'):
        not_(lambda each: True)  # type: ignore[arg-type]
    for wrong in (lambda x: True, "x", define_condition("c", lambda found, context: [])):
        with pytest.raises(TypeError, match=r"^`predicate` takes a `Predicate`, and was given "):
            not_(wrong)
    with pytest.raises(TypeError, match="missing 1 required positional argument"):
        and_()  # type: ignore[call-arg]
    for described, test in ((3, bool), ("x", 3), ("x", pattern("x"))):
        wrong = (described, test)
        with pytest.raises(TypeError, match=r"^define_predicate\(\) takes what it is called in the rule's sentence, a text, and then the function$"):
            define_predicate(*wrong)


def test_a_function_that_makes_a_predicate_is_to_be_called() -> None:
    def are_mine() -> Predicate[object]:
        return define_predicate("mine", bool)

    def in_folder(folder: str) -> Predicate[object]:
        return define_predicate(folder, bool)

    def told() -> bool:
        return True

    def holds(found: list[object], context: ConditionContext) -> list[Finding]:
        return []

    wrong: Any
    # What an author gave without calling it is one already, so `define_predicate()` around it would be a rule that judges nothing.
    for wrong, write in ((are_mine, "are_mine()"), (in_folder, "in_folder(…)"), (told, "told()")):
        with pytest.raises(TypeError) as refused:
            not_(wrong)
        assert str(refused.value) == f"`predicate` takes a `Predicate`, and was given a function: write `{write}`"
        with pytest.raises(TypeError) as refused:
            define_predicate("it is", wrong)
        assert str(refused.value) == (f"define_predicate() takes a function that is given what the rule judges, which `{wrong.__name__}` "
                                      f"is not: write `{write}`")
    # One that makes the other kind is not to be called there: its call would be refused as well.
    with pytest.raises(TypeError, match=r"^`condition` takes a `Condition`, and was given a function that makes a `Predicate`$"):
        Takes(value=Condition)("condition", are_mine)
    # One that is given the elements is what the two take; a class or a function with no signature to read is taken for one.
    for wrong in (holds, bool):
        with pytest.raises(TypeError, match=r'write `define_condition\("what it says", …\)`$'):
            Takes(value=Condition)("condition", wrong)
    assert define_condition("holds", holds) and define_predicate("true", bool)


def test_a_list_of_what_is_asked_for_that_came_out_empty_is_refused() -> None:
    for takes, empty in ((Takes(listed=TEXT, filled=True), []), (Takes(mapped=TEXT, filled=True), {})):
        with pytest.raises(TypeError, match=r'^`columns` is empty, so it asks for nothing: name one at least, and where any will do, `pattern\("\."\)`$'):
            takes("columns", empty)
    assert Takes(listed=TEXT, filled=True)("columns", ["a"]) == ["a"] and Takes(listed=TEXT)("aliases", []) == []


def test_a_text_where_a_pattern_stands_is_told_the_pattern_to_write() -> None:
    for text, write in (("^ADR", 'pattern(r"^ADR")'), (r"\d", r'pattern(r"\d")'), ('say "x"', """pattern('say "x"')""")):
        with pytest.raises(TypeError) as refused:
            Takes(value=Pattern)("pattern", text)
        assert str(refused.value) == f"`pattern` takes a `Pattern`, and was given {json.dumps(text)}: write `{write}`"
    with pytest.raises(TypeError, match=r"^`columns\[1\]` takes a `Pattern`, and was given \"x\": write `pattern\(r\"x\"\)`$"):
        Takes(listed=Takes(value=Pattern))("columns", [pattern("a"), "x"])


def test_a_function_the_engine_answers_is_not_called_from_python() -> None:
    longest = MadeFunction("longestOf", (["a"],), "@nielspeter/told")
    assert args_of(things().given(Takes(called=True)("value", longest))) == [{"chain": [{"name": "longestOf", "from": "@nielspeter/told", "args": [["a"]]}]}]
    with pytest.raises(ArchConfigError) as refused:
        longest("abc")
    assert refused.value.reason == "not-called-here"


# ---- what the engine refuses of a step is refused where it is written --------------------------------------------------


def test_what_the_engine_refuses_of_a_step_is_said_at_the_authors_line_in_pythons_names() -> None:
    hook = Told(refuses="haveDepth")
    rule = things(hook)
    with pytest.raises(ArchConfigError) as refused:
        rule.have_depth(9)  # the author's line
    assert str(refused.value) == "have_depth: depth must be from 1 to 6, got 9"
    assert (refused.value.reason, refused.value.subject) == ("step-not-taken", "have_depth")
    shown = [f for f in traceback.extract_tb(refused.value.__traceback__) if f.filename == __file__]
    assert shown[0].line == "rule.have_depth(9)  # the author's line"
    # The engine is asked of this step alone: the builder says which (`asked`), and asks nothing of the others.
    assert [plan["chain"][-1]["name"] for plan in hook.asked] == ["haveDepth"]
    hook = Told()
    assert args_of(Things._start(hook, "haveDepth", 2, asked=True).given(3)) == [3] and len(hook.asked) == 1


def test_a_function_of_a_dialects_is_asked_of_its_engine_as_a_step_is() -> None:
    hook = Told(refuses="noSuch")
    made = Made("fine", (1,), hook.package)
    assert hook.taken(made) is made
    with pytest.raises(ArchConfigError, match=r"^no_such: depth must be from 1 to 6, got 9$"):
        hook.taken(Made("noSuch", (9,), hook.package))


def test_a_dialect_that_asks_nothing_refuses_nothing() -> None:
    class Quiet(Told):
        refused = Dialect.refused

    assert json.loads(json.dumps(things(Quiet()).have_depth(9).plan()))["chain"][-1]["args"] == [9]


def test_every_rule_is_one_of_the_kernels() -> None:
    assert issubclass(Things, eess.Rule) and isinstance(things(), Chain)
    assert things().rule(id="a").id == "a"
    with pytest.raises(TypeError, match=r"^`because` takes a text, and was given `5`$"):
        things().rule(because=5)  # type: ignore[call-overload]
