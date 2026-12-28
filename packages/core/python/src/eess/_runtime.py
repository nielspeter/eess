"""eess's runtime for Python (ADR-027 clause 2): what every dialect's generated builder stands on, written by hand once. It
knows no dialect: it holds a rule as the steps of its plan, each with what it was given, writes the plan of them (a made value
as the chain that made it, a pattern as ECMAScript's text and flags, a function of the author's by its number, an option left out
as absent, never `null`), and judges a rule by its terminals. What a dialect adds is its hook (`Dialect`): the engine its rules
are judged on, what that refuses of a step as it is written, and the request each rule is judged by. The dialects read this from
`eess.internal`; an author reads it from the dialect, which re-exports what a rule
file needs, so that installing one dialect is enough (plan 0089).

The terminals (`.check()`, `.warn()`, `.violations()`) are on the rules alone (`Terminals`), so a chain with no condition
has none, as its type says. They mean what the TypeScript dialects' mean, for they are the kernel's: the engine judges the
rule and hands its receipt to the kernel's terminal, whose report, and whose verdict, this writes and raises as they are.
Standard library and `eess_binding` only."""

from __future__ import annotations

import json
import os
import re
import sys
import warnings
from abc import ABC, abstractmethod
from collections.abc import Callable, Hashable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from contextvars import ContextVar
from functools import cached_property
from typing import TYPE_CHECKING, Any, Final, Literal, NoReturn, Self

import eess_binding

from eess import _written
from eess._engine import finished, judged, kernel, reported
from eess._functions import Answering, Asked, Element, Reader
from eess._refusals import ArchConfigError, ArchRuleError, EngineFault, Finding, Receipt, Refused, refusing
from eess._steps import SPELLING

if TYPE_CHECKING:
    from eess._builder import SelectionDict

__all__ = ["HOST", "OURS", "ArchWarning", "Chain", "Dialect", "Format", "Function", "InPlan", "Made", "Pattern", "Referred", "Step", "Terminals",
           "Writing", "given", "host", "in_run", "kept_in_run", "left_to_run", "one_run", "pattern", "rules_of", "rules_test", "some", "steps_of"]

__tracebackhide__ = refusing


class _Run:
    """One run of `eess check`: what the dialects read once for it, each by its key, while it is open."""

    def __init__(self) -> None:
        self.open = True
        self.kept: dict[Hashable, Any] = {}
        #: Each waiver that waived nothing which a terminal under the run left to it (ADR-028), as the kernel wrote it.
        self.stale: list[dict[str, Any]] = []


#: The run of `eess check` under way: what a dialect reads for its rules is read once for it, as one tool run reads its
#: inputs once; outside a run, nothing is kept (`kept_in_run`).
_RUN: ContextVar[_Run | None] = ContextVar("eess_run", default=None)


@contextmanager
def one_run() -> Iterator[None]:
    """One tool run (`eess check`): within it a dialect reads its inputs once, for all its rules (`kept_in_run`). Ended, it is
    closed and keeps nothing, so a context copied from it (a thread a rule file started, which inherits the context under
    `-X thread_inherit_context=1`, the default on free-threaded builds) reads them afresh (the enforcement review's third
    re-check of #399)."""
    run = _Run()
    token = _RUN.set(run)
    try:
        yield
    finally:
        run.open = False
        run.kept.clear()
        _RUN.reset(token)


def kept_in_run[T](key: Hashable, read: Callable[[], T]) -> T:
    """What `read` gives, once in a run (`one_run`) for each `key`, which a dialect begins with its own name; afresh each time
    outside one."""
    run = _RUN.get()
    if run is None or not run.open:
        return read()
    if key not in run.kept:
        run.kept[key] = read()
    kept: T = run.kept[key]
    return kept


#: A step of a plan: its name, as the plan writes it, and what it was given (`_value`): data, and the values that are more than
#: that, each itself (`InPlan`), so that a rule keeps what it refers to, wherever in an argument it stands.
Step = tuple[str, tuple[Any, ...]]

#: The formats a terminal's report is written in: `auto` is GitHub's annotations in a GitHub Actions
#: run, as the kernel tells it, and `terminal` anywhere else.
Format = Literal["terminal", "json", "github", "auto"]


def host(spelling: Mapping[str, str], comment: str | None = None) -> dict[str, Any]:
    """Who writes the rules, as each request says it, so that what is said of one is said as its author writes it: `spelling` is generated with the dialect's builder, the plan's names and Python's, and `comment` opens a comment in
    the files the dialect judges, where that is not Python's `#`."""
    return {"language": "python", "spelling": dict(spelling), **({} if comment is None else {"comment": comment})}


#: The host of a run (`eess check`), which knows no dialect, and names of the steps those every rule has.
HOST = host(SPELLING)

#: eess's own files: a warning is attributed to the first line outside them and the dialect's, which is the author's.
OURS = (os.path.join(os.path.dirname(__file__), ""),)


class ArchWarning(UserWarning):
    """What the kernel's terminal said beside a verdict that does not fail it: a notice (an `.excluding()` that waives
    nothing, `[eess] Unused exclusion …`) and `.warn()`'s report. Warned, not written to `sys.stderr`, which pytest
    shows only for a failing test: a notice nobody reads has not been said. pytest shows it in a run's warnings summary; `eess check` writes the kernel's notice as every
    dialect's command line does."""


class Writing:
    """One plan being written (`steps_of`): it writes each value a rule was given, and numbers what a plan names and does not
    hold, a function of the author's and an element of a selection of theirs, in the order the plan names them, as every host of
    the family does.

    `placed`: an engine judges the plan, wherever the process stands then, so a value that was read from a folder says that
    folder; a plan that is read says each call as its author wrote it."""

    def __init__(self, *, placed: bool = False) -> None:
        self.placed = placed
        #: The author's functions the plan names, each at its number.
        self.functions: list[Callable[..., object]] = []
        #: What a report says of one of them, by its number, where it is more than a function (`the predicate "are mine"`).
        self.roles: dict[int, str] = {}
        #: What the plan says each is, by its number (`predicate`, `condition`; a plain function where it says nothing), and what
        #: a finding says where a condition is of one element (`each()`).
        self.kinds: dict[int, str] = {}
        self.each: dict[int, str] = {}
        #: The values of the author's own the plan names by reference, each at its number.
        self.values: list[object] = []

    @cached_property
    def here(self) -> str:
        """The folder the process stands in as the rule is judged: asked once, for what is judged is read from it, and what is found is
        said from it, whichever folder another thread moves the process to meanwhile."""
        return os.getcwd()

    def file(self, whole: str) -> str:
        """The file of a finding, as its author names it: what the engine says, but in a dialect whose engine holds what was read by
        its whole path."""
        return whole

    def function(self, call: Callable[..., object]) -> int:
        """The number the plan names a function of the author's by."""
        self.functions.append(call)
        return len(self.functions) - 1

    def referred(self, value: object) -> Any:
        """How the plan names a value of the author's own, which it never copies."""
        self.values.append(value)
        return {"$host": len(self.values) - 1}

    def value(self, value: Any) -> Any:
        """A value a step was given, as the plan writes it."""
        if isinstance(value, InPlan):
            return value.in_plan(self)
        if isinstance(value, dict):
            return {key: self.value(each) for key, each in value.items()}
        return [self.value(each) for each in value] if isinstance(value, list) else value

    def steps(self, steps: Sequence[Step], package: str | None = None) -> list[dict[str, Any]]:
        """The steps as the plan writes them, the first from the `package` that offers it, where the dialect's plans say it."""
        return [{"name": name, **({"from": package} if package is not None and not at else {}), "args": [self.value(each) for each in args]}
                for at, (name, args) in enumerate(steps)]


class InPlan(ABC):
    """A value of a rule that is more than data, a project or what a function makes: it says how the plan writes it."""

    @abstractmethod
    def in_plan(self, writing: Writing) -> dict[str, Any]:
        """The value as the plan being written writes it."""


class Function(InPlan):
    """A function of the author's a rule was given (`key=lambda d: …`): the plan names it by its number, and the engine calls it
    back."""

    def __init__(self, call: Callable[..., object]) -> None:
        self.call = call

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        return {"host": writing.function(self.call), "as": "function", "description": ""}


class Referred(InPlan):
    """A value of the author's own in a rule, an element of a selection they made: the plan names it, and holds nothing of it."""

    def __init__(self, value: object) -> None:
        self.value = value

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        said: dict[str, Any] = writing.referred(self.value)
        return said


class Dialect(ABC):
    """What a dialect gives the runtime of its rules, its hook: written by hand, one for each dialect."""

    #: The npm package a plan says its first step is from, where the dialect's plans say it: a chain given as a value may
    #: be another dialect's.
    package: str | None = None
    #: Who writes its rules (`host`), said in each request, for both engines to say what they say in that author's words.
    host: Mapping[str, Any] = HOST
    #: Whether the engine ends a rule itself, in the request that judges it, as eess-py's does until task 99.
    ends: bool = False

    @property
    @abstractmethod
    def engine(self) -> eess_binding.Engine:
        """The engine handle its rules are judged on."""

    @abstractmethod
    def request(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """The request the engine judges `plan` by, as `writing` wrote it. It says all the verdict rests on, for
        `eess_binding.Engine` answers a request on the first of its handles that is free: what an earlier one left on another is
        not there, or is older. What it answers is the receipt and the rule the kernel's terminal takes (`reported`)."""

    @abstractmethod
    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        """`plan` as the sentence that says it (`describeRule()`), judging nothing; anything but a text where it has none."""

    def of_a_function(self, function: Callable[..., object]) -> str:
        """What a step that was given `function` is told to take in its place, said after the refusal; nothing where a dialect has
        no word for it."""
        return ""

    def element(self, sent: Mapping[str, Any]) -> Element:
        """An element the engine asks an author's function about, as `sent` over the seam: the record the function is handed, and
        where it is. A dialect whose steps take no such function has none."""
        raise NotImplementedError(f"{type(self).__name__} reads no element that its engine sends")

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader | None:
        """How what the engine sends with its calls of the author's functions is read, for the rule `plan` as `writing` wrote it;
        none where the dialect reads no element, whose engine is then asked alone and says by name what it does not judge."""
        return None if type(self).element is Dialect.element else Reader(self.element)

    def writing(self) -> Writing:
        """What writes a plan for the engine: its own, where a plan names what its request holds."""
        return Writing()

    def selecting(self, plan: Mapping[str, Any], writing: Writing) -> dict[str, Any] | None:
        """The request that asks its engine which elements the filters of `plan` admit (`select()`), judging nothing; none where
        the dialect's engine selects for no rule."""
        return None

    def selected(self, said: Mapping[str, Any], plan: Mapping[str, Any], writing: Writing) -> tuple[list[Element], bool]:
        """What the engine answered `selecting()`'s request: the elements admitted, each as the record a function of the author's is
        handed, and whether what they were selected from loaded nothing at all. An answer that names an element the dialect cannot
        read is a fault, never a selection that is short of it."""
        raise NotImplementedError(f"{type(self).__name__} reads no selection that its engine answers")

    def refused(self, plan: Mapping[str, Any], writing: Writing) -> str | None:
        """What the engine refuses of the last step of `plan` as it is written; nothing where it takes it, or says it only of
        the whole rule, when it is judged."""
        return None

    def taken[W: (Made | Chain)](self, made: W) -> W:
        """A chain with a step more, or a value a function of the dialect's made, where the engine takes what that was given; what
        it refuses is raised as it is written, in the words its author reads. The generated
        builder asks it where the TypeScript builder does (`asked` in the dialect's description), so both refuse the same call."""
        __tracebackhide__ = True
        writing = self.writing()
        chain = made._chain(writing) if isinstance(made, Chain) else made.chain(writing)
        why = self.refused({"chain": chain}, writing)
        if why is not None:
            name = str(chain[-1]["name"])
            raise ArchConfigError(why, reason="step-not-taken", subject=self.host["spelling"].get(name, name))
        return made


def _value(value: object, dialect: Dialect | None = None) -> Any:
    """What a step was given, as it is kept: data copied, so that what the author changes later is not in the rule, and a value
    that is more (`InPlan`) itself. What no plan writes is refused here, at the author's line; `dialect` says what to write in
    place of a function."""
    __tracebackhide__ = True  # pytest shows the author's line, which gave a value no plan writes
    if isinstance(value, InPlan):
        return value
    if isinstance(value, re.Pattern):
        raise TypeError(_of_python(value.pattern, value.flags))
    if isinstance(value, Mapping):
        return {str(k): _value(v, dialect) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [_value(v, dialect) for v in value]
    if value is None:
        raise ValueError("a plan writes an absent value by leaving it out, never as null")
    if isinstance(value, (str, bool, int, float)):
        return value
    of_it = dialect.of_a_function(value) if dialect is not None and callable(value) else ""
    raise TypeError(f"{type(value).__name__} is no value a plan writes{of_it}")


def steps_of(steps: Sequence[Step], package: str | None = None, writing: Writing | None = None) -> list[dict[str, Any]]:
    """The steps as the plan writes them."""
    return (writing or Writing()).steps([(name, tuple(_value(a) for a in args)) for name, args in steps], package)


class _Unset:
    """What an option is that its author did not write. It is not `None`, which is what a computed option is that was lost
    (`limits.get("depth")`): read as one left out, the rule judges something else than was written, without a word (ADR-009)."""

    __slots__ = ()

    def __repr__(self) -> str:
        return "<not given>"


#: The default of every option a rule can leave out. Of any type, so that a signature says what the option takes and no more.
UNSET: Final[Any] = _Unset()


def not_given(name: str, value: object) -> bool:
    """Whether the option `name` was left out. One given `None` was not, and is refused where it is written."""
    __tracebackhide__ = True
    if value is None:
        raise TypeError(f"`{name}` is `None`, which is no value: leave it out, or give it one")
    return value is UNSET


def given(**options: tuple[str, object]) -> tuple[dict[str, Any], ...]:
    """The options a builder's method was given, as one argument, or none where none is: an option left out is absent. Each by
    the name its author writes, with the plan's name for it and its value."""
    __tracebackhide__ = True
    there = {name: value for own, (name, value) in options.items() if not not_given(own, value)}
    return (there,) if there else ()


def some(step: str, **options: tuple[str, object]) -> dict[str, Any]:
    """The options given, of which `step` takes at least one."""
    __tracebackhide__ = True
    there = given(**options)
    if not there:
        raise TypeError(f"{step}() takes at least one of {', '.join(options)}, by name")
    return there[0]


class Made(InPlan):
    """A value a function of the dialect makes, such as `files("app/**")`: written as the chain that
    made it, from the `package` whose function it is, where the dialect's plans say it."""

    def __init__(self, name: str, args: Sequence[Any], package: str | None = None) -> None:
        __tracebackhide__ = True
        self._step: Step = (name, tuple(_value(a) for a in args))
        self._package = package

    def chain(self, writing: Writing | None = None) -> list[dict[str, Any]]:
        return steps_of([self._step], self._package, writing)

    def in_plan(self, writing: Writing) -> dict[str, Any]:
        return {"chain": self.chain(writing)}

    def __repr__(self) -> str:
        return f"{type(self).__name__}({json.dumps(self.chain())})"


def _of_python(text: object, flags: int) -> str:
    """Why a pattern of `re`'s, or its flags, is refused, with the pattern to write; where that one would be refused as well,
    with what the kernel says of it."""
    if not isinstance(text, str):
        return "a pattern of bytes: an element, a file and a message are texts"
    letters = "".join(letter for flag, letter in ((re.I, "i"), (re.M, "m"), (re.S, "s")) if flags & flag)
    write = raw_pattern(text, letters)
    verbose = ", without the spaces and comments `re.VERBOSE` leaves out" if flags & re.X else ""
    fault = kernel("patternFault", text, letters)
    return (f"a pattern of a rule is ECMAScript's, which reads some texts otherwise than Python's `re` does (ADR-027 clause 4): "
            f"write `{write}`{verbose}" + (f", and in it, what this says: {fault}" if fault is not None else ""))


def raw_pattern(text: str, letters: str = "") -> str:
    """The call that writes this text as a pattern, raw where it can be."""
    raw = f'r"{text}"' if '"' not in text and "\n" not in text and not text.endswith("\\") else repr(text)
    return f'pattern({raw}{f", {json.dumps(letters)}" if letters else ""})'


class Pattern(InPlan):
    """A pattern of a rule (`pattern()`): the text and the flags of an ECMAScript regular expression, in every language a rule
    is written in. The kernel says of each as it is written whether ECMAScript reads it as its author does,
    so one that would waive another finding, or none, is refused at the author's line and never held."""

    def __init__(self, text: str, flags: str = UNSET) -> None:
        __tracebackhide__ = True
        flags = "" if not_given("flags", flags) else flags
        if isinstance(text, re.Pattern):
            raise TypeError(_of_python(text.pattern, text.flags))
        if isinstance(flags, int):
            raise TypeError(_of_python(text, flags))
        if not isinstance(text, str) or not isinstance(flags, str):
            given = text if not isinstance(text, str) else flags
            raise TypeError(f"pattern() takes a text and its flags as a text, and was given {type(given).__name__}")
        self._written = {"regex": text, "flags": flags}
        fault = kernel("patternFault", text, flags)
        if fault is not None:
            raise ArchConfigError(str(fault), reason="pattern-not-read", subject=repr(self))

    def in_plan(self, writing: Writing | None = None) -> dict[str, Any]:
        return dict(self._written)

    def __repr__(self) -> str:
        return f"pattern({self._written['regex']!r}, {self._written['flags']!r})"


def pattern(text: str, flags: str = UNSET) -> Pattern:
    """A pattern of a rule, in `excluding` and wherever a step takes one: the text and the flags (`i`, `m`, `s`, `u`, `v`) of an ECMAScript regular expression, as in every language a rule is written in, so a rule means the same in each. It matches anywhere in what it is held to, as `re.search` does; write its text raw: `pattern(r"_pb2\\.py$", "i")`.
    What Python's `re` reads otherwise is refused as it is written, with what to write instead: `(?P<name>…)`, `(?i)`, `\\A`, `\\Z`, `{,2}`, `[]a]`, and a backreference, `\\1`, which matches an empty text where Python's would match nothing.
    Some forms are taken and can waive more than the same pattern of `re`, so mind them where a name or a message is not all ASCII:
    - `\\b`, `\\B`, `\\W`, `\\D` and `[^\\w]`, for a letter or a digit that is not ASCII is none to them: `\\borders\\.py$` waives a finding in `éorders.py` too.
    - `\\S` at U+0085 and U+001C to U+001F, and `\\s` at U+FEFF.
    - `[^s]`, `[^k]`, `[^i]` and their like with the flag `i`, at a letter that Python alone takes for one of theirs (`ſ`, the Kelvin sign, `İ`).
    - `.` and a class, which take a character beyond U+FFFF, such as an emoji, as two: `^.{2}$` matches one.
    - `^` and `$` with the flag `m`, which know `\\r` and U+2028 as line breaks too.
    The same forms waive less the other way round (`\\w` and `\\d` match ASCII alone, `.` matches neither `\\r` nor U+2028), and `$` is the end of the text, never the place before its last line break."""
    __tracebackhide__ = True
    return Pattern(text, flags)


class Chain:
    """A rule as it is written, step by step: each step makes a new chain, so a chain written once can
    start several rules. What no plan writes, and what the dialect's engine refuses of a step (`Dialect.taken`), is refused as
    the step is written, at the author's line. Only a rule (`Terminals`) is judged."""

    def __init__(self, dialect: Dialect, steps: tuple[Step, ...]) -> None:
        self._dialect = dialect
        self._steps = steps

    @classmethod
    def _start(cls, dialect: Dialect, name: str, *args: Any, asked: bool = False) -> Self:
        __tracebackhide__ = True
        made = cls(dialect, ((name, tuple(_value(a, dialect) for a in args)),))
        return dialect.taken(made) if asked else made

    def _step(self, name: str, *args: Any, asked: bool = False) -> Self:
        __tracebackhide__ = True
        return _kept(self._then(type(self), name, args, asked))

    def _to[C: Chain](self, kind: type[C], name: str, *args: Any, asked: bool = False) -> C:
        __tracebackhide__ = True
        return _kept(self._then(kind, name, args, asked))

    def _then[C: Chain](self, kind: type[C], name: str, args: Sequence[Any], asked: bool) -> C:
        """This chain with a step more; `asked`: where the dialect's engine takes it."""
        __tracebackhide__ = True
        made = kind(self._dialect, (*self._steps, (name, tuple(_value(a, self._dialect) for a in args))))
        return self._dialect.taken(made) if asked else made

    def _selected[T](self, given: Mapping[str, Any]) -> SelectionDict[T]:
        """The elements the chain's filters admit, as one side of a `correspondence()` (`select()`, which a dialect's generated
        builder offers among its filters): asked of the dialect's engine as this is called, with each filter of the author's asked
        back as a rule's is, and handed back as the records, with the label and the function `given`. Nothing is judged. A chain
        whose engine does not select, and a filter that cannot judge an element, refuse by name: a side is never short in silence."""
        __tracebackhide__ = True
        label, identify = given["label"], given["identify"]
        writing = self._dialect.writing()
        plan = {"chain": self._chain(writing)}
        # The function that names an element is the correspondence's to ask, and none of this request's.
        identify = identify.call if isinstance(identify, Function) else identify
        request = self._dialect.selecting(plan, writing)
        if request is None:
            raise Refused("select()", "rule-kind-not-ported", "this dialect's engine selects no elements for a correspondence")
        said = _judged_with(self._dialect, request, plan, writing, lambda: "select()")
        elements, nothing_loaded = self._dialect.selected(said, plan, writing)
        selection: Any = {"elements": [one.record for one in elements], "label": label, "identify": identify}
        if nothing_loaded:
            selection["source_empty"] = True
        return selection  # type: ignore[no-any-return]

    def __bool__(self) -> NoReturn:
        """Refused: any object is true in Python, so `assert modules(p)…should()…` would pass whatever the rule finds."""
        raise TypeError("a rule is neither true nor false before it is judged: call its `.check()`, or `assert not rule.violations()`; "
                        "to ask whether there is a rule, write `rule is not None`")

    def __repr__(self) -> str:
        return f"{type(self).__name__}({json.dumps({'chain': self._chain()})})"

    def _chain(self, writing: Writing | None = None) -> list[dict[str, Any]]:
        """The rule's steps, as the plan writes them."""
        return (writing or Writing()).steps(self._steps, self._dialect.package)


def _kept[C: Chain](made: C) -> C:
    """The chain a step made, or a `TypeError` where the text that wrote the step leaves it to nothing that could judge it
    (`_written`): raised as it is written, for the author is standing there, as eess-ts refuses a rule that contradicts itself."""
    __tracebackhide__ = True  # pytest shows the author's line, not eess's frames
    step = sys._getframe(2)  # the builder's method, called by the author
    uncalled = _written.left(step.f_back, step.f_code.co_name) if step.f_back else None
    if uncalled is None:
        return made
    if uncalled and isinstance(made, Terminals):
        raise TypeError(f"{uncalled} is not called, so this rule is never judged and can never fail: write its parentheses there")
    if isinstance(made, Terminals):
        raise TypeError("this rule is never judged, so it can never fail: end it with `.check()`, or put it in the `RULES` that `eess check` judges")
    raise TypeError("this chain is no rule yet, and nothing judges it: give it a condition after `should()`, and end it with `.check()`")


class Terminals(Chain):
    """A rule: a chain with a condition, or a declaration of what it selects. It is judged by its
    terminals, which mean what eess-ts's mean, for the kernel's terminal decides: `.check()` raises
    `ArchRuleError` (an `AssertionError`) with the kernel's report where the rule fails, `.warn()`
    writes the report and raises only for what no warning may pass, and `.violations()` returns the
    findings with the evidence beside them. A rule that examines nothing, an undecided subject and a
    declaration the selection breaks are findings of the kernel's; a rule the engine does not judge is
    refused (`Refused`), never passed."""

    @property
    def id(self) -> str | None:
        """The id its last `rule(id=…)` gave it, where it has one: a `rule()` without one takes away what an earlier one gave."""
        said = next((args[0] for name, args in reversed(self._steps) if name == "rule" and args), None)
        found = said.get("id") if isinstance(said, Mapping) else None
        return found if isinstance(found, str) else None

    def plan(self) -> dict[str, Any]:
        """The rule's plan (`eess-plan/1`'s `plan`), as TypeScript's builder would write it."""
        return {"chain": self._chain()}

    def request(self) -> dict[str, Any]:
        """The request the engine judges this rule by, its dialect's (`Dialect.request`)."""
        return self._asking()[0]

    def _asking(self) -> tuple[dict[str, Any], Writing]:
        """The request, and what wrote its plan, which holds what the plan names and the request does not say."""
        writing = self._dialect.writing()
        return self._dialect.request({"chain": self._chain(writing)}, writing), writing

    def check(self, *, format: Format = UNSET) -> None:
        """Judges the rule and raises `ArchRuleError`, the kernel's report its message, where it fails;
        a pass returns. `format` is the report's (`terminal` where it is left out)."""
        __tracebackhide__ = True  # pytest shows the report, not eess's frames
        self._checked(format)

    def _checked(self, format: Format = UNSET) -> dict[str, Any]:
        """`check()`, and of a rule that passes what the engine said."""
        __tracebackhide__ = True
        said = self._terminal("check", format)
        _left_to_run(said)
        if said["threw"] is not None:
            raise _failed(said)
        _write(said)
        return said

    def warn(self, *, format: Format = UNSET) -> None:
        """Judges the rule and writes its findings as warnings; raises `ArchRuleError` only for what no
        warning may pass (a configuration finding, an undecided subject), as eess-ts's `warn()`."""
        __tracebackhide__ = True
        said = self._terminal("warn", format)
        _left_to_run(said)
        if said["threw"] is not None:
            raise _failed(said)
        _write(said)

    def violations(self) -> Receipt:
        """Judges the rule and returns its findings, the filters applied, with what it examined beside
        them: a rule that examined nothing returns the kernel's finding that says so."""
        said = self._received()
        # What the kernel's terminal said (an exclusion's notice, for one) is warned, as `check()` warns it.
        _write(said)
        return self._receipt(said)

    def _received(self) -> dict[str, Any]:
        """What `violations()` returned, as the engine answers it; what it threw is raised, as `check()` raises it."""
        said = self._terminal("violations")
        if said["threw"] is not None:
            raise _failed(said)
        return said

    def _receipt(self, said: Mapping[str, Any]) -> Receipt:
        """The receipt of what `_received()` answers. A dialect whose engine says more beside it gives its own."""
        return _receipt(said["result"], _stale(said))

    def _terminal(self, terminal: str, format: Format = UNSET) -> dict[str, Any]:
        """What the kernel's terminal says of the rule; a refusal raised. The one path of every terminal of every dialect: the
        dialect's engine judges the rule, and the kernel's terminal ends it, over the receipt that engine answered."""
        __tracebackhide__ = True
        members = {} if not_given("format", format) else {"format": format}
        request, writing = self._asking()
        if self._dialect.ends:
            # Under a command's run the terminal writes nothing of a waiver that waived nothing: the run reports it, once.
            under = {"underRun": True} if in_run() else {}
            said = self._judged({**request, "terminal": terminal, "env": eess_binding.environment(), **members, **under}, writing)
        else:
            said = reported(terminal, self._judged(request, writing), writing, host=self._dialect.host, **members)
        return _verdict(said, terminal)

    def _judged(self, request: Mapping[str, Any], writing: Writing) -> dict[str, Any]:
        """What the dialect's engine said of `request`, asked back of each function of the author's that `writing` named in it; a
        refusal and a fault raised by name. Where the dialect reads no element its engine is asked alone, and says by name what it does not
        judge."""
        return _judged_with(self._dialect, request, request.get("plan", {}), writing, self._subject)

    def _subject(self) -> str:
        """What a refusal names the rule by: its id, else its sentence (`describeRule().rule`)."""
        if self.id is not None:
            return self.id
        writing = self._dialect.writing()
        try:
            described = self._dialect.sentence({"chain": self._chain(writing)}, writing)
        except (ArchConfigError, EngineFault):
            return "(no id)"
        return described if isinstance(described, str) else "(no id)"

    def __repr__(self) -> str:
        """Short, as pytest shows a failing test's parameter: the rule's id, or its first step."""
        if self.id is not None:
            return f"{type(self).__name__}(id={self.id!r})"
        return f"{type(self).__name__}({len(self._steps)} steps)"


def _judged_with(dialect: Dialect, request: Mapping[str, Any], plan: Mapping[str, Any], writing: Writing, subject: Callable[[], str]) -> dict[str, Any]:
    """What the dialect's engine said of `request`, asked back of each function of the author's that `writing` named in `plan`: the
    one way a rule and a preset of any dialect are judged with them. Where the dialect reads nothing for them its engine is asked
    alone, and says by name what it does not judge."""
    engine = dialect.engine
    reader = dialect.reader(plan, writing) if writing.functions else None
    if reader is None:
        return judged(engine.judge, request, subject)
    mine = [Asked(function, writing.roles.get(number, "the function"),
                  writing.kinds.get(number, "function"), writing.each.get(number))
            for number, function in enumerate(writing.functions)]
    answering = Answering(mine, reader, subject)
    return judged(lambda text: engine.judge_with(text, answering), request, subject)


def preset(dialect: Dialect, request: Mapping[str, Any], writing: Writing, name: str, options: Mapping[str, Any],
           plan: Mapping[str, Any] | None = None) -> Receipt:
    """What the preset `name` finds, judged as it is called: its rules by the dialect's engine, which `request` asks, its plan
    written by `writing`, and their findings ended by the kernel, as `options` say (`report`, `expectEmpty`, `format`, `reason`). One
    that fails raises `ArchRuleError`, as a rule's `.check()` does; asked to warn, or to hand them back, it returns them. With its
    `plan`, the functions of the author's that it names are asked as a rule's are (`Dialect.reader`): what one raises, or answers
    that its place does not take, refuses the preset by name, however it was to end."""
    __tracebackhide__ = True
    request = {**request, "stdoutIsTerminal": sys.stdout.isatty()}
    # Without its plan the engine is asked alone, and refuses a function by name.
    said = judged(dialect.engine.judge, request, name) if plan is None else _judged_with(dialect, request, plan, writing, lambda: name)
    ends = {each: options[each] for each in ("report", "expectEmpty", "format", "reason") if each in options}
    done = _verdict(finished(said, writing, name, host=dialect.host, **ends), "finish-preset")
    # What its rules said beside what they found (a comment that waives nothing, for one) comes first, as it was said.
    told = "".join(line if line.endswith("\n") else f"{line}\n" for line in said.get("stderr", []))
    done["writes"] = [*([["stderr", told]] if told else []), *done.get("writes", [])]
    if done["threw"] is not None:
        raise _failed(done)
    _write(done, os.path.join(os.path.dirname(sys.modules[type(dialect).__module__].__file__ or ""), ""))
    return _receipt(done["result"])


def _failed(said: Mapping[str, Any]) -> ArchRuleError:
    """What the kernel threw of a rule or a preset, raised: its report the message, which is then not written."""
    threw = said["threw"]
    report = "".join(text for _, text in said.get("writes", []) if isinstance(text, str)).rstrip("\n")
    reason = threw.get("reason")
    found = [Finding.of(v) for v in threw.get("violations", [])]
    return ArchRuleError(report or (reason if isinstance(reason, str) else ""), found, reason if isinstance(reason, str) else None)


def _receipt(result: Mapping[str, Any], stale: Sequence[Mapping[str, Any]] = ()) -> Receipt:
    return Receipt([Finding.of(v) for v in result["violations"]], result["evidence"], [Finding.of(v) for v in stale])


def _stale(said: Mapping[str, Any]) -> list[dict[str, Any]]:
    """Each waiver that waived nothing which a terminal's answer names (ADR-028), as the kernel wrote it: beside the
    findings (`staleWaivers`), whatever the terminal and whether it passed or threw."""
    return [dict(one) for one in said.get("staleWaivers") or [] if isinstance(one, Mapping)]


def in_run() -> bool:
    """Whether a command's run (`one_run`) is under way."""
    run = _RUN.get()
    return run is not None and run.open


def _left_to_run(said: Mapping[str, Any]) -> None:
    """Under a command's run, what an emitting terminal found of waivers that waive nothing is the run's to report: it
    wrote none of it (`underRun`)."""
    run = _RUN.get()
    if run is not None and run.open:
        run.stale.extend(_stale(said))


def left_to_run() -> list[dict[str, Any]]:
    """What the terminals of the run under way left to it since this was last asked, and no more after."""
    run = _RUN.get()
    if run is None or not run.open:
        return []
    left, run.stale = run.stale, []
    return left


def _verdict(said: dict[str, Any], terminal: str) -> dict[str, Any]:
    """`said`, where it is what the kernel's terminal says of a rule: that it returned (`result`, and where its findings are
    handed back what was examined) or threw (`threw`), one of the two. Any other answer is a fault, never a verdict: a pass is what the
    terminal said, not what an answer lacks (ADR-010, ADR-014)."""
    result, threw = said.get("result"), said.get("threw")
    returned, thrown = (isinstance(end, Mapping) and isinstance(end.get("violations"), list) for end in (result, threw))
    said_one = returned != thrown and "threw" in said and (threw if returned else result) is None
    if said_one and returned and terminal in ("violations", "finish-preset"):
        evidence = said["result"].get("evidence")
        if not isinstance(evidence, Mapping) or type(evidence.get("examined")) is not int:
            raise EngineFault("no-verdict", f"`{terminal}` answered findings and not how many elements the rule examined, so none is no pass")
    if not said_one:
        raise EngineFault("no-verdict", f"`{terminal}` was asked of the kernel, and the answer says neither what it returned nor what it threw")
    return said


def _write(said: Mapping[str, Any], *through: str) -> None:
    """Each write the kernel's terminal made, in order: a report on stdout (`format="json"`) written there, and what
    it says on stderr beside a verdict that passed warned as an `ArchWarning`, attributed to the line that called the
    terminal: the first outside eess's own files, and outside those of `through`, a dialect's whose function called it."""
    for stream, text in said.get("writes", []):
        if not isinstance(text, str):
            continue
        if stream == "stdout":
            sys.stdout.write(text)
        else:
            warnings.warn(text.rstrip("\n"), ArchWarning, skip_file_prefixes=(*OURS, *through))


def rules_of[Rule: Terminals](held: Sequence[Rule] | Callable[[], Sequence[Rule]], where: str = "") -> list[Rule]:
    """The rules a rule file holds (its `RULES`: a list or tuple of rules, or a function that returns one),
    as `eess check` reads them, `rules_test` makes tests of them, and a test written by hand is to take them.

    Raises `ArchConfigError` where they are no rules, or none: an empty list would make no test, which
    pytest passes, and a check that collected no rule certifies nothing."""
    __tracebackhide__ = True  # pytest shows the line that asked for the rules
    if callable(held):
        held = held()
    if not isinstance(held, (list, tuple)):
        raise ArchConfigError(f"{where}RULES is {type(held).__name__}, not a list of rules.",
                              reason="rule-file-has-no-rules", subject="RULES")
    if not held:
        raise ArchConfigError(
            f"{where}RULES holds no rule, so it enforces nothing: a green would mean every rule passed where there "
            "were none. Give it its rules, or delete the rule file.",
            reason="rule-file-has-no-rules", subject="RULES")
    for index, item in enumerate(held):
        if item is None:
            raise ArchConfigError(
                f"{where}RULES[{index}] is None, which is what `.check()` returns: write the rule in `RULES` without it, "
                "for what reads `RULES` judges each rule itself.",
                reason="rule-file-has-no-rules", subject="RULES")
        if not isinstance(item, Terminals):
            raise ArchConfigError(
                f"{where}RULES[{index}] is not a rule (got {type(item).__name__}). Every entry must be a rule with a "
                "condition after its `should()`; a chain with no condition is none.",
                reason="rule-file-has-no-rules", subject="RULES")
    return [*held]


def rules_test[Rule: Terminals](held: Sequence[Rule] | Callable[[], Sequence[Rule]]) -> Callable[[Rule], None]:
    """The pytest test of the rules a rule file holds, one test for each, named by its id:

        test_architecture = rules_test(RULES)

    eess judges each rule here, so the author has no `.check()` to forget. What is no rules, or none, fails as `rules_of` says;
    a call whose text leaves the test to nothing (inside another test, or with no name) raises a `TypeError`, for it judges no rule.
    A plain function parametrized by pytest's own mark, so pytest runs, chooses and stops it as any other. What fails a rule, or
    refuses it, is the whole of what pytest prints, so the exception pytest holds is its own."""
    __tracebackhide__ = True
    # eess-exclude py/the-kernel-knows-no-dialect: called in a file pytest runs, so pytest is there; nothing else of eess's asks for it
    import pytest

    rules = rules_of(held)
    author = sys._getframe(1)
    if _written.left(author, "rules_test") is not None:
        raise TypeError("rules_test() makes a test and judges no rule itself, and this text leaves the test to nothing: "
                        "write `test_architecture = rules_test(RULES)` at the top of the test file")

    def reported(rule: Terminals) -> None:
        __tracebackhide__ = True
        try:
            said = rule._checked()
        except (ArchRuleError, ArchConfigError) as error:
            failed = str(error)
        else:
            # What a green rests on, which `pytest -rP` shows; what may be wrong is warned already.
            for note in said.get("notes", []):
                if not note["warns"]:
                    print(note["text"])
            return
        pytest.fail(failed, pytrace=False)  # an engine's fault is not caught: its trace says where it broke

    def judged(rule: Rule) -> None: reported(rule)  # noqa: E704 - on one line, for that line is then the author's

    # Placed where the author wrote the test: `--tb=line`, a warning, a CI annotation and an editor's jump to the test open that line.
    judged.__code__ = judged.__code__.replace(co_filename=author.f_code.co_filename, co_firstlineno=author.f_lineno)
    return pytest.mark.parametrize("rule", rules, ids=[rule.id or repr(rule) for rule in rules])(judged)


setattr(rules_test, "__test__", False)  # noqa: B010 - pytest: no test itself, where a project's tests are named `*_test`
