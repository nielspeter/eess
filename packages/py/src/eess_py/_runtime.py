"""eess-py's hook into eess's runtime (`eess.internal`, ADR-027 clause 2; plan 0686, tasks 81, 82, 97 and 56), written by
hand once: the project a rule judges, and the request the engine judges the rule by, which is its plan, the environment of the
interpreter that runs it (`eess_py._environment`), the roots every run of pytest shares and each run's own
(`eess_py._roots`), and what the caller declared of those runs. How a rule is held, encoded and judged by its terminals is
the runtime's, one for every dialect.

A project keeps one engine handle for its rules, whose read of the project is checked against the disk for each
rule, and so are the paths its roots were derived from (bugs 0797 and 0832); the environment is read again for each
rule. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import json
import os
import posixpath
import warnings
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path, PurePath, PurePosixPath
from typing import TYPE_CHECKING, Any, Literal

import eess
import eess_binding
from eess import Condition, Pattern, Predicate, Refused, internal
from eess.internal import UNSET, Asker, CannotJudge, Chain, Combining, Dialect, Element, Format, InPlan, Made, Reader, Takes, Writing, each
from eess.internal import given, kept_in_run, not_given, one_run, some, steps_of

from eess_py import _environment, _roots
from eess_py._elements import Call, Function
from eess_py._steps import SPELLING

#: What the generated builder stands on: the runtime's, and the hook's own.
__all__ = ["UNSET", "CannotJudge", "Chain", "Condition", "DeclarationContradicted", "Made", "Pattern", "Predicate", "Project", "Receipt", "Takes",
           "Terminals", "each", "given", "listed", "one_run", "some", "steps_of"]

__tracebackhide__ = internal.refusing

#: Who writes the rules, with the spelling generated beside the builder (`eess_py._steps`).
HOST = internal.host(SPELLING)

#: eess-py's engine, and the form of its answers that is read here.
_ASKER = Asker("eess-py", answers=1)

#: The kernel's, whose answer to `derived` is read here and not by `eess`.
_KERNELS = Asker("eess", answers=1)

#: What a warning is never attributed to: eess's files and eess-py's.
OURS = (*internal.OURS, os.path.join(os.path.dirname(__file__), ""))


def _in_a_run() -> bool:
    """Whether a run of `eess check` is open (`one_run()`): what a run keeps is the same thing asked twice, and outside a
    run nothing is kept (`kept_in_run`)."""
    key = ("eess-py", "in a run")
    return kept_in_run(key, object) is kept_in_run(key, object)


class DeclarationContradicted(UserWarning):
    """A rule judged as the caller declared its project's tests run (`project(runs=…)`), which the
    project's configuration contradicts: said beside a green, in the kernel's words, so a pass says
    what it rests on (plan 0686, task 97). pytest shows it among a run's warnings."""


class Receipt(eess.Receipt):
    """What `.violations()` returns, and beside it what only a project's read says: what the walk left out
    (`left_out`, each `{"path", "reason"}`: a folder with `"files"`, how many Python files it holds, or, where it holds more
    entries than are read to count them, `"moreThan"`, that number of entries; and a file that holds Python and is no `.py`
    file), what the caller declared of its tests' runs (`declared`, `project(runs=…)`), where it did, and all that
    the verdict rests on (`notes`), each `{"text", "warns"}` as `eess check --format json` writes it, `warns` where it may
    be wrong."""

    def __init__(
        self,
        findings: Sequence[eess.Finding],
        evidence: Mapping[str, Any],
        left_out: Sequence[Mapping[str, Any]],
        declared: Mapping[str, Any] | None,
        notes: Sequence[Mapping[str, Any]],
    ) -> None:
        super().__init__(findings, evidence)
        self.left_out: list[dict[str, Any]] = [dict(entry) for entry in left_out]
        self.declared: dict[str, Any] | None = dict(declared) if declared is not None else None
        self.notes: list[dict[str, Any]] = [dict(note) for note in notes]


def listed(option: str, given: list[str] | tuple[str, ...]) -> list[str] | tuple[str, ...]:
    """The texts an option lists, as given. One text alone is refused, with the form to write: its letters would be the texts."""
    __tracebackhide__ = True
    if isinstance(given, str):
        raise TypeError(f"`{option}` takes a list of texts, and was given one text: write `{option}=[{json.dumps(given, ensure_ascii=False)}]`")
    return given


def _listed(option: str, given: list[str] | tuple[str, ...]) -> list[str] | None:
    """The texts an option of `project()` lists, or `None` where it is left out."""
    return None if not_given(option, listed(option, given)) else list(given)


class Project(Dialect, InPlan):
    """The project a rule judges: its folder, the folders scripts run from, the files it leaves out,
    and how a workspace of several members runs its tests (`runs`, which the roots read and the plan
    does not carry). Its rules share one engine handle, whose read of the project is checked against the
    disk for each rule; so are the paths its roots were derived from, which are derived again where one changed
    (bugs 0797 and 0832). The interpreter's environment is read again for each rule, but once in a run of `eess check`.
    `clear()` forgets them all. Within one run of `eess check` the handle is the run's, shared by every project of it, so
    two rule files that name the same project read it once (bug 1083).

    Its folder is the one the process stood in when it was made, as a TypeScript project's is and a corpus's: a rule judged
    after an `os.chdir()`, of any thread's, is judged on its own project (bug 0965). Its report shows each path from the folder
    the process stands in by then, where a reader follows it, as a rule of every dialect's does."""

    host = HOST

    def __init__(
        self,
        root: str = UNSET,
        script_dirs: list[str] | tuple[str, ...] = UNSET,
        ignore: list[str] | tuple[str, ...] = UNSET,
        runs: Literal["members", "together"] = UNSET,
    ) -> None:
        __tracebackhide__ = True
        self.root: str | None = None if not_given("root", root) else root
        try:
            #: The folder the process stood in then, which every request's paths are read from.
            self._from = os.getcwd()
        except FileNotFoundError:
            raise Refused("project", "no-working-directory", "the folder this process stands in is no longer there, and a project is "
                          "read from it: move to one that is (`os.chdir()`), or start again from there") from None
        self.script_dirs = _listed("script_dirs", script_dirs)
        self.ignore = _listed("ignore", ignore)
        self.runs: Literal["members", "together"] | None = None if not_given("runs", runs) else runs
        self._roots: _roots.Roots | None = None
        self._engine: eess_binding.Engine | None = None
        #: What the roots, and each environment, were derived from, which the engine holds to the disk (bug 0797): each by
        #: its own, so a change to one's inputs derives that one again and not the others (bug 0831).
        self._roots_read: _roots.Read | None = None
        #: The folder the roots were derived in, as it resolved then: a root that is a link may name another since (the
        #: enforcement review of #399, its P3b).
        self._roots_folder: Path | None = None

    def chain(self) -> list[dict[str, Any]]:
        options = {"root": self.root, "scriptDirs": self.script_dirs, "ignore": self.ignore}
        return steps_of([("project", ({name: value for name, value in options.items() if value is not None},))])

    def in_plan(self, writing: Writing | None = None) -> dict[str, Any]:
        return {"chain": self.chain()}

    def folder(self) -> Path:
        """The project's folder, from the folder it was made in."""
        return Path(self._from, self.root if self.root is not None else ".").resolve()

    def written(self, path: str) -> str:
        """A path from the project's folder (a root's, a run's), written from the folder the project was made
        in: a request is read from there, so the root is applied once (bug 0787). A path inside the project is written under the root as the plan writes it, so the engine sees it in
        the project. One that climbs (`..`), from a root that climbs or out of the project's folder, is read where the
        operating system reads it, from the folder's real path: `..` is never cancelled against a name as text, which
        through a link names another folder (the enforcement review of bug 0787, its B1)."""
        root = self.root if self.root is not None else "."
        if ".." in PurePosixPath(path).parts or ".." in PurePath(root).parts:
            return Path(os.path.relpath((self.folder() / path).resolve(), self._from)).as_posix()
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
        environment = kept_in_run(("eess-py", "environment", names), lambda: _environment.read(names))
        if not _environment.asks_what_classes_extend(plan):
            return environment
        return {**environment, "compiled_classes": kept_in_run(("eess-py", "compiled-classes"), _environment.read_classes)}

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
        request = _KERNELS.request("derived", cwd=self._from, derived=read.request())
        try:
            answer = eess_binding.answered(self.engine.judge(json.dumps(request)))
            return "stdout" in answer and json.loads(answer["stdout"]).get("holds") is True
        except (ValueError, UnicodeError):
            return False

    #: Its engine ends a rule in the request that judges it, for the waivers are in the read that judged (until task 99).
    ends = True

    def request(self, plan: Mapping[str, Any], writing: Writing, environment: Mapping[str, Any] | None = None) -> dict[str, Any]:
        """The request the engine judges a rule by (`eess-py-rule`): its plan, the environment of the
        interpreter running this (or the one given), the roots every run of pytest shares, each run with
        the roots it adds, and what the caller declared of the runs (plan 0686, task 97); read from the
        folder the project was made in, and shown from where the process stands (`reportFrom`). Every verdict is judged from this
        request, so it asks first whether what the roots and the environment were derived from still holds (`fresh()`;
        the enforcement review of #399, its re-check's N2)."""
        self.fresh()
        roots = self.roots()
        written = self.written
        # A folder every run has that a run of pytest puts on the path too is a root for both reasons (`together()`).
        both = {root.path: root for root in roots.together()}
        shared = [{**both[root.path].request(), "path": written(root.path)} for root in roots.shared]
        request = _ASKER.request(
            "rule",
            cwd=self._from,
            plan=dict(plan),
            environment=dict(environment) if environment is not None else self.environment(plan),
            roots=shared,
            host=HOST,
            **self._shown_from(),
        )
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
        if roots.install is not None:
            request["install"] = roots.install
        return request

    def _shown_from(self) -> dict[str, str]:
        """Where the process stands, for the report's paths, where that is another folder than the project was made in: said from
        that one, a path would name another file of the same place here. One that is no longer there leaves the project's."""
        try:
            here = os.getcwd()
        except FileNotFoundError:
            return {}
        return {} if here == self._from else {"reportFrom": here}

    def of_a_function(self, function: Callable[..., object]) -> str:
        """A rule names a function of the author's or of a library by a text. One of eess-py's own was given in place of what it
        makes (`stdlib` for `stdlib()`), and is told nothing of names."""
        if str(getattr(function, "__module__", "")).split(".")[0] == "eess_py":
            return ""
        return ': a rule names a function or a class by its dotted name, a text ("subprocess.run")'

    def reader(self, plan: Mapping[str, Any], writing: Writing) -> Reader:
        """A rule's functions are asked about its subject's elements, each sent as that subject's record (`steps.json`, `elements`)."""
        return Reader(_ELEMENT[plan["chain"][0]["name"]])

    def writing(self) -> Writing:
        """A plan for eess-py's engine, which reads no combination of predicates: `and_()`, `or_()` and `not_()` over the author's own
        are one predicate to it, which the kernel judges on this host (plan 1068)."""
        return Combining()

    def refused(self, plan: Mapping[str, Any], writing: Writing) -> str | None:
        """A condition over all the elements at once, which the engine refuses when the rule is judged (task 109): said as it is
        written, with the form to write."""
        last = plan["chain"][-1]
        written = last["args"][0] if last["name"] == "satisfy" and last["args"] else {}
        if written.get("as") != "condition" or "each" in written:
            return None
        return ('a condition of your own judges one element at a time here: write `define_condition("…", each(test, "what a finding says"))`, with '
                "a `test` that answers True or False of one element. One over all the elements at once is not there yet.")

    def sentence(self, plan: Mapping[str, Any], writing: Writing) -> object:
        request = _ASKER.request("rule", cwd=self._from, plan=dict(plan), describe=True)
        described = internal.asked(eess_binding.judge, request, "(no id)").get("described")
        return described.get("rule") if isinstance(described, Mapping) else None

    @property
    def engine(self) -> eess_binding.Engine:
        """The engine handle its rules are judged on: it reads the project once for all of them. Within one `eess check`
        run it is the run's one handle (`one_run()`), so the rule files of one project are answered from one read, though
        each calls `project()` for itself (bug 1083): the handle keeps a read by what it was read with (the folder,
        `script_dirs`, `ignore`, the roots, the runs and the environment), and checks it against the disk for each rule, so
        two projects that are read otherwise share nothing. The run's handle is asked of the run each time and never kept
        on the project, so nothing of the run is held when it ends, and a project that was judged before the run is judged
        on the run's handle within it. Outside a run a project keeps a handle of its own."""
        if _in_a_run():
            return kept_in_run(("eess-py", "engine"), eess_binding.Engine)
        if self._engine is None:
            self._engine = eess_binding.Engine()
        return self._engine

    def clear(self) -> None:
        """Forgets what was read: the project the handle keeps and the roots. Within one `eess check` run the handle is the
        run's, so every project of the run reads again."""
        if _in_a_run():
            self.engine.clear()
        if self._engine is not None:
            self._engine.clear()
        self._roots = None
        self._roots_read = None
        self._roots_folder = None

    def __repr__(self) -> str:
        return f"project({json.dumps(self.chain()[0]['args'][0])})"


def _of_a_function(sent: Mapping[str, Any]) -> Element:
    function = Function._of(dict(sent))
    return Element(function, function.file, function.line, function.qualname)


def _of_a_call(sent: Mapping[str, Any]) -> Element:
    """Its record says no name: the engine, which knows what it calls, names it in a finding, and a refusal says where it is."""
    call = Call._of(dict(sent))
    return Element(call, call.file, call.line, "a call")


#: How an element of each subject that a function of the author's may judge is read.
_ELEMENT = {"functions": _of_a_function, "calls": _of_a_call}


class Terminals(internal.Terminals):
    """A rule of eess-py's, judged by its terminals, which are the runtime's: `.check()` raises `ArchRuleError` (an
    `AssertionError`) with the kernel's report where the rule fails, `.warn()` writes the report and raises only for what no
    warning may pass, and `.violations()` returns the findings with the evidence beside them."""

    _dialect: Project

    @property
    def project(self) -> Project:
        return self._dialect

    def request(self, environment: Mapping[str, Any] | None = None) -> dict[str, Any]:
        """The request the engine judges this rule by, `Project.request`'s, with the environment of the interpreter running
        this or the one given."""
        writing = self._dialect.writing()
        return self._dialect.request({"chain": self._chain(writing)}, writing, environment)

    if TYPE_CHECKING:
        def violations(self) -> Receipt: ...

    def _receipt(self, said: Mapping[str, Any]) -> Receipt:
        return Receipt(super()._receipt(said), said["result"]["evidence"], said.get("leftOut", []), said.get("declared"),
                       [{"text": note["text"], "warns": note["warns"]} for note in said.get("notes", [])])

    def _terminal(self, terminal: str, format: Format = UNSET) -> dict[str, Any]:
        said = super()._terminal(terminal, format)
        # Of what a verdict rests on, what may be wrong is warned beside a green, and `violations()` hands it back
        # instead; the rest is said by the report that shows a finding, by `rules_test()` in the test's own output,
        # and by `eess check`.
        if terminal != "violations":
            for note in said.get("notes", []):
                if note["warns"]:
                    warnings.warn(note["text"], DeclarationContradicted, skip_file_prefixes=OURS)
        return said
