"""eess-py's runtime (ADR-027 clause 2; plan 0686, tasks 81, 97 and 56): what the generated builder
(`eess_py._builder`) stands on, written by hand once. It holds a rule as the steps of its plan,
encodes each value as the plan writes it (a project and a made value as the chain that made them, an
option as its key in TypeScript's spelling, an option left out as absent, never `null`), and turns a
rule into the request the engine judges: its plan, the environment of the interpreter that runs it
(`eess_py._environment`), the roots every run of pytest shares and each run's own
(`eess_py._roots`), and what the caller declared of those runs.

The terminals (`.check()`, `.warn()`, `.violations()`) are on the rules alone (`Terminals`, which every
`*Rule` class of the builder is), so a chain with no condition has none, as its type says. They mean
what eess-ts's mean, for they are the kernel's: the engine judges the rule and hands its receipt to the
kernel's terminal, whose report, and whose verdict, eess-py writes and raises as they are. A project
keeps one engine handle for its rules, whose read of the project is checked against the disk for each
rule, and so are the paths its roots were derived from (bugs 0797 and 0832); the environment is read again for each
rule. Standard library and `eess_binding` only."""

from __future__ import annotations

import json
import os
import posixpath
import re
import sys
import warnings
from collections.abc import Callable, Iterator, Mapping, Sequence
from contextlib import contextmanager
from contextvars import ContextVar
from pathlib import Path, PurePath, PurePosixPath
from typing import Any, Literal, NoReturn, Self

import eess_binding

from eess_py import _environment, _roots, _written
from eess_py._refusals import ArchConfigError, ArchRuleError, EngineFault, Finding, Receipt, Refused, refusing
from eess_py._steps import SPELLING

__all__ = ["ArchWarning", "Chain", "DeclarationContradicted", "Format", "Made", "Pattern", "Project", "Step", "Terminals", "one_run", "rules_of"]

__tracebackhide__ = refusing


class _Run:
    """One run of `eess check`: the environments it read, by the names asked, while it is open."""

    def __init__(self) -> None:
        self.open = True
        self.environments: dict[tuple[str, ...], _environment.Environment] = {}


#: The run of `eess check` under way: each environment read once for the run, as one tool run reads its inputs once;
#: outside a run, none is kept (`Project.environment`).
_RUN: ContextVar[_Run | None] = ContextVar("eess_py_run", default=None)


@contextmanager
def one_run() -> Iterator[None]:
    """One tool run (`eess check`): within it each environment is read once, for all its rules. Ended, it is closed and
    keeps nothing, so a context copied from it (a thread a rule file started, which inherits the context under
    `-X thread_inherit_context=1`, the default on free-threaded builds) reads the environment afresh (the enforcement
    review's third re-check of #399)."""
    run = _Run()
    token = _RUN.set(run)
    try:
        yield
    finally:
        run.open = False
        run.environments.clear()
        _RUN.reset(token)

#: Who writes the rules, as each request says it, so that what the kernel says of one is said as this builder writes it
#: (plan 0686, task 43): the spelling is generated with the builder (`eess_py._steps`).
HOST: dict[str, Any] = {"language": "python", "spelling": SPELLING}

#: A step of a plan: its name, as the plan writes it, and its arguments, as the runtime encodes them.
Step = tuple[str, tuple[Any, ...]]

#: The formats a terminal's report is written in: `auto` is GitHub's annotations in a GitHub Actions
#: run, as the kernel tells it, and `terminal` anywhere else.
Format = Literal["terminal", "json", "github", "auto"]


#: eess-py's own files: a warning is attributed to the first line outside them, which is the author's.
OURS = (os.path.join(os.path.dirname(__file__), ""),)


class ArchWarning(UserWarning):
    """What the kernel's terminal said beside a verdict that does not fail it: a notice (an `.excluding()` that waives
    nothing, `[eess] Unused exclusion …`) and `.warn()`'s report. Warned, not written to `sys.stderr`, which pytest
    shows only for a failing test: a notice nobody reads has not been said (ADR-009 rule 1; the enforcement review of
    bug 0789, its F1). pytest shows it in a run's warnings summary; `eess check` writes the kernel's notice as every
    dialect's command line does."""


class DeclarationContradicted(UserWarning):
    """A rule judged as the caller declared its project's tests run (`project(runs=…)`), which the
    project's configuration contradicts: said beside a green, in the kernel's words, so a pass says
    what it rests on (plan 0686, task 97). pytest shows it among a run's warnings."""


def _value(value: object) -> Any:
    """A value as the plan writes it."""
    __tracebackhide__ = True  # pytest shows the author's line, which gave a value no plan writes
    if isinstance(value, (Made, Project)):
        return {"chain": value.chain()}
    if isinstance(value, Pattern):
        return value.written()
    if isinstance(value, re.Pattern):
        raise TypeError(_of_python(value.pattern, value.flags))
    if isinstance(value, Mapping):
        return {str(k): _value(v) for k, v in value.items() if v is not None}
    if isinstance(value, (list, tuple)):
        return [_value(v) for v in value]
    if value is None:
        raise ValueError("a plan writes an absent value by leaving it out, never as null")
    if isinstance(value, (str, bool, int, float)):
        return value
    not_one = f"{type(value).__name__} is no value a plan writes"
    if callable(value) and not str(getattr(value, "__module__", "")).startswith("eess_py"):
        raise TypeError(f'{not_one}: a rule names a function or a class by its dotted name, a text ("subprocess.run")')
    raise TypeError(not_one)


def _steps(steps: Sequence[Step]) -> list[dict[str, Any]]:
    return [{"name": name, "args": [_value(a) for a in args]} for name, args in steps]


def _listed(option: str, given: list[str] | tuple[str, ...] | None) -> list[str] | None:
    """The texts an option lists. One text alone is refused, with the form to write: its letters would be the texts."""
    if isinstance(given, str):
        raise TypeError(f"`{option}` takes a list of texts, and was given one text: write `{option}=[{json.dumps(given, ensure_ascii=False)}]`")
    return list(given) if given is not None else None


class Project:
    """The project a rule judges: its folder, the folders scripts run from, the files it leaves out,
    and how a workspace of several members runs its tests (`runs`, which the roots read and the plan
    does not carry). Its rules share one engine handle, whose read of the project is checked against the
    disk for each rule; so are the paths its roots were derived from, which are derived again where one changed
    (bugs 0797 and 0832). The interpreter's environment is read again for each rule, but once in a run of `eess check`.
    `clear()` forgets them all."""

    def __init__(
        self,
        root: str | None = None,
        script_dirs: list[str] | tuple[str, ...] | None = None,
        ignore: list[str] | tuple[str, ...] | None = None,
        runs: Literal["members", "together"] | None = None,
    ) -> None:
        self.root = root
        self.script_dirs = _listed("script_dirs", script_dirs)
        self.ignore = _listed("ignore", ignore)
        self.runs = runs
        self._roots: _roots.Roots | None = None
        self._engine: eess_binding.Engine | None = None
        #: What the roots, and each environment, were derived from, which the engine holds to the disk (bug 0797): each by
        #: its own, so a change to one's inputs derives that one again and not the others (bug 0831).
        self._roots_read: _roots.Read | None = None
        #: The folder the roots were derived in, as it resolved then: the folder the rules run in, or a root that is a link,
        #: may name another since (the enforcement review of #399, its P3).
        self._roots_folder: Path | None = None

    def chain(self) -> list[dict[str, Any]]:
        options = {"root": self.root, "scriptDirs": self.script_dirs, "ignore": self.ignore}
        return _steps([("project", (options,))])

    def folder(self) -> Path:
        """The project's folder, from the folder the rules run in."""
        return Path(self.root if self.root is not None else ".").resolve()

    def written(self, path: str) -> str:
        """A path from the project's folder (a root's, a run's), written from the folder the rules run in: a request is
        read from the process's working directory, as every host of the family sends it, so the root is applied once
        (bug 0787). A path inside the project is written under the root as the plan writes it, so the engine sees it in
        the project. One that climbs (`..`), from a root that climbs or out of the project's folder, is read where the
        operating system reads it, from the folder's real path: `..` is never cancelled against a name as text, which
        through a link names another folder (the enforcement review of bug 0787, its B1)."""
        root = self.root if self.root is not None else "."
        if ".." in PurePosixPath(path).parts or ".." in PurePath(root).parts:
            return Path(os.path.relpath((self.folder() / path).resolve(), os.getcwd())).as_posix()
        return root if path == "." else posixpath.join(root, path)

    def roots(self) -> _roots.Roots:
        """Its roots, each with its reason (ADR-026 clause 2), derived once while what they were derived from holds
        (`fresh()`)."""
        if self._roots is None:
            folder = self.folder()
            with _roots.recording(_roots.Read()) as read:
                self._roots = _roots.roots(folder, script_dirs=self.script_dirs or (), runs=self.runs)
            self._roots_read, self._roots_folder = read, folder
        return self._roots

    def environment(self, plan: Mapping[str, Any]) -> _environment.Environment:
        """The environment of the interpreter running this, for the names `plan` asks for (ADR-026 clause 1), read again
        for each rule: the interpreter runs code no stamp of eess-py's can bound (`site`, `sitecustomize`, what a `.pth`
        import line imports, the standard library), so it is never held across rules (bug 0832, the enforcement
        review's second re-check). Within one `eess check` run it is read once for the run (`one_run()`), as one tool
        run reads its inputs once."""
        names = tuple(sorted(set(_environment.names_asked(plan))))
        run = _RUN.get()
        if run is None or not run.open:
            return _environment.read(names)
        if names not in run.environments:
            run.environments[names] = _environment.read(names)
        return run.environments[names]

    def fresh(self) -> None:
        """Forgets the roots where a path they were derived from changed (a manifest, pytest's configuration, a test
        folder; bug 0797), where the project's folder now resolves elsewhere, or where they cannot be held at all (a
        `**` glob that crossed a link, which pytest's glob follows): the engine judges the stamps the host took before it
        read each path by the kernel's rule for a read (bug 0832), asked before each rule. A long-lived process (a
        notebook, a persistent test process) then derives them again, as a fresh one would. `roots()` serves them
        unchecked between two calls of this."""
        read = self._roots_read
        if read is not None and (read.unbounded or self.folder() != self._roots_folder or not self._holds(read)):
            self._roots = None
            self._roots_read = None

    def _holds(self, read: _roots.Read) -> bool:
        """Whether what `read` saw still holds, as the engine judges its stamps. Anything but that answer (the engine
        declined, as for a name that is not UTF-8, or a binding without the op; or it faulted) is no answer, so the
        derivation is made again: held roots are never trusted unasked (the reviews of #399, F1 and C2)."""
        request = {"version": "eess-plan/1", "dialect": "eess", "op": "derived", "cwd": os.getcwd(), "derived": read.request()}
        try:
            answer = eess_binding.answered(self.engine.judge(json.dumps(request)))
            return "stdout" in answer and json.loads(answer["stdout"]).get("holds") is True
        except (ValueError, UnicodeError):
            return False

    @property
    def engine(self) -> eess_binding.Engine:
        """The engine handle its rules are judged on: it reads the project once for all of them."""
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def clear(self) -> None:
        """Forgets what was read: the project the handle keeps and the roots."""
        if self._engine is not None:
            self._engine.clear()
        self._roots = None
        self._roots_read = None
        self._roots_folder = None

    def __repr__(self) -> str:
        return f"project({json.dumps(self.chain()[0]['args'][0])})"


class Made:
    """A value a function of the dialect makes, such as `files("app/**")`: written as the chain that
    made it."""

    def __init__(self, name: str, args: Sequence[Any]) -> None:
        self._step: Step = (name, tuple(args))

    def chain(self) -> list[dict[str, Any]]:
        return _steps([self._step])

    def __repr__(self) -> str:
        return f"Made({json.dumps(self.chain())})"


def _of_python(text: object, flags: int) -> str:
    """Why a pattern of `re`'s, or its flags, is refused, with the pattern to write; where that one would be refused as well,
    with what the kernel says of it."""
    if not isinstance(text, str):
        return "a pattern of bytes: an element, a file and a message are texts"
    letters = "".join(letter for flag, letter in ((re.I, "i"), (re.M, "m"), (re.S, "s")) if flags & flag)
    raw = f'r"{text}"' if '"' not in text and "\n" not in text and not text.endswith("\\") else repr(text)
    write = f'pattern({raw}{f", {json.dumps(letters)}" if letters else ""})'
    verbose = ", without the spaces and comments `re.VERBOSE` leaves out" if flags & re.X else ""
    fault = _kernel("patternFault", text, letters)
    return (f"a pattern of a rule is ECMAScript's, which reads some texts otherwise than Python's `re` does (ADR-027 clause 4): "
            f"write `{write}`{verbose}" + (f", and in it, what this says: {fault}" if fault is not None else ""))


class Pattern:
    """A pattern of a rule (`pattern()`): the text and the flags of an ECMAScript regular expression, in every language a rule
    is written in (ADR-027 clause 4). The kernel says of each as it is written whether ECMAScript reads it as its author does,
    so one that would waive another finding, or none, is refused at the author's line and never held."""

    def __init__(self, text: str, flags: str | None = None) -> None:
        __tracebackhide__ = True
        if isinstance(text, re.Pattern):
            raise TypeError(_of_python(text.pattern, text.flags))
        if isinstance(flags, int):
            raise TypeError(_of_python(text, flags))
        if not isinstance(text, str) or not isinstance(flags, (str, type(None))):
            given = text if not isinstance(text, str) else flags
            raise TypeError(f"pattern() takes a text and its flags as a text, and was given {type(given).__name__}")
        self._written = {"regex": text, "flags": flags or ""}
        fault = _kernel("patternFault", text, flags or "")
        if fault is not None:
            raise ArchConfigError(str(fault), reason="pattern-not-read", subject=repr(self))

    def written(self) -> dict[str, str]:
        """The pattern as the plan writes it."""
        return dict(self._written)

    def __repr__(self) -> str:
        return f"pattern({self._written['regex']!r}, {self._written['flags']!r})"


def _kernel(function: str, *args: object) -> Any:
    """What the kernel's `function` answers of `args`. Anything but its answer (a binding without the function, a fault) is
    raised: a check that could not be made is not one that passed."""
    request = {"version": "eess-plan/1", "dialect": "eess", "op": "call", "cwd": os.getcwd(), "function": function, "args": list(args)}
    answer = eess_binding.answered(eess_binding.judge(json.dumps(request)))
    said = json.loads(answer["stdout"]) if "stdout" in answer else {}
    if "value" not in said:
        raise EngineFault(function, str(answer.get("detail", said or answer)))
    return said["value"]


class Chain:
    """A rule as it is written, step by step: each step makes a new chain, so a chain written once can
    start several rules. What a step is given is written as the plan writes it at once, so what no plan writes is refused
    at the author's line. Only a rule (`Terminals`) is judged."""

    def __init__(self, project: Project, steps: tuple[Step, ...]) -> None:
        self._project = project
        self._steps = steps

    @classmethod
    def _start(cls, subject: str, project: Project) -> Self:
        return cls(project, ((subject, (project,)),))

    def _step(self, name: str, *args: Any) -> Self:
        __tracebackhide__ = True
        return _kept(type(self)(self._project, (*self._steps, (name, tuple(_value(a) for a in args)))))

    def _to[C: Chain](self, kind: type[C], name: str, *args: Any) -> C:
        __tracebackhide__ = True
        return _kept(kind(self._project, (*self._steps, (name, tuple(_value(a) for a in args)))))

    def __bool__(self) -> NoReturn:
        """Refused: any object is true in Python, so `assert modules(p)…should()…` would pass whatever the rule finds."""
        raise TypeError("a rule is neither true nor false before it is judged: call its `.check()`, or `assert not rule.violations()`; "
                        "to ask whether there is a rule, write `rule is not None`")

    def __repr__(self) -> str:
        return f"{type(self).__name__}({json.dumps({'chain': _steps(self._steps)})})"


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
    def project(self) -> Project:
        return self._project

    @property
    def id(self) -> str | None:
        """The id `rule(id=…)` gave it, where it has one."""
        found: str | None = None
        for name, args in self._steps:
            if name == "rule" and args and isinstance(args[0], Mapping) and isinstance(args[0].get("id"), str):
                found = args[0]["id"]
        return found

    def plan(self) -> dict[str, Any]:
        """The rule's plan (`eess-plan/1`'s `plan`), as TypeScript's builder would write it."""
        return {"chain": _steps(self._steps)}

    def request(self, environment: Mapping[str, Any] | None = None) -> dict[str, Any]:
        """The request the engine judges this rule by (`eess-py-rule`): its plan, the environment of the
        interpreter running this (or the one given), the roots every run of pytest shares, each run with
        the roots it adds, and what the caller declared of the runs (plan 0686, task 97); read, as every
        host of the family's request is, from the process's working directory. Every verdict is judged from this
        request, so it asks first whether what the roots and the environment were derived from still holds (`fresh()`;
        the enforcement review of #399, its re-check's N2)."""
        self._project.fresh()
        plan = self.plan()
        roots = self._project.roots()
        written = self._project.written
        shared = [{**root.request(), "path": written(root.path)} for root in roots.shared]
        request: dict[str, Any] = {
            "version": "eess-plan/1",
            "dialect": "eess-py",
            "op": "rule",
            "cwd": os.getcwd(),
            "plan": plan,
            "environment": dict(environment) if environment is not None else self._project.environment(plan),
            "roots": shared,
            "host": HOST,
        }
        if roots.runs:
            paths = {root.path for root in roots.shared}
            request["runs"] = [
                {
                    "folder": written(run.folder),
                    "reason": run.reason,
                    "roots": [{**root.request(), "path": written(root.path)} for root in run.roots if root.path not in paths],
                }
                for run in roots.runs
            ]
        if roots.said is not None:
            declared: dict[str, str] = {"runs": roots.said}
            if roots.contradicts is not None:
                declared["contradicts"] = roots.contradicts
            request["declared"] = declared
        return request

    def check(self, *, format: Format | None = None) -> None:
        """Judges the rule and raises `ArchRuleError`, the kernel's report its message, where it fails;
        a pass returns. `format` is the report's (`terminal` where it is left out)."""
        __tracebackhide__ = True  # pytest shows the report, not eess's frames
        said = self._terminal("check", format)
        threw = said.get("threw")
        if threw is not None:
            raise self._failed(said, threw)
        _write(said)

    def warn(self, *, format: Format | None = None) -> None:
        """Judges the rule and writes its findings as warnings; raises `ArchRuleError` only for what no
        warning may pass (a configuration finding, an undecided subject), as eess-ts's `warn()`."""
        __tracebackhide__ = True
        said = self._terminal("warn", format)
        threw = said.get("threw")
        if threw is not None:
            raise self._failed(said, threw)
        _write(said)

    def violations(self) -> Receipt:
        """Judges the rule and returns its findings, the filters applied, with what it examined beside
        them (ADR-014): a rule that examined nothing returns the kernel's finding that says so."""
        said = self._terminal("violations", None)
        # What the kernel's terminal said (an exclusion's notice, for one) is warned, as `check()` warns it.
        _write(said)
        result = said.get("result") or {}
        found = [Finding.of(v) for v in result.get("violations", [])]
        return Receipt(found, result.get("evidence"), said.get("leftOut", []), said.get("declared"))

    def _terminal(self, terminal: str, format: Format | None) -> dict[str, Any]:
        """The kernel's terminal over the rule's receipt, as the engine answers it; a refusal raised."""
        request = self.request()
        request["terminal"] = terminal
        request["env"] = eess_binding.environment()
        if format is not None:
            request["format"] = format
        said = self._judged(request)
        # What a verdict rests on is said beside it; `violations()` hands the declaration back instead.
        if terminal != "violations":
            for note in said.get("notes", []):
                warnings.warn(note, DeclarationContradicted, skip_file_prefixes=OURS)
        return said

    def _judged(self, request: Mapping[str, Any]) -> dict[str, Any]:
        """What the engine said of `request`; a refusal and a fault raised by name."""
        answer = eess_binding.answered(self._project.engine.judge(json.dumps(request)))
        if "declined" in answer:
            raise Refused(self._subject(), str(answer["declined"]), str(answer.get("detail", "")))
        if "fault" in answer:
            at = answer.get("at")
            raise EngineFault(str(answer["fault"]), str(answer.get("detail", "")), at if isinstance(at, str) else None)
        said: dict[str, Any] = json.loads(answer["stdout"])
        if said.get("judged") is not True:
            detail = said.get("reason", said.get("threw", "the engine judged nothing"))
            raise Refused(self._subject(), "rule-kind-not-ported", str(detail))
        return said

    def _subject(self) -> str:
        """What a refusal names the rule by: its id, else its sentence (`describeRule().rule`)."""
        if self.id is not None:
            return self.id
        request = {"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": os.getcwd(),
                   "plan": self.plan(), "describe": True}
        try:
            said = json.loads(eess_binding.parse(eess_binding.judge(json.dumps(request)))["stdout"])
            described = said["described"]["rule"]
        except (KeyError, TypeError, ValueError):
            return "(no id)"
        return described if isinstance(described, str) else "(no id)"

    def __repr__(self) -> str:
        """Short, as pytest shows a failing test's parameter: the rule's id, or its first step."""
        if self.id is not None:
            return f"{type(self).__name__}(id={self.id!r})"
        return f"{type(self).__name__}({len(self._steps)} steps)"

    def _failed(self, said: Mapping[str, Any], threw: Mapping[str, Any]) -> ArchRuleError:
        """What a terminal threw, raised: the kernel's report its message, which it then does not write."""
        report = "".join(text for _, text in said.get("writes", []) if isinstance(text, str)).rstrip("\n")
        reason = threw.get("reason")
        found = [Finding.of(v) for v in threw.get("violations", [])]
        return ArchRuleError(report or (reason if isinstance(reason, str) else ""), found,
                             reason if isinstance(reason, str) else None)


def _write(said: Mapping[str, Any]) -> None:
    """Each write the kernel's terminal made, in order: a report on stdout (`format="json"`) written there, and what
    it says on stderr beside a verdict that passed warned as an `ArchWarning`, attributed to the line that called the
    terminal."""
    for stream, text in said.get("writes", []):
        if not isinstance(text, str):
            continue
        if stream == "stdout":
            sys.stdout.write(text)
        else:
            warnings.warn(text.rstrip("\n"), ArchWarning, skip_file_prefixes=OURS)


def rules_of(held: Sequence[Terminals] | Callable[[], Sequence[Terminals]], where: str = "") -> list[Terminals]:
    """The rules a rule file holds (its `RULES`: a list or tuple of rules, or a function that returns one),
    as `eess check` reads them, `rules_test` makes tests of them, and a test written by hand is to take them.

    Raises `ArchConfigError` where they are no rules, or none: an empty list would make no test, which
    pytest passes, and a check that collected no rule certifies nothing (ADR-009; the enforcement review
    of tasks 97, 56 and 57, its B2)."""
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
    rules: list[Terminals] = []
    for index, item in enumerate(held):
        if item is None:
            raise ArchConfigError(
                f"{where}RULES[{index}] is None, which is what `.check()` returns: write the rule in `RULES` without it, "
                "for what reads `RULES` judges each rule itself.",
                reason="rule-file-has-no-rules", subject="RULES")
        if not isinstance(item, Terminals):
            raise ArchConfigError(
                f"{where}RULES[{index}] is not a rule (got {type(item).__name__}). Every entry must be a rule with a "
                "condition, `modules(p).that()…should()…`; a chain with no condition is none.",
                reason="rule-file-has-no-rules", subject="RULES")
        rules.append(item)
    return rules


def rules_test(held: Sequence[Terminals] | Callable[[], Sequence[Terminals]]) -> Callable[[Terminals], None]:
    """The pytest test of the rules a rule file holds, one test for each, named by its id (bug 0891):

        test_architecture = rules_test(RULES)

    eess-py judges each rule here, so the author has no `.check()` to forget. What is no rules, or none, fails as `rules_of` says;
    a call whose text leaves the test to nothing (inside another test, or with no name) raises a `TypeError`, for it judges no rule.
    A plain function parametrized by pytest's own mark, so pytest runs, chooses and stops it as any other. What fails a rule, or
    refuses it, is the whole of what pytest prints, so the exception pytest holds is its own."""
    __tracebackhide__ = True
    # eess-exclude py/stdlib-and-the-binding-only: called in a file pytest runs, so pytest is there; nothing else of eess-py's asks for it
    import pytest

    rules = rules_of(held)
    author = sys._getframe(1)
    if _written.left(author, "rules_test") is not None:
        raise TypeError("rules_test() makes a test and judges no rule itself, and this text leaves the test to nothing: "
                        "write `test_architecture = rules_test(RULES)` at the top of the test file")

    def reported(rule: Terminals) -> None:
        __tracebackhide__ = True
        try:
            rule.check()
            return
        except (ArchRuleError, ArchConfigError) as error:
            said = str(error)
        pytest.fail(said, pytrace=False)  # an engine's fault is not caught: its trace says where it broke

    def judged(rule: Terminals) -> None: reported(rule)  # noqa: E704 - on one line, for that line is then the author's

    # Placed where the author wrote the test: `--tb=line`, a warning, a CI annotation and an editor's jump to the test open that line.
    judged.__code__ = judged.__code__.replace(co_filename=author.f_code.co_filename, co_firstlineno=author.f_lineno)
    return pytest.mark.parametrize("rule", rules, ids=[rule.id or repr(rule) for rule in rules])(judged)


setattr(rules_test, "__test__", False)  # noqa: B010 - pytest: no test itself, where a project's tests are named `*_test`
