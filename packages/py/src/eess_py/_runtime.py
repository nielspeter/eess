"""eess-py's runtime (ADR-027 clause 2; plan 0686, task 81): what the generated builder
(`eess_py._builder`) stands on, written by hand once. It holds a rule as the steps of its plan,
encodes each value as the plan writes it (a project and a made value as the chain that made them, an
option as its key in TypeScript's spelling, an option left out as absent, never `null`), and turns a
rule into the request the engine judges: its plan, the environment of the interpreter that runs it
(`eess_py._environment`) and the roots derived from its project (`eess_py._roots`). It judges nothing:
`.check()` and `eess check` are tasks 56 and 57. Standard library only."""

from __future__ import annotations

import json
import os
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any, Literal, Self

from eess_py import _environment, _roots

__all__ = ["Chain", "Made", "Project", "Step"]

#: A step of a plan: its name, as the plan writes it, and its arguments, as the runtime encodes them.
Step = tuple[str, tuple[Any, ...]]


def _value(value: object) -> Any:
    """A value as the plan writes it."""
    if isinstance(value, (Made, Project)):
        return {"chain": value.chain()}
    if isinstance(value, Mapping):
        return {str(k): _value(v) for k, v in value.items() if v is not None}
    if isinstance(value, (list, tuple)):
        return [_value(v) for v in value]
    if value is None:
        raise ValueError("a plan writes an absent value by leaving it out, never as null")
    if isinstance(value, (str, bool, int, float)):
        return value
    raise TypeError(f"{type(value).__name__} is no value a plan writes")


def _steps(steps: Sequence[Step]) -> list[dict[str, Any]]:
    return [{"name": name, "args": [_value(a) for a in args]} for name, args in steps]


class Project:
    """The project a rule judges: its folder, the folders scripts run from, the files it leaves out,
    and how a workspace of several members runs its tests (`runs`, which the roots read and the plan
    does not carry)."""

    def __init__(
        self,
        root: str | None = None,
        script_dirs: Sequence[str] | None = None,
        ignore: Sequence[str] | None = None,
        runs: Literal["members", "together"] | None = None,
    ) -> None:
        self.root = root
        self.script_dirs = list(script_dirs) if script_dirs is not None else None
        self.ignore = list(ignore) if ignore is not None else None
        self.runs = runs

    def chain(self) -> list[dict[str, Any]]:
        options = {"root": self.root, "scriptDirs": self.script_dirs, "ignore": self.ignore}
        return _steps([("project", (options,))])

    def folder(self) -> Path:
        """The project's folder, from the folder the rules run in."""
        return Path(self.root if self.root is not None else ".").resolve()

    def roots(self) -> _roots.Roots:
        """Its roots, each with its reason (ADR-026 clause 2), derived each time they are asked for."""
        return _roots.roots(self.folder(), script_dirs=self.script_dirs or (), runs=self.runs)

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


class Chain:
    """A rule as it is written, step by step: each step makes a new chain, so a chain written once can
    start several rules."""

    def __init__(self, project: Project, steps: tuple[Step, ...]) -> None:
        self._project = project
        self._steps = steps

    @classmethod
    def _start(cls, subject: str, project: Project) -> Self:
        return cls(project, ((subject, (project,)),))

    def _step(self, name: str, *args: Any) -> Self:
        return type(self)(self._project, (*self._steps, (name, args)))

    def _to[C: Chain](self, kind: type[C], name: str, *args: Any) -> C:
        return kind(self._project, (*self._steps, (name, args)))

    @property
    def project(self) -> Project:
        return self._project

    def plan(self) -> dict[str, Any]:
        """The rule's plan (`eess-plan/1`'s `plan`), as TypeScript's builder would write it."""
        return {"chain": _steps(self._steps)}

    def request(
        self, run: _roots.Run | None = None, environment: Mapping[str, Any] | None = None
    ) -> dict[str, Any]:
        """The request the engine judges this rule by (`eess-py-rule`): its plan, the environment of the
        interpreter running this (or the one given), and the project's roots, for `run` where it is given,
        else every root in one list (`Roots.together()`). Several runs in one receipt are task 97's."""
        plan = self.plan()
        roots = self._project.roots()
        chosen = roots.of(run) if run is not None else roots.together()
        return {
            "version": "eess-plan/1",
            "dialect": "eess-py",
            "op": "rule",
            "cwd": os.fspath(self._project.folder()),
            "plan": plan,
            "environment": dict(environment) if environment is not None else _environment.for_rule(plan),
            "roots": [root.request() for root in chosen],
        }

    def __repr__(self) -> str:
        return f"{type(self).__name__}({json.dumps(self.plan())})"
