"""Adds the rules of the filter `call` (plan 0686, task 105) to a set of rule cases, made from the `notCall` rules the set has:

    python3 call_rules.py <folder of the set>, such as ../../cases/py-rules/calls

Of each kind of answer a `notCall` rule has there (red or not, and why), the first four rules are each asked again behind `call`: of the same
names, so that what the filter keeps is what the condition finds; of the same names with nothing expected, so that the filter's own causes and
findings are recorded with no condition beside them; and with the names of another rule of the same project forbidden, which are the calls of
others than those kept, or are not. Then `rules.py` over the set records CPython's and the evaluator's answers. Run again it adds nothing.
"""

import json
import pathlib
import sys

ENDS = ("notCall", "expectEmpty", "expectNonEmpty")


def forbidden(rule: dict) -> dict:
    """The `notCall` step of a rule."""
    return next(step for step in rule["plan"]["chain"] if step["name"] == "notCall")


def behind_a_filter(rule: dict, after: dict) -> list:
    """The rule's chain with `call` of the names it forbids, and `after` as all it asks."""
    chain = [step for step in rule["plan"]["chain"] if step["name"] not in ENDS]
    should = next(at for at, step in enumerate(chain) if step["name"] == "should")
    kept = {"name": "call", "args": forbidden(rule)["args"]}
    return [*chain[:should], kept, *chain[should : should + 1], after, *chain[should + 1 :]]


def of_the_same_project(rule: dict, other: dict) -> bool:
    return all(rule.get(key) == other.get(key) for key in ("cwd", "roots", "environment")) and (
        rule["plan"]["chain"][0]["args"] == other["plan"]["chain"][0]["args"]
    )


def made(held: list) -> list:
    judged = [r for r in held if "verdict" in r and not r.get("select") and any(s["name"] == "notCall" for s in r["plan"]["chain"])]
    judged = [r for r in judged if not any(s["name"] == "call" for s in r["plan"]["chain"])]
    kinds: dict = {}
    for rule in judged:
        kinds.setdefault((rule["verdict"].get("kind"), rule["verdict"]["red"]), []).append(rule)
    new = []
    for rule in (rule for rules in kinds.values() for rule in rules[:4]):
        names = forbidden(rule)["args"]
        others = [forbidden(r) for r in judged if of_the_same_project(rule, r) and not set(forbidden(r)["args"]) & set(names)]
        asked = [("kept, and forbidden", forbidden(rule)), ("kept, and none expected", {"name": "expectEmpty", "args": []})]
        asked += [("kept, and others forbidden", others[0])] if others else []
        for what, after in asked:
            twin = {key: value for key, value in rule.items() if key != "verdict"}
            new.append(twin | {"name": f"{rule['name']}: {what}", "plan": {"chain": behind_a_filter(rule, after)}})
    return new


def main() -> None:
    at = pathlib.Path(sys.argv[1]) / "rules.json"
    held = json.loads(at.read_text(encoding="utf-8"))
    had = {rule["name"] for rule in held["rules"]}
    new = [rule for rule in made(held["rules"]) if rule["name"] not in had]
    held["rules"] += new
    at.write_text(json.dumps(held, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(len(new), "rules added", *(rule["name"] for rule in new), sep="\n  ")


if __name__ == "__main__":
    main()
