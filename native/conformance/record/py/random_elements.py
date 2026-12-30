"""eess-py's rules of handlers, variables and comments over projects made at random that run (plan 0686, tasks 40 and 41): each
project is run by Python, which says of every handler what brings it in and what it does (`rules.py`, `ran_as_caught`), and of
every name of a module or a class whether it has a hint, and of every class whether it is an enumeration (`ran_as_hinted`); the
reference evaluator must say the same, and the engine what the evaluator says. Of a comment it is known as it is made whether
it gives a reason, and of an enumeration whether its source says that it is one (`enumerations`).

`random_rules.py` runs it. A module gives names to exceptions in every way `random_names.py` gives them to functions, in modules
that take them from each other, and in tuples. Of each name it is known as it is made whether the source says what it holds: a handler of
one that it does is never to be said not known (`unknown`), and one that a class holds is not followed (`held`).
"""

import pathlib
import random

MODULES = ("low", "pack.inner", "pack.outer", "top")
# What a handler's body may be: those that tell nobody, and those that do. `{e}` is what it caught, where it has a name for it.
SILENT = ("pass", "...", '"""Why this is right."""', "return None", "return (1, -1)", "value = None", "if flag:\n        value = 1\n    else:\n        value = 2",
          "def later():\n        raise ValueError('no')", "class Empty:\n        size: int = 0", "import json", "return lambda: log('no')", "value = [1]\n    value += [2]",
          "for value in (1, 2):\n        continue")
TOLD = ("raise", "log('no')", "if flag:\n        raise\n    return None", "assert flag", "raise ValueError('no') from None", "value = [log(each) for each in (1,)]", "class Told(log(object)):\n        pass",
        "@log\n    def later():\n        pass", "class Told:\n        size = log(1)", "def later(size=log(1)):\n        pass", "return f'{log(1)}'")
USES = ("return {e}", "value = {e}", "return f'{{{e}}}'", "value = [{e}]", "if flag:\n        return {e}.args", "def later(of={e}):\n        pass", "class Kept:\n        last = {e}")
SILENT_OF = ("del {e}", "{e} = None", "def later():\n        return {e}", "value = lambda: {e}")
# What a comment is made of: what silences a type checker, what instructs another tool, and what says something.
IGNORES = ("type: ignore", "type:ignore[misc]", "type: ignore [misc, arg-type]", "pyright: ignore[reportMissing]", "ty: ignore", "pyrefly: ignore[bad]")
INSTRUCTS = ("noqa", "noqa: E501", "NOQA: F401,E402", "noqa E501 W291", "pragma: no cover", "pragma: nocover", "pragma: no-cover", "pragma: no branch", "ruff: noqa: E501", "pylint: disable=no-member,invalid-name", "pylint: disable=no-member, invalid-name , a", "fmt: skip", "nosec B101",
             "isort: skip", "mypy: ignore-errors", 'mypy: disable-error-code="misc, assignment"', "pyrefly: ignore-errors", "codespell:ignore fo, ba", "eess-exclude a/b: its own", "ruff: noqa: E501, W1", "noqa: E501 , F401", "")
SAYS = ("the stubs are wrong", "see GH-12", "12", "- set by the plugin", "(why)", "TODO", "årsag", "type: int", "ignored", "pragma", "noqa2 is no code", "typed: ignore", "mypy: false-positive", "pyright: bug", "pylint: no such member")


ROOTS = ("runs", "beside")


class Module:
    """One module made at random: its lines, and what each name it binds holds: `broad` or `narrow`, a tuple of them, or what the
    source does not say (`unknown`, `unknowns`); `either`, where it is broad by one of two names."""

    def __init__(self, rnd: random.Random, name: str, others: dict):
        self.rnd, self.name, self.others, self.count = rnd, name, others, 0
        self.held, self.enums, self.lines, self.comments = {}, [], [], []
        # The name each name was given alone, in the order they were.
        self.given = {}
        # The functions whose handler may be said not to be known, and those whose handler is broad and not said to be.
        self.unknown, self.either, self.limits = [], [], []
        # The classes that Python has as an enumeration here, and whose source does not say that they are one.
        self.unsure = []
        for _ in range(rnd.choice((2, 4, 6))):
            rnd.choice((self.take, self.take, self.builtin, self.assign, self.assign, self.several, self.several, self.twice, self.by_function, self.its_own, self.maker))()
        for _ in range(rnd.choice((2, 4))):
            rnd.choice((self.enumeration, self.fields, self.fields, self.declared))()
        for _ in range(rnd.choice((3, 5))):
            self.handler()
        for _ in range(rnd.choice((2, 4))):
            self.comment()

    def fresh(self) -> str:
        self.count += 1
        return f"{self.name.rpartition('.')[2][0]}{self.rnd.choice('abc')}{self.count}"

    def named(self, *kinds) -> str:
        """An expression that holds one of some kinds, by a name of the module's, or of the builtins."""
        ways = [name for name, kind in self.held.items() if kind in kinds]
        ways += ["Exception", "BaseException"] * ("broad" in kinds) + ["ValueError", "OSError"] * ("narrow" in kinds)
        return self.rnd.choice(sorted(ways)) if ways else None

    def take(self) -> None:
        if not self.others:
            return self.builtin()
        kinds = {other: sorted(name for name, kind in held.items() if kind in ("broad", "narrow", "broads", "narrows")) for other, held in self.others.items()}
        if self.rnd.random() < 0.2 and any(kinds.values()):
            return self.take_one_of(kinds)
        other = self.rnd.choice(sorted(self.others))
        held, near = self.others[other], other.startswith("pack.") and self.name.startswith("pack.")
        written = f".{other.rpartition('.')[2]}" if near and self.rnd.random() < 0.6 else other
        if self.rnd.random() < 0.3:
            # One that two `*` imports give, the one by way of the other perhaps, may be said not to be known.
            self.bind({name: "either" if kind == "broad" and name in self.held else kind for name, kind in held.items()})
            over = sorted(name for name, kind in held.items() if kind in ("broad", "narrow", "broads", "narrows"))
            if over and self.rnd.random() < 0.5:
                # A name of its own that the star takes over, or that takes the star's over.
                name = self.rnd.choice(over)
                is_one = not held[name].endswith("s")
                self.bind({name: "unknowns" if not is_one else "narrow" if held[name] == "narrow" else "unknown"})
                lines = [f"{name} = " + ("ValueError" if is_one else "(ValueError,)"), f"from {written} import *"]
                self.lines += lines if self.rnd.random() < 0.6 else lines[::-1]
                return
            self.lines.append(f"from {written} import *")
        elif held:
            name, mine = self.rnd.choice(sorted(held)), self.fresh()
            self.held[mine] = held[name]
            self.lines.append(self.rnd.choice((f"from {written} import {name} as {mine}", f"import {other} as {mine}m\n{mine} = {mine}m.{name}")))

    def bind(self, names: dict) -> None:
        """Names that are bound, some of them once more. The order of a module's lines is not read, so what a name was given
        before it was bound again is no more known than what it holds after (bug 0911)."""
        self.held |= names
        for mine, name in self.given.items():
            if self.held[mine] in ("broad", "either") and self.held.get(name) in ("either", "unknown"):
                self.held[mine] = self.held[name]

    def take_one_of(self, kinds: dict) -> None:
        """A name that one module or another gives, or this one."""
        rnd, mine = self.rnd, self.fresh()
        ways = [(self.others[other][name], f"from {other} import {name} as {mine}") for other, names in kinds.items() for name in names]
        one, two = rnd.choice(ways), rnd.choice(ways)
        if rnd.random() < 0.4:
            broad = rnd.random() < 0.5
            two = "broads" if broad else "narrows", f"{mine} = ({self.named('broad' if broad else 'narrow')},)"
        each = {one[0], two[0]}
        # One that is broad beside a tuple is said to be broad: what the tuple holds is not asked.
        is_either = each == {"broad"} or "broad" in each and any(kind.endswith("s") for kind in each)
        tuples = [kind.endswith("s") for kind in (one[0], two[0])]
        kind = "unknowns" if all(tuples) else "mixed" if tuples[0] else "either" if is_either else "unknown"
        self.held[mine] = "narrow" if each == {"narrow"} else kind
        self.lines.append(f"try:\n    {one[1]}\nexcept ImportError:\n    {two[1]}")

    def builtin(self) -> None:
        taken, mine = self.rnd.choice((("Exception", "broad"), ("BaseException", "broad"), ("KeyError", "narrow"))), self.fresh()
        self.held[mine] = taken[1]
        self.lines.append(f"from builtins import {taken[0]} as {mine}")

    def assign(self) -> None:
        kind = self.rnd.choice(("broad", "narrow", "broads", "narrows"))
        value, mine = self.named(kind), self.fresh()
        if value:
            self.held[mine], self.given[mine] = kind, value
            self.lines.append(self.rnd.choice((f"{mine} = {value}", f"{mine}: object = {value}", f"({mine} := {value})", f"{mine}, {mine}z = {value}, 1")))

    def several(self) -> None:
        """A tuple that has a name: written out, of stars, summed, added to, or made by a call, whose source does not say."""
        mine, broad = self.fresh(), self.rnd.random() < 0.5
        each = [self.named("narrow"), self.named("broad" if broad else "narrow")]
        more = self.named("broads" if broad else "narrows")
        ways = [f"{mine} = ({', '.join(each)})", f"{mine} = ({each[0]},)\n{mine} += ({each[1]},)", f"{mine} = ({each[0]},) + ({each[1]},)", f"{mine}: object = (*({each[0]},), {each[1]})"]
        ways += [f"{mine} = (*{more}, {each[0]})", f"{mine} = {more} + ({each[0]},)", f"{mine} = ({each[0]},)\n{mine} += {more}", f"{mine} = {more} + {more}"] if more else []
        called = [f"{mine}l = [{', '.join(each)}]\n{mine} = (*{mine}l, ValueError)", f"{mine}l = {{{', '.join(each)}}}\n{mine} = (ValueError,)\n{mine} += (*{mine}l,)",
                  f"{mine}l = [each for each in ({', '.join(each)},)]\n{mine} = (*{mine}l,)", f"{mine} = tuple([{', '.join(each)}])", f"{mine} = ({each[0]}, *tuple([{each[1]}]))", f"{mine} = ({each[0]},)\n{mine} += tuple([{each[1]}])"]
        # A tuple that is partly a call's is broad where a name it holds is.
        self.held[mine] = "broads" if broad else "narrows"
        if self.rnd.random() < 0.25:
            ways, self.held[mine] = called, "unknowns"
        self.lines.append(self.rnd.choice(ways))

    def twice(self) -> None:
        """A name that is given one value and then, or else, another: which it has is not known, but where neither is broad, or both are by one name of the builtins."""
        mine, kinds = self.fresh(), [self.rnd.choice(("broad", "narrow")) for _ in range(2)]
        values = [self.named(kind) for kind in kinds]
        self.held[mine] = {("narrow", "narrow"): "narrow", ("broad", "broad"): "either"}.get(tuple(kinds), "unknown")
        of_its_own = f"if __name__:\n    class {mine}(ValueError):\n        pass\nelse:\n    {mine} = {values[0]}", f"if not __name__:\n    class {mine}(ValueError):\n        pass\nelse:\n    {mine} = {values[0]}"
        if self.rnd.random() < 0.4:
            # A class of its own, or what another name has.
            self.held[mine] = "narrow" if kinds[0] == "narrow" else "unknown"
            self.lines.append(self.rnd.choice(of_its_own))
            return
        self.lines.append(self.rnd.choice((f"{mine} = {values[0]}\n{mine} = {values[1]}", f"if not __name__:\n    {mine} = {values[0]}\nelse:\n    {mine} = {values[1]}")))

    def by_function(self) -> None:
        value, mine = self.named("broad", "narrow"), self.fresh()
        kind = self.held.get(value) or ("broad" if value.endswith("Exception") else "narrow")
        self.held[mine], self.given[mine] = kind, value
        self.lines.append(f"def make{mine}() -> None:\n    global {mine}\n    {mine} = {value}\n\n\nmake{mine}()")

    def its_own(self) -> None:
        mine, base = self.fresh(), self.named("narrow")
        self.held[mine] = "narrow"
        self.lines.append(f"class {mine}({base}):\n    pass")

    def enumeration(self) -> None:
        """A class that is an enumeration, or not, by its base: `enum`'s, one of another module's, or one above."""
        mine, others = self.fresh().upper(), [(f"{other}.{name}", other) for other, names in self.others.items() for name in names if name.isupper()]
        base, above = self.rnd.choice(("Enum", "str, Enum", "IntFlag", "object")), self.rnd.choice(self.enums) if self.enums else None
        imports = f"from enum import {base.rpartition(' ')[2]}\n" if base != "object" else ""
        if others and self.rnd.random() < 0.5:
            (base, module) = self.rnd.choice(sorted(others))
            imports = f"import {module}\n"
        elif above and self.rnd.random() < 0.5:
            base, imports = above, ""
        held = self.held.get(base) or self.others.get(base.rpartition(".")[0], {}).get(base.rpartition(".")[2]) or ("no enum" if base == "object" else "enum")
        if self.rnd.random() < 0.4:
            base, imports, held = self.one_of_two(mine, base, imports, held)
        self.lines.append(f"{imports}class {mine}({base}):\n    pass")
        self.lines.append(f"class {mine}Last({mine}):\n    ONE = 1\n    TWO = 2")
        self.enums.append(mine)
        self.held[mine] = held
        self.unsure += [f"{self.name}.{mine}", f"{self.name}.{mine}Last"] if held == "perhaps enum, is" else []

    def one_of_two(self, mine: str, base: str, imports: str, held: str) -> tuple:
        """A base that is one thing where a condition holds, or an import does not fail, and another where not: its name, what binds
        it, and whether that is an enumeration: not known where one of the two is and the other is not, or is not found."""
        name, runs, other = f"{mine}Base", self.rnd.random() < 0.5, self.rnd.choice(("Enum", "object"))
        way = self.rnd.choice(("if", "if", "try"))
        if way == "try":
            # The import fails here, and what its module would give is not known: nobody has it.
            self.unsure += [f"{self.name}.{name}"] if held == "perhaps enum, is" else []
            return name, f"{imports}try:\n    from nowhere import Kind as {name}\nexcept ImportError:\n    class {name}({base}):\n        pass\n", self.perhaps(held, None, True)
        both = [f"class {name}({base}):\n        pass", f"class {name}({other}):\n        pass"]
        first, last = both if runs else both[::-1]
        of_the_other = "enum" if other == "Enum" else "no enum"
        lines = f"{imports}from enum import Enum\nif __name__:\n    {first}\nelse:\n    {last}\n"
        return name, lines, self.perhaps(held, of_the_other, runs)

    def perhaps(self, one: str, other: str | None, is_one: bool) -> str:
        """Whether a class is an enumeration that is `one` or `other`, by which of them it is as Python runs it."""
        if one == other and not one.startswith("perhaps"):
            return one
        ran = one if is_one else other
        return "perhaps enum, is" if ran in ("enum", "perhaps enum, is") else "perhaps enum, is not"

    def fields(self) -> None:
        one = lambda: self.rnd.choice(("{n} = 1", "{n}: int = 1", "{n}: int", "{n} = 1\n    {n}: int = 2", "{n}: int\n    {n} = 1", "{n}, {n}z = 1, 2", "if True:\n        {n}: int = 1\n    else:\n        {n} = 2",
                                       "for {n} in (1,):\n        pass", "__slots__ = ()", "_ = 1", "({n}) = 1", "__{n} = 1")).format(n=self.fresh())  # noqa: E731
        self.lines.append(f"class {self.fresh()}:\n    " + "\n    ".join(one() for _ in range(3)))

    def maker(self) -> None:
        """A name of what declares a type, which another module may take."""
        mine = self.fresh()
        self.held[mine] = "maker"
        self.lines.append(self.rnd.choice((f"from typing import TypeVar as {mine}",
                                           f"try:\n    from typing import TypeVar as {mine}\nexcept ImportError:\n    from typing_extensions import TypeVar as {mine}")))

    def declared(self) -> None:
        mine, maker = self.fresh(), self.named("maker")
        if maker and self.rnd.random() < 0.6:
            self.lines.append(f"{mine} = {maker}('{mine}')")
            return
        self.lines.append(self.rnd.choice((
            f"from typing import TypeVar\n{mine} = TypeVar('{mine}')", f"import typing as {mine}t\n{mine} = {mine}t.NewType('{mine}', int)", f"{mine} = dict(a=1)",
            f"from collections import namedtuple as {mine}n\n{mine} = {mine}n('{mine}', 'x')", f"{mine}: int = 1", f"{mine} = 1\n{mine}: int = 2")))

    def handler(self) -> None:
        """A handler of what the module's names hold, in a function, a method or a closure; or of a parameter, or of what a class
        holds."""
        rnd, name = self.rnd, self.fresh()
        kind = rnd.choice(("broad", "narrow", "narrow", "broads", "narrows", "unknown", "unknowns", "either"))
        caught, kinds, before, given = self.named(kind), [kind], [], ""
        if not caught:
            caught, kinds = self.named("narrow"), ["narrow"]
        way = rnd.choice(("one", "one", "one", "list", "pair", "sum", "bare", "here", "parameter", "class"))
        if way == "pair":
            # A tuple in a tuple is nothing Python catches: its names are taken out.
            star, other = "*" * kinds[0].endswith("s"), rnd.choice(("broad", "narrow", "narrow"))
            caught, kinds = f"({star}{caught}, {self.named(other)})", [*kinds, other]
        elif way == "sum" and kinds[0].endswith("s"):
            caught = f"{caught} + ({self.named('narrow')},)"
        elif way == "list" and not kinds[0].endswith("s"):
            before, caught, kinds = [f"near = {rnd.choice(('[{}, KeyError]', '{{{}, KeyError}}', '{{{}: 1}}')).format(caught)}"], "(*near,)", ["unknowns"]
        elif way == "bare":
            caught, kinds = "", ["broad"]
        elif way == "here":
            # What a function's own name is given, by one name or by another of its own.
            before = rnd.choice(([f"here = {caught}"], [f"near = {caught}", "here = near"]))
            if not kinds[0].endswith("s") and rnd.random() < 0.5:
                before, kinds = [f"near = ({caught}, KeyError)", "here = near"], ["unknowns"]
            caught = "here"
        elif way == "parameter":
            given, caught, kinds = f", given={caught}", "given", ["unknown"]
        elif way == "class":
            holder = self.fresh()
            self.lines.append(f"class {holder}:\n    kinds = ({caught},)" if not kinds[0].endswith("s") else f"class {holder}:\n    kinds = {caught}")
            caught, kinds = f"{holder}.kinds", ["held"]
        # What a tuple that has a name holds is not read, nor what is taken of one.
        kinds = ["unknowns" if kind.endswith("s") else kind for kind in kinds]
        is_broad = "broad" in kinds
        as_, bodies = " as error" if caught and rnd.random() < 0.5 else "", [*SILENT, *TOLD]
        bodies += [body.format(e="error") for body in (*USES, *SILENT_OF)] * 2 if as_ else []
        body = [*before, "try:", "    go()", f"except {caught}{as_}:".replace("except :", "except:"),
                *("    " + line if line else line for line in rnd.choice(bodies).replace("\n    ", "\n").split("\n"))]
        where, within = rnd.choice(("function", "function", "method", "closure")), name
        if where == "function":
            lines = [f"def {name}(go, flag{given}):", *("    " + line for line in body)]
        elif where == "method":
            lines = [f"class {name}m:", f"    def {name}(self, go, flag{given}):", *("        " + line for line in body), "", "", f"def {name}(go, flag):", f"    {name}m().{name}(go, flag)"]
            within = f"{name}m.{name}"
        else:
            lines = [f"def {name}(go, flag):", f"    def inner(flag{given}):", *("        " + line for line in body), "", "    inner(flag)"]
            within = f"{name}.<locals>.inner"
        self.lines.append("\n".join(lines))
        at = f"{self.name.rpartition('.')[2]}.py {within}"
        if not is_broad and any(kind.startswith("unknown") for kind in kinds):
            self.unknown.append(at)
        elif not is_broad and "either" in kinds:
            self.either.append(at)
        if kinds == ["held"]:
            self.limits.append(at)

    def comment(self) -> None:
        """A comment of some parts, at least one of which silences a type checker; whether it says why."""
        rnd = self.rnd
        parts = [(rnd.choice(IGNORES), False)] + [rnd.choice(((rnd.choice(IGNORES + INSTRUCTS), False), (rnd.choice(INSTRUCTS), False), (rnd.choice(SAYS), True))) for _ in range(rnd.choice((0, 1, 1, 2)))]
        rnd.shuffle(parts)
        text = "  ".join(f"#{rnd.choice((' ', ' ', ''))}{part}" for part, _ in parts)
        self.comments.append((text, any(says for _, says in parts)))
        self.lines.append(f"{self.fresh()}: int = 1  {text}")

    def source(self) -> str:
        return "def log(*given):\n    return given[0]\n\n\n" + "\n".join(self.lines) + "\n"


def in_two_roots(rnd: random.Random) -> tuple:
    """What each name of one module holds, where each of two roots has it: what neither says alone is not known; and its two sources."""
    held, sources = {}, ["", ""]
    for at in range(4):
        name, of_tuples, is_broad = f"x{at}", rnd.random() < 0.6, [rnd.random() < 0.5 for _ in range(2)]
        kind = ("broad" if is_broad[0] else "narrow") if is_broad[0] == is_broad[1] else "unknown"
        held[name] = kind + "s" * of_tuples
        for root, broad in enumerate(is_broad):
            one = "Exception" if broad else "ValueError"
            sources[root] += f"{name} = (KeyError, {one})\n" if of_tuples else f"{name} = {one}\n"
    return held, sources


def write(base: pathlib.Path, seed: str) -> dict:
    """Makes a project under `base`; its modules, and each of their comments with whether it gives a reason."""
    rnd = random.Random(seed)
    others, sources, comments, unknown, either, limits, unsure = {}, {"pack.__init__": ""}, {}, [], [], [], []
    # A module that two roots hold, which of them is found turning on which comes first.
    (others["both"], both) = in_two_roots(rnd)
    for name in MODULES:
        made = Module(rnd, name, dict(others))
        sources[name], comments[name] = made.source(), made.comments
        others[name] = dict(made.held)
        unknown += made.unknown
        either += made.either
        limits += made.limits
        unsure += made.unsure
    for name, source in sources.items():
        path = base / "runs" / (name.replace(".", "/") + ".py")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding="utf-8")
    for root, source in zip(ROOTS, both):
        (base / root).mkdir(exist_ok=True)
        (base / root / "both.py").write_text(source, encoding="utf-8")
    return {"root": "runs", "roots": list(ROOTS), "modules": list(MODULES), "limits": [], "held": limits, "unknown": unknown, "either": either, "comments": comments,
            "enumerations": unsure}
