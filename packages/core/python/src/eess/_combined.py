"""Predicates of the author's own that `and_()`, `or_()` and `not_()` combined, for a dialect whose engine reads no combination
(ADR-025 clause 17; plan 1068): the plan its engine is sent names the combination as one predicate, and the kernel judges it here,
called from Python (`eess_binding.Predicates`). The kernel compiles the tree and runs it: which predicate is asked, in which order,
which answer decides, and what "cannot judge" makes of each combination (ADR-021) are its own, and none of that is written here.
This holds what a host may: the tree as the kernel reads it, its leaves, the slots the kernel remembers in, and the refusal.

A leaf is a function of the author's, asked once of an element however often the tree names it: what it cannot judge is its
`undecided`, and what it answers its `test`. Standard library and `eess_binding` only."""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

import eess_binding

from eess._functions import Asked, Combination, Membership
from eess._refusals import EngineFault
from eess._runtime import Made, Writing
from eess._values import Predicate, _Written

__all__ = ["Combining"]

#: The package whose `and`, `or` and `not` these are, as a plan says it.
_KERNEL = "@nielspeter/eess"
#: The kernel's numbers (`undecided::Program`): a leaf, whose `undecided` is there and is asked; a combination and a negation of
#: predicates that can say "cannot judge", which an author's function always can; the two combinations; and the door that says
#: of one element whether every root admits it, in three values.
_LEAF, _CAN_BE_UNDECIDED, _COMBINED, _NEGATED = 0, 3, 3, 4
_OPS = {"and": (0, " and "), "or": (1, " or ")}
_MEMBERSHIP = 1

#: Each tree compiled, by its numbers: the kernel's list for it, which holds none of what a rule gave.
_COMPILED: dict[tuple[int, ...], eess_binding.Predicates] = {}


class _Memo:
    """What the kernel remembers of one combination: the last element it was asked of, and what it said of it."""

    __slots__ = ("last",)

    def __init__(self) -> None:
        self.last: object = None


class _Leaf:
    """A function of the author's as the kernel asks a predicate, for one element: asked once, whichever of the two is asked
    first and however many leaves are the same function."""

    __slots__ = ("_answers", "_ask", "_of")

    def __init__(self, of: Asked, ask: Callable[[Asked], Membership], answers: dict[int, Membership]) -> None:
        self._of, self._ask, self._answers = of, ask, answers

    def _answer(self) -> Membership:
        key = id(self._of.function)
        if key not in self._answers:
            self._answers[key] = self._ask(self._of)
        return self._answers[key]

    def undecided(self, element: object) -> list[dict[str, Any]]:
        answer = self._answer()
        return answer if isinstance(answer, list) else []

    def test(self, element: object) -> bool:
        answer = self._answer()
        if isinstance(answer, list):
            raise EngineFault("combination-not-run", "the kernel asked for the answer of a predicate that cannot judge its element")
        return answer


def _refuse(causes: object) -> None:
    """The kernel's refusal of an answer that is not known, which it asks for with the causes it has, and with none where the
    answer is known. The door asked here hands back every cause, so it never has one to refuse."""
    if isinstance(causes, list) and not causes:
        return
    raise EngineFault("combination-not-run", f"the kernel refused a combination of predicates where it was asked for its causes: {causes!r}")


class _Combined(Combination):
    """One combination: the kernel's numbers for its tree, the author's functions its leaves are, in the order the tree names
    them, and the sentence that says it."""

    def __init__(self, program: tuple[int, ...], leaves: tuple[Asked, ...], memos: int, description: str) -> None:
        self._program, self._leaves, self._memos, self.description = program, leaves, memos, description

    def said(self, element: object, ask: Callable[[Asked], Membership]) -> Membership:
        compiled = _COMPILED.get(self._program)
        if compiled is None:
            compiled = _COMPILED[self._program] = eess_binding.Predicates(self._program, _MEMBERSHIP)
        answers: dict[int, Membership] = {}
        said: Membership = compiled.run([_Leaf(of, ask, answers) for of in self._leaves], [_Memo() for _ in range(self._memos)], element, _refuse)
        return said


def _read(predicate: Predicate[Any], program: list[int], leaves: list[Asked], memos: list[None]) -> str | None:
    """Writes `predicate` as the kernel reads it, depth first, and answers the sentence that says it: a combination's as the
    kernel's own `and()`, `or()` and `not()` say theirs in TypeScript. Nothing, where it holds what is no function of the author's
    and no combination of the kernel's: a predicate another engine judges."""
    made = predicate._made
    if isinstance(made, _Written):
        if made.kind != "predicate":
            return None
        leaves.append(Asked(made.call, made.role, made.kind))
        program += [_LEAF, len(leaves) - 1, _CAN_BE_UNDECIDED]
        return made.description
    if not isinstance(made, Made) or made._package != _KERNEL:
        return None
    name, inputs = made._step
    if not inputs or not all(isinstance(each, Predicate) for each in inputs):
        return None
    if name == "not" and len(inputs) == 1:
        program.append(_NEGATED)
        said = _read(inputs[0], program, leaves, memos)
        return None if said is None else f"not ({said})"
    if name not in _OPS:
        return None
    op, joined = _OPS[name]
    memos.append(None)
    program += [_COMBINED, op, len(memos) - 1, len(inputs)]
    described = [_read(each, program, leaves, memos) for each in inputs]
    return None if None in described else joined.join(each for each in described if each is not None)


def _combined(predicate: Predicate[Any]) -> _Combined | None:
    """`predicate` as one combination, where it is one of the kernel's over the author's own functions alone."""
    if isinstance(predicate._made, _Written):
        return None  # one function, which the plan names as it is
    program: list[int] = [1]
    leaves: list[Asked] = []
    memos: list[None] = []
    described = _read(predicate, program, leaves, memos)
    return None if described is None else _Combined(tuple(program), tuple(leaves), len(memos), described)


class Combining(Writing):
    """A plan for an engine that reads no combination of predicates: one of the author's own is written as one predicate of
    theirs, by the sentence that says it, and is judged on this host when the engine asks (`Combination`). Any other predicate is
    written as it is, and the engine says what it does not read."""

    def value(self, value: Any) -> Any:
        combined = _combined(value) if isinstance(value, Predicate) else None
        if combined is None:
            return super().value(value)
        number = self.function(combined)
        self.roles[number] = f'the predicate "{combined.description}"'
        self.kinds[number] = "predicate"
        return {"host": number, "as": "predicate", "description": combined.description}
