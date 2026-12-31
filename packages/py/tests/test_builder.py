"""eess-py's generated builder (plan 0686, task 81; ADR-027 clauses 2 to 4): its description is the
engine's step list, it writes every plan the recorded rule cases hold, and the nine rules of the plan's
"Done" validate against the schema and are judged by the engine."""

from __future__ import annotations

import inspect
import json
import keyword
import pathlib
from collections.abc import Callable
from itertools import dropwhile
from typing import Any

import eess_binding
import jsonschema
import pytest

import eess
import eess_py
from eess import internal
from eess_py import (
    calls,
    classes,
    comments,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    pattern,
    project,
    references,
    variables,
)
from eess_py import _runtime
from eess_py._runtime import Chain, Made, Project, Terminals

REPO = pathlib.Path(__file__).resolve().parents[3]
API = json.loads((REPO / "native/api/eess-py.json").read_text(encoding="utf-8"))
KERNEL = json.loads((REPO / "native/api/kernel.json").read_text(encoding="utf-8"))
STEPS = json.loads((REPO / "native/crates/eess-py-native/steps.json").read_text(encoding="utf-8"))
SCHEMA = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))


def canonical(value: Any) -> str:
    """ADR-027 clause 4: plans are equal by canonical JSON, key order aside."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def snake(name: str) -> str:
    out = "".join("_" + c.lower() if c.isupper() else c for c in name)
    return out + "_" if out in ("and",) else out


# ---- the description is the engine's step list ----------------------------------------------------------------------


def args_of(params: list[dict[str, Any]]) -> Any:
    """A step's parameters in `steps.json`'s words for the arguments it takes."""
    if not params:
        return "none"
    if {"names": "missing"} in [p["type"] for p in params]:
        # Texts, and `not`: what the engine reads together, and refuses where there are several texts and a `not`. A rule about
        # classes imports nothing, so `classes()` offers no `not`.
        one, rest, *options = params
        assert one["type"] == rest["type"] and rest["rest"] is True, params
        assert [(p["by"], [(o["name"], o["optional"]) for o in p["type"]["options"]]) for p in options] in ([], [("keyword", [("not", True)])]), params
        return "missing"
    *first, param = params
    kind = param["type"]
    # One and then the rest of them: at least one, as the engine reads each (`plan.rs`; plan 0686, task 60).
    assert [p["type"] for p in first] == ([kind] if param.get("rest") else []) and "rest" not in str(first), params
    if "options" in kind:
        assert (param["by"], param["optional"]) == ("keyword", True) and all(o["optional"] for o in kind["options"]), param
        subjects = [{"subjects": o["subjects"]} if "subjects" in o else {} for o in kind["options"]]
        return {"options": [{"name": o["name"], "takes": takes_of(o["type"]), **s} for o, s in zip(kind["options"], subjects)]}
    if "value" in kind:
        # A function of the author's: a predicate where the step is a filter, a condition where it is one.
        return "written"
    if "names" in kind or "made" in kind:
        assert param["rest"] is True, param
        return {"names": kind["names"]} if "names" in kind else {"madeValues": kind["made"]}
    return takes_of(kind)


def takes_of(kind: dict[str, Any]) -> Any:
    # An option of names is a list of them, in the engine's table and in the builder.
    return kind["is"] if set(kind) == {"is"} else kind.get("list", kind)


def test_the_description_is_plan_rs_step_list() -> None:
    # `steps.json` is `plan.rs`'s `STEPS` as data, held equal by the crate's own test; this holds the description to it.
    # A step is its name and its kind: `satisfy` is a filter and a condition, by what it is given.
    described: dict[tuple[str, str], dict[str, Any]] = {}
    shared, _ = kernel_steps()
    for cls in API["classes"]:
        for method in cls["methods"]:
            if method["name"] in shared or method.get("runtime"):
                continue
            args = args_of(method["params"])
            seen = described.setdefault((method["name"], method["kind"]), {"args": args, "subjects": []})
            assert canonical(seen["args"]) == canonical(args), method["name"]
            if cls["subject"] not in seen["subjects"]:
                seen["subjects"].append(cls["subject"])
    engine = {(s["name"], s["kind"]): {"args": s["args"], "subjects": sorted(s["subjects"])} for s in STEPS["steps"]}
    assert len(engine) == len(STEPS["steps"])
    assert {k: {**v, "subjects": sorted(v["subjects"])} for k, v in described.items()} == engine
    assert API["subjects"] == STEPS["subjects"] == [f["name"] for f in API["functions"] if f["role"] == "entry"]
    takes = {"glob": "globs", "moduleName": "moduleNames", "none": "none"}
    made = [f for f in API["functions"] if f["returns"] == {"runtime": "Made"}]
    values = [{"name": f["name"], "args": takes[args_of(f["params"])]} for f in made]
    assert values == STEPS["values"]
    (entry,) = [f for f in API["functions"] if f["name"] == "project"]
    assert [p["name"] for p in entry["params"] if p.get("inPlan", True)] == [o["name"] for o in STEPS["project"]["args"]["options"]]


def test_what_the_runtime_writes_by_hand_is_in_the_description() -> None:
    # ADR-027 clause 2: a shape written in the runtime is still listed in the description, under its name.
    (rule,) = [cls for cls in API["classes"] if cls.get("runtime") == "Terminals"]
    listed = {m["name"]: (m["role"], [p["name"] for p in m["params"]], m["returns"]) for m in rule["methods"] if m.get("runtime")}
    written = {
        name: ("terminal", [p for p in inspect.signature(f).parameters if p != "self"], returns_of(f))
        for name, f in {**vars(internal.Terminals), **vars(Terminals)}.items()
        # What the runner and the pytest plugin ask of a rule, which no author calls.
        if inspect.isfunction(f) and not name.startswith("_") and name not in ("plan", "request")
    }
    assert listed == written
    assert not [m["name"] for cls in API["classes"] if cls is not rule for m in cls["methods"] if m.get("runtime")]


def returns_of(f: Callable[..., Any]) -> dict[str, str]:
    returns = inspect.signature(f).return_annotation
    return {"is": "nothing"} if returns == "None" else {"runtime": returns}


def test_every_step_has_its_method_on_each_subject_it_applies_to() -> None:
    for step in STEPS["steps"]:
        for subject in step["subjects"]:
            kind = {"filter": "Filters", "condition": "Conditions", "declaration": "Rule"}[step["kind"]]
            cls = getattr(eess_py, subject[0].upper() + subject[1:] + kind)
            assert callable(getattr(cls, snake(step["name"]), None)), (subject, step["name"])


# ---- the builder writes every recorded plan ------------------------------------------------------------------------


MADE: dict[str, Callable[..., Made]] = {
    "files": eess_py.files, "modulesNamed": eess_py.modules_named, "stdlib": eess_py.stdlib, "thirdParty": eess_py.third_party,
}


def test_the_one_thing_a_step_takes_is_written_by_its_place() -> None:
    # The word for it is then no part of what an author writes, and may be mended.
    asked = 0
    for made in API["classes"]:
        for step in made["methods"]:
            if step["role"] == "step" and len(step["params"]) == 1 and "options" not in step["params"][0]["type"]:
                _, param = inspect.signature(getattr(getattr(eess_py, made["name"]), snake(step["name"]))).parameters.values()
                assert param.kind is inspect.Parameter.POSITIONAL_ONLY, (made["name"], step["name"])
                asked += 1
    assert asked > 0
    with pytest.raises(TypeError, match="positional-only"):
        classes(project()).that().have_name_matching(pattern=pattern("Order$"))  # type: ignore[call-arg]


def rebuilt(plan: dict[str, Any]) -> Chain:
    """A recorded plan written again with the builder, step by step, as an author would write it."""
    if "null" in json.dumps(plan):
        raise ValueError("a plan with a value given as null: the builder leaves an absent value out (ADR-027 clause 4)")
    head, *rest = plan["chain"]
    (given,) = head["args"]
    (project_step,) = given["chain"]
    options = project_step["args"][0] if project_step["args"] else {}
    p = project(**{snake(name): value for name, value in options.items()})
    chain: Any = getattr(eess_py, snake(head["name"]))(p)
    for step in rest:
        args: list[Any] = []
        kwargs: dict[str, Any] = {}
        for arg in step["args"]:
            if isinstance(arg, dict) and "chain" in arg:
                (made,) = arg["chain"]
                if made["name"] not in MADE:
                    raise ValueError(f"no function of the builder makes `{made['name']}()`")
                args.append(MADE[made["name"]](*made["args"]))
            elif isinstance(arg, dict) and "regex" in arg:
                args.append(eess_py.pattern(arg["regex"], *([arg["flags"]] if arg["flags"] else [])))
            elif isinstance(arg, dict):
                # A name that is a word of Python's is written with an underscore after it (`not_`).
                kwargs.update({snake(k) + "_" * keyword.iskeyword(snake(k)): v for k, v in arg.items()})
            else:
                args.append(arg)
        chain = getattr(chain, snake(step["name"]))(*args, **kwargs)
    assert isinstance(chain, Chain)
    return chain


def recorded_plans() -> list[tuple[str, dict[str, Any]]]:
    out = []
    for file in sorted((REPO / "native/conformance/cases/py-rules").glob("*/rules.json")):
        for rule in json.loads(file.read_text(encoding="utf-8"))["rules"]:
            if isinstance(rule.get("plan"), dict):
                out.append((f"{file.parent.name}: {rule['name']}", rule["plan"]))
    return out


#: The recorded plans the builder cannot write, each pinned by name: the exception the builder raises (a step
#: its class does not offer, a signature it does not have, a value it never writes), a word of its message, and
#: why. Anything else a plan raises is a failure of this test, never an excuse.
NOT_OFFERED, NO_SIGNATURE, NEVER_WRITTEN = AttributeError, TypeError, ValueError
#: What the engine refuses, does not judge, or reads as asserting nothing: the builder's types keep an author out.
REFUSED: dict[str, tuple[type[Exception], str, str]] = {
    "absence: an absence before should": (NOT_OFFERED, "not_exist", "a condition before should()"),
    "calls: no name given": (NO_SIGNATURE, "not_call", "not_call() with no name"),
    "calls: a condition of another subject": (NOT_OFFERED, "not_read", "a condition of references(), on calls()"),
    "classes: a filter after should narrows, and asserts nothing": (NOT_OFFERED, "reside_in", "a filter after should(): asserts nothing"),
    "classes: a name asked beside a filter written after should": (NOT_OFFERED, "reside_in", "a filter after should(): asserts nothing"),
    "comments: a reason asked of what is no comment": (NOT_OFFERED, "have_a_reason", "a condition of comments(), on modules()"),
    "cycles: an option it does not read": (NO_SIGNATURE, "only", "an option be_free_of_cycles() does not take"),
    "filters: a filter after should, by name": (NOT_OFFERED, "are_async", "a filter after should(): asserts nothing"),
    "filters: methods of variables": (NOT_OFFERED, "are_methods", "a filter of functions(), on variables()"),
    "filters: a selection beside a dead exclusion, declared empty": (NOT_OFFERED, "expect_empty", "a selection the engine refuses"),
    "handlers: silent or not, asked of what is no handler": (NOT_OFFERED, "not_be_silent", "a condition of except_handlers(), on functions()"),
    "handlers: broad, asked of what is no handler": (NOT_OFFERED, "catch_broadly", "a filter of except_handlers(), on calls()"),
    "hints: a filter after should": (NOT_OFFERED, "reside_in", "a filter after should(): asserts nothing"),
    "hints: a condition before should": (NOT_OFFERED, "have_type_hints", "a condition before should()"),
    "hints: a condition before should, and one after": (NOT_OFFERED, "have_type_hints", "a condition before should()"),
    "hints: a condition after a second that": (NOT_OFFERED, "that", "that() after a condition"),
    "hints: an option the step does not read": (NO_SIGNATURE, "public", "an option have_type_hints() does not take"),
    "hints: an option given as null": (NEVER_WRITTEN, "null", "a value given as null: the builder leaves it out"),
    "imports: files with no glob": (NO_SIGNATURE, "files", "files() with no glob"),
    "imports: no target": (NO_SIGNATURE, "not_import", "not_import() with no target"),
    "imports: a target made by another factory": (NEVER_WRITTEN, "folders", "a target no function of eess-py makes"),
    "imports: the standard library given a name": (NO_SIGNATURE, "stdlib", "stdlib() takes nothing"),
    "imports: not imports, before should": (NOT_OFFERED, "not_import", "a condition before should()"),
    "shape: a filter after should": (NOT_OFFERED, "reside_in", "a filter after should(): asserts nothing"),
    "shape: a filter after should, then that": (NOT_OFFERED, "that", "that() after should(): asserts nothing"),
    "shape: a condition not judged yet": (NOT_OFFERED, "satisfy", "satisfy(): a caller's condition, a capability to come (tasks 84 and 85)"),
    "extends: no name": (NO_SIGNATURE, "name", "extend() with no name"),
    "extends: asked for no name": (NO_SIGNATURE, "name", "extend() with no name"),
    "variables: an option of functions": (NO_SIGNATURE, "ignore_star_args", "an option of functions(), on variables()"),
    "variables: another option of functions": (NO_SIGNATURE, "ignore_init_return", "an option of functions(), on variables()"),
    "variables: an enumeration that is no list": (NO_SIGNATURE, "one text", "one text where a list of names is meant"),
    "variables: enumerations named of functions": (NO_SIGNATURE, "enumerations", "an option of variables(), on functions()"),
}
#: What the engine judges, and the builder writes another way: the same rule, in the builder's order or form.
WRITTEN_OTHERWISE: dict[str, tuple[type[Exception], str, str]] = {
    "classes: a name asked again after a second that selects": (NOT_OFFERED, "that", "a second that() after a condition: the builder writes the filter before should()"),
    "extends: a filter again, after a second that": (NOT_OFFERED, "that", "a second that() after a condition: the builder writes the filter before should()"),
    "cycles: two conditions": (NOT_OFFERED, "not_import", "two conditions with no andShould() between: the builder writes and_should()"),
    "identity: a package that takes all of what two roots hold, asked of twice": (NOT_OFFERED, "not_import", "two conditions with no andShould() between: the builder writes and_should()"),
    "imports: a declaration before should": (NOT_OFFERED, "expect_missing", "expectMissing() before the filters: the builder writes it after the condition"),
    "filters: a selection of a dead glob, declared empty": (NOT_OFFERED, "expect_empty", "a selection (select: true) declared empty: no selection terminal yet (task 56)"),
    "filters: a dead selector after should": (NOT_OFFERED, "reside_in", "a filter after should(): the builder writes it before"),
    "hints: a filter after should, declared non-empty": (NOT_OFFERED, "reside_in", "a filter after should(): the builder writes it before"),
    "variables: an option of functions, not given": (NO_SIGNATURE, "ignore_star_args", "an option variables() does not read, given as false: left out"),
}
#: The recorded plans the builder writes, but not as recorded, each with why.
WRITTEN_ANOTHER_WAY = {
    "hints: no option given": "an empty options object, `{}`: the builder writes no argument where no option is given",
}


def recorded_selections() -> dict[str, bool]:
    out = {}
    for file in sorted((REPO / "native/conformance/cases/py-rules").glob("*/rules.json")):
        for rule in json.loads(file.read_text(encoding="utf-8"))["rules"]:
            out[f"{file.parent.name}: {rule['name']}"] = rule.get("select") is True
    return out


def recorded_answers() -> dict[str, dict[str, Any]]:
    out = {}
    for file in sorted((REPO / "native/conformance/cases/py-rules").glob("*/cases.json")):
        for name, answer in json.loads(file.read_text(encoding="utf-8"))["answers"]["3.12"]["rules"].items():
            out[f"{file.parent.name}: {name}"] = answer
    return out


def test_the_builder_writes_every_plan_the_recorded_cases_hold() -> None:
    answers = recorded_answers()
    pinned = {**REFUSED, **WRITTEN_OTHERWISE}
    written, differ, unwritten, no_terminal = 0, [], [], []
    for name, plan in recorded_plans():
        try:
            chain = rebuilt(plan)
        except (AttributeError, TypeError, ValueError) as error:
            expected = pinned.get(name)
            if expected is None or not isinstance(error, expected[0]) or expected[1] not in str(error):
                raise AssertionError(f"{name}: {type(error).__name__}: {error}") from error
            unwritten.append(name)
            continue
        if not isinstance(chain, Terminals):
            # A chain with no condition has no terminal (plan 0686, task 56): its steps are still the plan's.
            no_terminal.append(name)
        if canonical({"chain": _runtime.steps_of(chain._steps)}) != canonical(plan):
            differ.append(name)
            continue
        written += 1
    assert sorted(unwritten) == sorted(pinned), "a pinned plan the builder writes now, or one more it cannot"
    assert differ == sorted(WRITTEN_ANOTHER_WAY), differ[:10]
    # What the engine says of each: REFUSED's it refuses, does not judge, or reads as asserting nothing; WRITTEN_OTHERWISE's it judges.
    for name in REFUSED:
        answer = answers[name]
        assert ("refusedFor" in answer or "notJudged" in answer
                or any(str(k).startswith("asserts-nothing") for k in answer.get("kernel", []))), name
    for name in WRITTEN_OTHERWISE:
        assert "refusedFor" not in answers[name] and "notJudged" not in answers[name], name
    # How many is not written here as one number that every branch edits. What holds the recorded rules is
    # `native/crates/eess-py-native/tests/sabotage.py --check`, in CI's `test` job, where history is fetched: every
    # rule the merge base's sets name is still named, or retired with why. This test runs where no base can be read,
    # so it keeps a coarse floor, raised at a release and never lowered to pass, and asks that every set gave a plan.
    # (That `written` is what is left of the plans after the two pinned lists follows from the two asserts above; it
    # is not asserted again, for it could not fail.)
    sets = {folder.name for folder in (REPO / "native/conformance/cases/py-rules").iterdir() if folder.is_dir()}
    assert sets and {name.split(": ", 1)[0] for name, _ in recorded_plans()} == sets, "a recorded set that gives no plan"
    assert written >= 1300, f"{written} recorded plans written again, fewer than the floor"
    # The chains the builder gives no terminal are exactly the written plans with no condition and no declaration
    # of what they select: the selections (`select: true`, whose door is to come) and the rules that assert nothing,
    # which the kernel would report. A chain with no condition is a type error at its terminal (plan 0686, task 56).
    steps = json.loads((REPO / "native/crates/eess-py-native/steps.json").read_text(encoding="utf-8"))["steps"]
    conditions = {step["name"] for step in steps if step["kind"] == "condition"}
    asserting = conditions | {"expectEmpty", "expectNonEmpty"}
    plans = dict(recorded_plans())
    written_plans = [name for name in plans if name not in unwritten and name not in WRITTEN_ANOTHER_WAY]
    # A word that selects before `should()` asks after it, so what a chain asks is what stands after it.
    asks = {n: [s["name"] for s in dropwhile(lambda s: s["name"] != "should", plans[n]["chain"])] for n in written_plans}
    no_condition = sorted(n for n in written_plans if not asserting & set(asks[n]))
    assert sorted(no_terminal) == no_condition
    selections = recorded_selections()
    # Both kinds are among them: the selections, and the rules that assert nothing. How many of each is not
    # written: `no_terminal` is, by the assert above, a function of the recorded plans, which are held by name.
    assert {selections[n] for n in no_terminal} == {True, False}, len(no_terminal)
    print(f"{written} recorded plans written again, equal; {len(REFUSED)} refused by the engine, {len(WRITTEN_OTHERWISE)} written otherwise")


# ---- the steps every builder shares: the kernel's (eess-kernel-native's recorded_rule.rs) ------------------------


def kernel_steps() -> tuple[set[str], set[str]]:
    """The step names the kernel reads for every dialect (`read_rule_steps`), and the keys `rule()` takes."""
    import re

    source = (REPO / "native/crates/eess-kernel-native/src/recorded_rule.rs").read_text(encoding="utf-8")
    body = source[source.index("pub fn read_rule_steps"):]
    body = body[body.index("match name {"):body.index("other => rule.steps.push")]
    steps = {n for arm in re.findall(r'^\s*("[A-Za-z]+"(?:\s*\|\s*"[A-Za-z]+")*)\s*=>', body, re.M) for n in re.findall(r'"([A-Za-z]+)"', arm)}
    meta = source[source.index("fn rule_metadata"):]
    meta = meta[:meta.index("other => return Err")]
    keys = set(re.findall(r'"([A-Za-z]+)" =>', meta))
    return steps, keys


def test_the_steps_every_builder_shares_are_the_kernels() -> None:
    steps, keys = kernel_steps()
    assert steps == {"that", "and", "andShould", "should", "because", "rule", "excluding", "expectEmpty", "expectNonEmpty", "expectAllExcluded"}
    own = {s["name"] for s in STEPS["steps"]}
    # The phases of eess-py's own stages, and the steps of `eess.Rule`, which each of its rules is.
    (after,) = [c["methods"] for c in KERNEL["classes"] if c["name"] == "TerminalBuilder"]
    shared = {m["name"]: m for c in API["classes"] for m in c["methods"] if m["name"] not in own and not m.get("runtime")}
    # A declaration may stand before a condition as well, so eess-py's stages have two of them of their own.
    assert set(shared) & {m["name"] for m in after} == {"expectEmpty", "expectNonEmpty"}
    shared |= {m["name"]: m for m in after if m["role"] == "step"}
    assert set(shared) == steps, "a step of the description's own that the kernel does not read, or one it does not offer"
    arity = {name: [(p.get("rest", False), p.get("by")) for p in m["params"]] for name, m in shared.items()}
    assert arity["because"] == [(False, None)] and arity["excluding"] == [(True, None)]
    assert all(arity[n] == [] for n in ("that", "and", "andShould", "should", "expectEmpty", "expectNonEmpty", "expectAllExcluded"))
    assert {*inspect.signature(eess.Rule.rule).parameters} - {"self"} == keys and issubclass(eess_py.Rule, eess.Rule)


# ---- rules 1 to 9 of the plan's "Done" ----------------------------------------------------------------------------


def the_nine(p: Project) -> list[Terminals]:
    """Plan 0686's "Done" rule set, as its Python reads."""
    app = "app/**"
    return [
        functions(p).that().reside_in(app).and_().are_public().should().have_type_hints(),
        functions(p).that().reside_in("tests/**").should().not_have_type_hints(),
        modules(p).that().reside_in(app).should().not_import(files("scripts/**", "tests/**")),
        modules(p).that().reside_in(app).and_().do_not_reside_in("app/db.py")
        .should().not_import(modules_named("psycopg", "psycopg_pool")),
        calls(p).that().reside_in(app).and_().do_not_reside_in("app/settings.py")
        .should().not_call("os.getenv", "os.environ.get", "os.environ.setdefault", "os.putenv"),
        references(p).that().reside_in(app).and_().do_not_reside_in("app/settings.py").should().not_read("os.environ"),
        modules(p).that().reside_in(app).should().be_free_of_cycles(ignoring="deferred-imports"),
        except_handlers(p).that().reside_in(app).and_().catch_broadly().should().not_be_silent(),
        modules(p).that().reside_in(app).and_().do_not_reside_in("app/api.py").should().not_import(modules_named("app.schemas")),
        modules(p).that().reside_in(app).and_().do_not_reside_in("app/schemas.py").should().not_import(modules_named("pydantic")),
        variables(p).that().reside_in("app/settings.py").and_().are_class_fields().should().have_type_hints()
        .excluding("Settings.model_config"),
        comments(p).that().are_type_ignores().should().have_a_reason().expect_empty(),
    ]


@pytest.fixture
def adopter(tmp_path: pathlib.Path) -> pathlib.Path:
    """A project of the shape the nine rules are about."""
    for name, text in {
        "app/__init__.py": "", "app/api.py": "from app import schemas\n", "app/schemas.py": "import pydantic\n",
        "app/settings.py": "import os\n\n\nclass Settings:\n    model_config = {}\n    url: str = os.getenv('URL', '')\n",
        "app/db.py": "import psycopg\n", "app/main.py": "def run(x: int) -> int:\n    try:\n        return x\n    except Exception:\n        raise\n",
        "tests/test_main.py": "def test_run():\n    pass\n", "scripts/load.py": "print(1)\n",
    }.items():
        (tmp_path / name).parent.mkdir(parents=True, exist_ok=True)
        (tmp_path / name).write_text(text, encoding="utf-8")
    return tmp_path


def test_rules_1_to_9_validate_against_the_schema_and_are_judged(adopter: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.chdir(adopter)
    schema = {**SCHEMA, "$ref": "#/$defs/eess-py-rule"}
    for rule in the_nine(project(script_dirs=["scripts"])):
        request = rule.request()
        jsonschema.validate(request, schema)
        described = eess_binding.parse(eess_binding.judge(json.dumps({**request, "describe": True})))
        assert "stdout" in described, (rule, described)
        said = json.loads(eess_binding.parse(eess_binding.judge(json.dumps(request)))["stdout"])
        assert said["judged"] is True, (rule, said)


def test_a_project_carries_runs_to_its_roots_and_not_to_its_plan(tmp_path: pathlib.Path) -> None:
    (tmp_path / "scripts").mkdir()
    p = project(str(tmp_path), script_dirs=["scripts"], runs="members")
    assert p.chain() == [{"name": "project", "args": [{"root": str(tmp_path), "scriptDirs": ["scripts"]}]}]
    assert [r.path for r in p.roots().shared] == [".", "scripts"]
    with pytest.raises(ValueError, match="never as null"):
        Made("files", (None,)).chain()


def test_a_chain_written_once_starts_several_rules() -> None:
    base = modules(project()).that().reside_in("app/**")
    one, two = base.should().not_import(eess_py.stdlib()), base.should().not_import(eess_py.third_party())
    assert [s["name"] for s in one.plan()["chain"]] == [s["name"] for s in two.plan()["chain"]]
    assert one.plan() != two.plan() and len(base._steps) == 3
    # A chain with no condition is no rule: it has no plan of its own and no terminal (plan 0686, task 56).
    assert not hasattr(base, "plan") and not hasattr(base, "check") and not hasattr(base.should(), "check")
