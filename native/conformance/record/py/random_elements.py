"""eess-py's rules of handlers, variables and comments over projects made at random that run (plan 0686, tasks 40 and 41): each
project is run by Python, which says of every handler what brings it in and what it does (`rules.py`, `ran_as_caught`), and of
every name of a module or a class whether it has a hint, and of every class whether it is an enumeration (`ran_as_hinted`); the
reference evaluator must say the same, and the engine what the evaluator says. Of a comment it is known as it is made whether
it gives a reason.

`random_rules.py` runs it. A module gives names to exceptions in every way `random_names.py` gives them to functions, in modules
that take them from each other; a name is bound once, so that what it holds when a handler is entered is what it was given.
"""

import pathlib
import random

MODULES = ("low", "pack.inner", "pack.outer", "top")
# What a handler's body may be: those that tell nobody, and those that do. `{e}` is what it caught, where it has a name for it.
SILENT = ("pass", "...", '"""Why this is right."""', "return None", "return (1, -1)", "value = None", "if flag:\n        value = 1\n    else:\n        value = 2",
          "def later():\n        raise ValueError('no')", "class Empty:\n        size: int = 0", "import json", "return lambda: log('no')", "value = [1]\n    value += [2]",
          "for value in (1, 2):\n        continue")
TOLD = ("raise", "log('no')", "if flag:\n        raise\n    return None", "assert flag", "raise ValueError('no') from None", "value = [log(each) for each in (1,)]",
        "@log\n    def later():\n        pass", "class Told:\n        size = log(1)", "def later(size=log(1)):\n        pass", "return f'{log(1)}'")
USES = ("return {e}", "value = {e}", "return f'{{{e}}}'", "value = [{e}]", "if flag:\n        return {e}.args", "def later(of={e}):\n        pass", "class Kept:\n        last = {e}")
SILENT_OF = ("del {e}", "{e} = None", "def later():\n        return {e}", "value = lambda: {e}")
# What a comment is made of: what silences a type checker, what instructs another tool, and what says something.
IGNORES = ("type: ignore", "type:ignore[misc]", "type: ignore [misc, arg-type]", "pyright: ignore[reportMissing]", "ty: ignore", "pyrefly: ignore[bad]", "mypy: ignore-errors")
INSTRUCTS = ("noqa", "noqa: E501", "NOQA: F401,E402", "noqa E501 W291", "pragma: no cover", "ruff: noqa: E501", "pylint: disable=no-member,invalid-name", "fmt: skip", "nosec B101", "isort: skip", "")
SAYS = ("the stubs are wrong", "see GH-12", "12", "- set by the plugin", "(why)", "TODO", "årsag", "type: int", "ignored", "pragma", "noqa2 is no code", "typed: ignore")


class Module:
    """One module made at random: its lines, and what each name it binds holds: `broad` or `narrow`, or a tuple of them."""

    def __init__(self, rnd: random.Random, name: str, others: dict):
        self.rnd, self.name, self.others, self.count = rnd, name, others, 0
        self.held, self.enums, self.lines, self.comments = {}, [], [], []
        for _ in range(rnd.choice((2, 4, 6))):
            rnd.choice((self.take, self.take, self.builtin, self.assign, self.assign, self.several, self.by_function, self.its_own))()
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
        other = self.rnd.choice(sorted(self.others))
        held, near = self.others[other], other.startswith("pack.") and self.name.startswith("pack.")
        written = f".{other.rpartition('.')[2]}" if near and self.rnd.random() < 0.6 else other
        if self.rnd.random() < 0.3:
            self.held |= held
            self.lines.append(f"from {written} import *")
        elif held:
            name, mine = self.rnd.choice(sorted(held)), self.fresh()
            self.held[mine] = held[name]
            self.lines.append(self.rnd.choice((f"from {written} import {name} as {mine}", f"import {other} as {mine}m\n{mine} = {mine}m.{name}")))

    def builtin(self) -> None:
        taken, mine = self.rnd.choice((("Exception", "broad"), ("BaseException", "broad"), ("KeyError", "narrow"))), self.fresh()
        self.held[mine] = taken[1]
        self.lines.append(f"from builtins import {taken[0]} as {mine}")

    def assign(self) -> None:
        kind = self.rnd.choice(("broad", "narrow", "broads", "narrows"))
        value, mine = self.named(kind), self.fresh()
        if value:
            self.held[mine] = kind
            self.lines.append(self.rnd.choice((f"{mine} = {value}", f"{mine}: object = {value}", f"({mine} := {value})", f"{mine}, {mine}z = {value}, 1")))

    def several(self) -> None:
        mine, broad = self.fresh(), self.rnd.random() < 0.5
        self.held[mine] = "broads" if broad else "narrows"
        each = [self.named("narrow"), self.named("broad" if broad else "narrow")]
        self.lines.append(self.rnd.choice((f"{mine} = ({', '.join(each)})", f"{mine} = tuple([{', '.join(each)}])", f"{mine} = ({each[0]},)\n{mine} += ({each[1]},)")))

    def by_function(self) -> None:
        value, mine = self.named("broad", "narrow"), self.fresh()
        kind = self.held.get(value) or ("broad" if value.endswith("Exception") else "narrow")
        self.held[mine] = kind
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
        self.lines.append(f"{imports}class {mine}({base}):\n    pass")
        self.lines.append(f"class {mine}Last({mine}):\n    ONE = 1\n    TWO = 2")
        self.enums.append(mine)
        self.held[mine] = "enum"

    def fields(self) -> None:
        one = lambda: self.rnd.choice(("{n} = 1", "{n}: int = 1", "{n}: int", "{n} = 1\n    {n}: int = 2", "{n}: int\n    {n} = 1", "{n}, {n}z = 1, 2", "if True:\n        {n}: int = 1\n    else:\n        {n} = 2",
                                       "for {n} in (1,):\n        pass", "__slots__ = ()", "_ = 1", "({n}) = 1", "__{n} = 1")).format(n=self.fresh())  # noqa: E731
        self.lines.append(f"class {self.fresh()}:\n    " + "\n    ".join(one() for _ in range(3)))

    def declared(self) -> None:
        mine = self.fresh()
        self.lines.append(self.rnd.choice((
            f"from typing import TypeVar\n{mine} = TypeVar('{mine}')", f"import typing as {mine}t\n{mine} = {mine}t.NewType('{mine}', int)", f"{mine} = dict(a=1)",
            f"from collections import namedtuple as {mine}n\n{mine} = {mine}n('{mine}', 'x')", f"{mine}: int = 1", f"{mine} = 1\n{mine}: int = 2")))

    def handler(self) -> None:
        """A function with a handler of what the module's names hold."""
        rnd, name = self.rnd, self.fresh()
        one = lambda: self.named(*rnd.choice((("broad",), ("narrow",), ("narrow",), ("broads", "narrows"), ("broads", "narrows"))))  # noqa: E731
        caught = rnd.choice((one(), one(), one(), f"({one()}, {self.named('narrow')})", None)) or ""
        # A tuple in a tuple is nothing Python catches.
        if caught.startswith("(") and self.held.get(caught[1:].partition(",")[0], "").endswith("s"):
            caught = "(*" + caught[1:]
        if caught and rnd.random() < 0.2:
            caught, before = "here", f"    here = {caught}\n"
        else:
            before = ""
        as_, bodies = " as error" if caught and rnd.random() < 0.5 else "", [*SILENT, *TOLD]
        bodies += [body.format(e="error") for body in (*USES, *SILENT_OF)] * 2 if as_ else []
        body = rnd.choice(bodies)
        self.lines.append(f"def {name}(go, flag):\n{before}    try:\n        go()\n    except {caught}{as_}:".replace("except :", "except:") + "\n        " + body.replace("\n", "\n    "))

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


def write(base: pathlib.Path, seed: str) -> dict:
    """Makes a project under `base`; its modules, and each of their comments with whether it gives a reason."""
    rnd = random.Random(seed)
    others, sources, comments = {}, {"pack.__init__": ""}, {}
    for name in MODULES:
        made = Module(rnd, name, dict(others))
        sources[name], comments[name] = made.source(), made.comments
        others[name] = dict(made.held)
    for name, source in sources.items():
        path = base / "runs" / (name.replace(".", "/") + ".py")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding="utf-8")
    return {"root": "runs", "modules": list(MODULES), "limits": None, "comments": comments}
