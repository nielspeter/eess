"""ADR-025 amendment 3, option E: a caller's and_(), or_() and not_() over plain Python functions,
compiled by the kernel (`eess_binding.Predicates`) and run with the caller's functions called from
Rust, against a hand-written evaluator (stock eess's undecided.ts and combinators.ts, ported to
Python). eess-py has no stock: the kernel's semantics are eess-py's, so this proves the binding
equals the evaluator the rules describe, call by call.

    python3 tests/test_predicates.py [scenarios]

with `eess_binding` importable (the built library as `eess_binding.so` on `PYTHONPATH`, or the
wheel installed). The differential runs 2,000 random scenarios per purity, or the number given.
"""
import math
import random
import sys
import time
import unittest

import eess_binding as K


class Refused(Exception):
    pass


def refuse(v):
    """The DSL's refusal: the first cause named, and how many more."""
    v = list(v)
    if len(v) == 0:
        return
    first = v[0]
    more = "" if len(v) == 1 else f" (and {len(v) - 1} more)"
    el = first.get("element") if isinstance(first, dict) else None
    msg = first.get("message") if isinstance(first, dict) else None
    raise Refused(f"test() cannot answer: {el}: {msg}{more}")


class Pred:
    def __init__(self, description, test, undecided=None):
        self.description = description
        self.test = test
        if undecided is not None:
            self.undecided = undecided


class Memo:
    __slots__ = ("last",)

    def __init__(self):
        self.last = None


# ---- the DSL over the binding: it builds the tree and holds the memos; the kernel judges ----

MADE = {}
KIND = {"two": 1, "not": 2, "kleene": 3, "negated": 4}
DOOR = {"partition": 0, "all": 1, "any": 2, "test": 3, "undecided": 4}
_compiled = {}


def compile_tree(roots, matcher):
    code, leaves, slots = [len(roots)], [], []

    def walk(p, matcher):
        key = p if matcher else getattr(p, "test", None)
        node = MADE.get(id(key)) if key is not None else None
        if node is None or node["fn"] is not key:
            u = None if matcher else getattr(p, "undecided", None)
            leaves.append(p)
            code.extend((0, len(leaves) - 1, (1 if u else 0) | (2 if u is not None else 0)))
            return
        code.append(KIND[node["kind"]])
        if node["op"] is not None:
            code.append(0 if node["op"] == "all" else 1)
        if node["kind"] == "kleene":
            at = next((i for i, s in enumerate(slots) if s is node["memo"]), -1)
            if at < 0:
                slots.append(node["memo"])
                at = len(slots) - 1
            code.append(at)
        if node["kind"] in ("two", "kleene"):
            code.append(len(node["inputs"]))
        for q in node["inputs"]:
            walk(q, node["matcher"])

    for r in roots:
        walk(r, matcher)
    return code, leaves, slots


def judged(roots, matcher, door, elements):
    code, leaves, slots = compile_tree(roots, matcher)
    key = (door, matcher, tuple(code))
    p = _compiled.get(key)
    if p is None:
        p = _compiled[key] = K.Predicates(code, DOOR[door], matcher)
    return p.run(leaves, slots, elements, refuse)


def _made(kind, op, inputs, matcher, memo):
    node = {"kind": kind, "op": op, "inputs": inputs, "matcher": matcher, "memo": memo, "runs": {}}

    def run(door, e):
        r = node["runs"].get(door)
        if r is None:
            code, leaves, slots = compile_tree([fn] if matcher else [Pred("", fn)], matcher)
            p = K.Predicates(code, DOOR[door], matcher)
            r = node["runs"][door] = lambda x: p.run(leaves, slots, x, refuse)
        return r(e)

    def fn(e):
        return run("test", e) is True

    node["fn"] = fn
    node["run"] = run
    MADE[id(fn)] = node
    return node


def not_(p):
    if callable(p):
        return _made("not", None, [p], True, None)["fn"]
    if getattr(p, "undecided", None):
        node = _made("negated", None, [p], False, None)

        def und(e):
            v = p.undecided(e)
            return [] if v is None else v

        return Pred(f"not ({p.description})", node["fn"], und)
    return Pred(f"not ({p.description})", _made("not", None, [p], False, None)["fn"])


def _combine(ps, op):
    if callable(ps[0]):
        return _made("two", op, ps, True, Memo())["fn"]
    d = (" and " if op == "all" else " or ").join(p.description for p in ps)
    if any(getattr(p, "undecided", None) for p in ps):
        node = _made("kleene", op, ps, False, Memo())
        return Pred(d, node["fn"], lambda e: node["run"]("undecided", e))
    return Pred(d, _made("two", op, ps, False, Memo())["fn"])


def and_(*ps):
    return _combine(list(ps), "all")


def or_(*ps):
    return _combine(list(ps), "any")


def partition(elements, ps):
    return judged(ps, False, "partition", elements)


def membership(ps, op, e):
    return judged(ps, False, op, e)


# ---- the hand-written evaluator: stock's, ported ----

def b_judge(p, e):
    f = getattr(p, "undecided", None)
    causes = None if f is None else f(e)
    if causes is None:
        causes = []
    return causes if len(causes) > 0 else p.test(e)


def b_membership(ps, op, e):
    causes = []
    for p in ps:
        m = b_judge(p, e)
        if m is True or m is False:
            if m is (op == "any"):
                return m
            continue
        causes.extend(m)
    return causes if len(causes) > 0 else op == "all"


def b_partition(elements, ps):
    if not any(getattr(p, "undecided", None) for p in ps):
        return ([i for i, e in enumerate(elements) if all(p.test(e) for p in ps)], [])
    kept, undecided = [], []
    for i, e in enumerate(elements):
        m = b_membership(ps, "all", e)
        if m is True:
            kept.append(i)
        elif m is not False:
            undecided.extend(m)
    return (kept, undecided)


def b_kleene(ps, op):
    memo = Memo()

    def of(e):
        last = memo.last
        if last is None or last[0] is not e:
            memo.last = last = (e, b_membership(ps, op, e))
        return last[1]

    def undecided(e):
        m = of(e)
        return [] if (m is True or m is False) else m

    def test(e):
        m = of(e)
        if m is True or m is False:
            return m
        refuse(m)
        return False

    return test, undecided


def b_not(p):
    if callable(p):
        return lambda v: not p(v)
    if getattr(p, "undecided", None):
        def ntest(e):
            f = getattr(p, "undecided", None)
            v = None if f is None else f(e)
            refuse([] if v is None else v)
            return not p.test(e)

        def nund(e):
            v = p.undecided(e)
            return [] if v is None else v

        return Pred(f"not ({p.description})", ntest, nund)
    return Pred(f"not ({p.description})", lambda e: not p.test(e))


def b_combine(ps, op):
    if callable(ps[0]):
        return (lambda v: all(m(v) for m in ps)) if op == "all" else (lambda v: any(m(v) for m in ps))
    d = (" and " if op == "all" else " or ").join(p.description for p in ps)
    if any(getattr(p, "undecided", None) for p in ps):
        t, u = b_kleene(ps, op)
        return Pred(d, t, u)
    return Pred(d, (lambda e: all(p.test(e) for p in ps)) if op == "all" else (lambda e: any(p.test(e) for p in ps)))


KERNEL = {"not": not_, "and": and_, "or": or_, "partition": partition, "membership": membership}
BY_HAND = {
    "not": b_not,
    "and": lambda *ps: b_combine(list(ps), "all"),
    "or": lambda *ps: b_combine(list(ps), "any"),
    "partition": b_partition,
    "membership": b_membership,
}


# ---- the differential: random trees over plain functions that log, count and raise ----

POOL = [0, 1, 2, 3, "x", math.nan]


def scenario(seed, purity):
    r = random.Random(seed)
    n = 2 + int(r.random() * 3)
    leaves = [r.random() < 0.6 for _ in range(n)]
    nodes = []
    for i in range(1 + int(r.random() * 6)):
        op = ["and", "or", "not"][int(r.random() * 3)]
        k = 1 if op == "not" else 1 + int(r.random() * 3)
        nodes.append({"op": op, "inputs": [int(r.random() * (n + i)) for _ in range(k)]})
    el = lambda: POOL[int(r.random() * len(POOL))]  # noqa: E731
    ops = []
    for _ in range(1 + int(r.random() * 6)):
        ops.append({
            "kind": ["partition", "membership", "test", "undecided", "matcher"][int(r.random() * 5)],
            "turn": int(r.random() * 3),
            "roots": [int(r.random() * (n + len(nodes))) for _ in range(1 + int(r.random() * 2))],
            "op": "all" if r.random() < 0.5 else "any",
            "node": int(r.random() * len(nodes)),
            "element": el(),
            "elements": [el() for _ in range(int(r.random() * 6))],
        })
    throw = {"impure": 0.03 if r.random() < 0.3 else 0, "pure": 0, "pure-throw": 0.1}[purity]
    return {"seed": seed, "leaves": leaves, "nodes": nodes, "ops": ops, "throw": throw, "purity": purity}


def world(spec, dsl):
    """Each operation of the scenario on `dsl`'s combinators: its value or what it raised, and the
    log of the caller's calls."""
    log, turn = [], [0]

    def answer(leaf, kind, e):
        if spec["purity"] == "impure":
            n = turn[0]
            turn[0] += 1
        else:
            n = POOL.index(e) if e == e else len(POOL) - 1
        r = random.Random(spec["seed"] * 7919 + leaf * 104729 + n * 31 + (1 if kind == "u" else 0)).random()
        if r < spec["throw"]:
            raise ValueError(f"L{leaf}.{kind} raised at {n} on {e!r}")
        if kind == "u":
            if r < 0.25:
                return [{"element": f"L{leaf}@{n}", "message": f"m{n}", "id": f"L{leaf}@{n}"}]
            return None if r < 0.28 else []
        if r < 0.06:
            return "ab"
        if r < 0.08:
            return ""
        return r < 0.55

    leaves, matchers = [], []
    for i, three in enumerate(spec["leaves"]):
        def t(e, i=i):
            log.append(f"L{i}.t({e!r})")
            return answer(i, "t", e)

        def u(e, i=i):
            log.append(f"L{i}.u({e!r})")
            return answer(i, "u", e)

        def m(v, i=i):
            log.append(f"M{i}({v!r})")
            return answer(i, "m", v)

        leaves.append(Pred(f"L{i}", t, u if three else None))
        matchers.append(m)
    n = len(leaves)
    nodes, mnodes = [], []
    for nd in spec["nodes"]:
        pick = lambda k: leaves[k] if k < n else nodes[k - n]  # noqa: E731
        mpick = lambda k: matchers[k] if k < n else mnodes[k - n]  # noqa: E731
        if nd["op"] == "not":
            nodes.append(dsl["not"](pick(nd["inputs"][0])))
            mnodes.append(dsl["not"](mpick(nd["inputs"][0])))
        else:
            nodes.append(dsl[nd["op"]](*[pick(k) for k in nd["inputs"]]))
            mnodes.append(dsl[nd["op"]](*[mpick(k) for k in nd["inputs"]]))
    pick = lambda k: leaves[k] if k < n else nodes[k - n]  # noqa: E731

    def show(v):
        if isinstance(v, (list, tuple)):
            return [c["id"] if isinstance(c, dict) else (show(c) if isinstance(c, (list, tuple)) else c) for c in v]
        return v

    out = []
    for op in spec["ops"]:
        turn[0] = op["turn"]
        log.clear()
        try:
            k = op["kind"]
            if k == "partition":
                v = show(dsl["partition"](op["elements"], [pick(r) for r in op["roots"]]))
            elif k == "membership":
                v = show(dsl["membership"]([pick(r) for r in op["roots"]], op["op"], op["element"]))
            elif k == "test":
                v = nodes[op["node"]].test(op["element"])
            elif k == "undecided":
                f = getattr(nodes[op["node"]], "undecided", None)
                v = show(f(op["element"]) if f else "none")
            else:
                v = mnodes[op["node"]](op["element"])
            out.append(("value", repr(v), " ".join(log)))
        except Exception as error:  # noqa: BLE001 - what the caller raised is the answer
            out.append(("raised", f"{type(error).__name__}: {error}", " ".join(log)))
    return out


def differential(seeds, purity):
    """Scenarios where the binding and the evaluator differ in a value, what was raised, or the
    log of calls (order and count), and how many calls were compared."""
    differ, calls = [], 0
    for seed in range(1, seeds + 1):
        spec = scenario(seed, purity)
        a, b = world(spec, KERNEL), world(spec, BY_HAND)
        calls += sum(len(o[2].split()) for o in b)
        if a != b:
            differ.append(seed)
    return differ, calls


SEEDS = 2000


class Predicates(unittest.TestCase):
    def test_the_callers_functions_are_called_where_the_evaluator_calls_them(self):
        log = []

        def p(name, tests, causes=None):
            def test(e):
                log.append(f"{name}.t{e}")
                return tests[e]

            def undecided(e):
                log.append(f"{name}.u{e}")
                return causes.get(e, [])

            return Pred(name, test, undecided if causes is not None else None)

        a = p("a", [True, False, True, True], {2: [{"element": "e2", "message": "unreadable"}]})
        b = p("b", [False, False, False, True])
        self.assertEqual(partition([0, 1, 2, 3], [and_(a, not_(b))]), ([0], [{"element": "e2", "message": "unreadable"}]))
        self.assertEqual(" ".join(log), "a.u0 a.t0 b.t0 a.u1 a.t1 a.u2 b.t2 a.u3 a.t3 b.t3")
        log.clear()
        # not_(a) asks a's `undecided` twice, as stock's `not()` does, and refuses the cause.
        with self.assertRaises(Refused):
            not_(a).test(2)
        self.assertEqual(" ".join(log), "a.u2")
        log.clear()
        self.assertEqual(membership([not_(a)], "all", 0), False)
        self.assertEqual(" ".join(log), "a.u0 a.u0 a.t0")

    def test_a_kleene_remembers_its_last_element_by_identity(self):
        calls = []

        def test(e):
            calls.append(e)
            return True

        k = and_(Pred("a", test, lambda e: []), Pred("b", lambda e: True))
        element = object()
        self.assertTrue(k.test(element))
        self.assertEqual(k.undecided(element), [])
        self.assertEqual(len(calls), 1)
        k.test(object())
        self.assertEqual(len(calls), 2)

    def test_what_the_caller_raises_is_raised_and_ends_the_selection(self):
        seen = []

        def test(e):
            seen.append(e)
            if e == 1:
                raise KeyError("mine")
            return True

        with self.assertRaises(KeyError):
            partition([0, 1, 2], [Pred("a", test)])
        self.assertEqual(seen, [0, 1])

    def test_a_value_that_is_not_a_boolean_is_read_with_pythons_operators(self):
        u = Pred("u", lambda e: "ab", lambda e: [])
        self.assertEqual(partition([0], [u, Pred("v", lambda e: True, lambda e: [])]), ([], ["a", "b"]))
        self.assertEqual(partition([0], [Pred("w", lambda e: "ab")]), ([0], []))
        with self.assertRaises(TypeError):
            partition([0], [Pred("n", lambda e: 5, lambda e: [])])

    def test_a_program_that_is_not_one_is_refused(self):
        # A node the program format has no number for, a program that ends early, more after its
        # roots, and a door past the last (8, `matchBy`'s truthiness: finding 5956's E1 made 5 to
        # 8 doors, so 7 is one): each refused with ValueError, naming what is wrong.
        with self.assertRaisesRegex(ValueError, "not a predicate node: 9"):
            K.Predicates([1, 9], 0)
        with self.assertRaisesRegex(ValueError, "ends early"):
            K.Predicates([1, 0, 0], 3)
        with self.assertRaisesRegex(ValueError, "more after its roots"):
            K.Predicates([1, 0, 0, 3, 0], 3)
        with self.assertRaisesRegex(ValueError, "not a door: 9"):
            K.Predicates([1, 0, 0, 3], 9)
        # The well-formed leaf of the same program is accepted at every door, 0 to 8.
        for door in range(9):
            K.Predicates([1, 0, 0, 3], door)

    def test_the_binding_equals_the_evaluator_on_random_trees(self):
        for purity in ("pure", "pure-throw", "impure"):
            t0 = time.time()
            differ, calls = differential(SEEDS, purity)
            print(f"{purity}: {SEEDS - len(differ)} of {SEEDS} scenarios identical, {calls} calls compared, {time.time() - t0:.1f} s", file=sys.stderr)
            self.assertEqual(differ[:10], [], purity)


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1].isdigit():
        SEEDS = int(sys.argv.pop(1))
    unittest.main()
