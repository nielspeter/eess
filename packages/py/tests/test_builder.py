"""eess-py's generated builder (plan 0686, task 81; ADR-027 clauses 2 to 4): its description is the
engine's step list, it writes every plan the recorded rule cases hold, and the nine rules of the plan's
"Done" validate against the schema and are judged by the engine."""

from __future__ import annotations

import json
import pathlib
from collections.abc import Callable
from typing import Any

import eess_binding
import jsonschema
import pytest

import eess_py
from eess_py import (
    calls,
    comments,
    except_handlers,
    files,
    functions,
    modules,
    modules_named,
    project,
    references,
    variables,
)
from eess_py._runtime import Chain, Made, Project

REPO = pathlib.Path(__file__).resolve().parents[3]
API = json.loads((REPO / "native/api/eess-py.json").read_text(encoding="utf-8"))
STEPS = json.loads((REPO / "native/crates/eess-py-native/steps.json").read_text(encoding="utf-8"))
SCHEMA = json.loads((REPO / "native/conformance/eess-plan-1.schema.json").read_text(encoding="utf-8"))


def canonical(value: Any) -> str:
    """ADR-027 clause 4: plans are equal by canonical JSON, key order aside."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def snake(name: str) -> str:
    out = "".join("_" + c.lower() if c.isupper() else c for c in name)
    return out + "_" if out in ("and",) else out


# ---- the description is the engine's step list ----------------------------------------------------------------------


def test_the_description_is_plan_rs_step_list() -> None:
    # `steps.json` is `plan.rs`'s `STEPS` as data, held equal by the crate's own test; this holds the description to it.
    described: dict[str, dict[str, Any]] = {}
    for cls in API["classes"]:
        for method in cls["methods"]:
            if "kind" not in method:
                continue
            seen = described.setdefault(method["name"], {"kind": method["kind"], "args": method["args"], "subjects": []})
            assert (seen["kind"], canonical(seen["args"])) == (method["kind"], canonical(method["args"])), method["name"]
            if cls["subject"] not in seen["subjects"]:
                seen["subjects"].append(cls["subject"])
    engine = {s["name"]: {"kind": s["kind"], "args": s["args"], "subjects": sorted(s["subjects"])} for s in STEPS["steps"]}
    assert {k: {**v, "subjects": sorted(v["subjects"])} for k, v in described.items()} == engine
    assert API["subjects"] == STEPS["subjects"]
    takes = {"globs": "glob", "moduleNames": "moduleName"}
    values = [{"name": r["name"], "args": takes_of(r, takes)} for r in API["recorded"]]
    assert values == STEPS["values"]
    (entry,) = [e for e in API["entries"] if e["name"] == "project"]
    assert [p["name"] for p in entry["params"] if p.get("inPlan", True)] == [o["name"] for o in STEPS["project"]["args"]["options"]]


def takes_of(recorded: dict[str, Any], takes: dict[str, str]) -> str:
    if not recorded["params"]:
        return "none"
    (param,) = recorded["params"]
    return next(k for k, v in takes.items() if v == param["type"])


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


def rebuilt(plan: dict[str, Any]) -> Chain:
    """A recorded plan written again with the builder, step by step, as an author would write it."""
    if "null" in json.dumps(plan):
        raise ValueError("a plan with a value given as null: the builder leaves an absent value out (ADR-027 clause 4)")
    head, *rest = plan["chain"]
    (given,) = head["args"]
    (project_step,) = given["chain"]
    options = project_step["args"][0] if project_step["args"] else {}
    p = project(options.get("root"), script_dirs=options.get("scriptDirs"), ignore=options.get("ignore"))
    chain: Any = getattr(eess_py, snake(head["name"]))(p)
    for step in rest:
        args: list[Any] = []
        kwargs: dict[str, Any] = {}
        for arg in step["args"]:
            if isinstance(arg, dict) and "chain" in arg:
                (made,) = arg["chain"]
                args.append(MADE[made["name"]](*made["args"]))
            elif isinstance(arg, dict):
                kwargs.update({snake(k): v for k, v in arg.items()})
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


#: The recorded plans the builder cannot write, though the engine judges them, each with why: each is a
#: shape the builder writes another way, or one it has no terminal for yet.
WRITTEN_OTHERWISE = {
    "cycles: two conditions": "two conditions with no andShould() between: the builder writes and_should()",
    "identity: a package that takes all of what two roots hold, asked of twice": "two conditions with no andShould() between: the builder writes and_should()",
    "imports: a declaration before should": "expectMissing() before the filters: the builder writes expect_missing() after the condition",
    "filters: a selection of a dead glob, declared empty": "a selection (select: true) declared empty: no selection terminal yet (task 56)",
    "shape: declared empty and empty": "expectEmpty() with no condition: the builder writes it after a condition (task 94's not_exist)",
    "shape: declared empty and not empty": "expectEmpty() with no condition: the builder writes it after a condition (task 94's not_exist)",
    "shape: declared non-empty and empty": "expectNonEmpty() with no condition: the builder writes it after a condition",
    "shape: declared non-empty and not empty": "expectNonEmpty() with no condition: the builder writes it after a condition",
    "shape: a project with no Python": "expectEmpty() with no condition: the builder writes it after a condition",
    "hints: a filter after should, declared non-empty": "a filter after should(): misplaced, which the builder's types do not let it write",
    "filters: a dead selector after should": "a filter after should(): misplaced, which the builder's types do not let it write",
    "variables: an option of functions, not given": "an option variables() does not read, given as false: the builder's signature has no such option",
}
#: The recorded plans the builder writes, but not as recorded, each with why.
WRITTEN_ANOTHER_WAY = {
    "hints: no option given": "an empty options object, `{}`: the builder writes no argument where no option is given",
}


def recorded_answers() -> dict[str, dict[str, Any]]:
    out = {}
    for file in sorted((REPO / "native/conformance/cases/py-rules").glob("*/cases.json")):
        for name, answer in json.loads(file.read_text(encoding="utf-8"))["answers"]["3.12"]["rules"].items():
            out[f"{file.parent.name}: {name}"] = answer
    return out


def test_the_builder_writes_every_plan_the_recorded_cases_hold() -> None:
    answers = recorded_answers()
    written, differ, unwritten = 0, [], {}
    for name, plan in recorded_plans():
        try:
            chain = rebuilt(plan)
        except (AttributeError, TypeError, KeyError, ValueError) as error:
            unwritten[name] = str(error)
            continue
        if canonical(chain.plan()) != canonical(plan):
            differ.append(name)
            continue
        written += 1
    assert differ == sorted(WRITTEN_ANOTHER_WAY), differ[:10]
    # What it cannot write is what the engine refuses (a step of another subject, a step out of its place, an option
    # it does not read, a value it refuses), a rule that asserts nothing, or one of WRITTEN_OTHERWISE.
    unexplained = []
    for name in unwritten:
        answer = answers[name]
        refused = "refusedFor" in answer or "notJudged" in answer
        asserts_nothing = any(str(k).startswith("asserts-nothing") for k in answer.get("kernel", []))
        if not (refused or asserts_nothing or name in WRITTEN_OTHERWISE):
            unexplained.append((name, unwritten[name]))
    assert unexplained == [], "\n".join(f"{n}: {w}" for n, w in unexplained)
    assert set(WRITTEN_OTHERWISE) <= set(unwritten), "an entry of WRITTEN_OTHERWISE the builder writes now"
    assert written > 1000
    print(f"{written} recorded plans written again, equal; {len(unwritten)} it cannot write, each refused or explained")


# ---- rules 1 to 9 of the plan's "Done" ----------------------------------------------------------------------------


def the_nine(p: Project) -> list[Chain]:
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
    assert one.plan() != two.plan() and len(base.plan()["chain"]) == 3
