"""What only the interpreter knows, read from it and handed to the engine as data (ADR-026 clause 1;
plan 0686, task 49). The engine never starts an interpreter and never guesses one, so the host reads,
from the interpreter that runs the rules, as `python -I` gives it (no `PYTHONPATH`, no script folder,
no user site, so a request never depends on the caller's shell):

- `version_info`, `unidata_version`;
- `sys_path`;
- `builtin_module_names`, the frozen module and frozen package names, `stdlib_module_names`;
- `extension_suffixes`;
- `meta_path_finders`: the finders on `sys.meta_path` that are not importlib's own, by class name;
- `pth_import_lines`: the lines of the site folders' `.pth` files that run code;
- `builtin_names`: `dir(builtins)`;
- `named_stdlib_modules`: for each dotted name a rule asks for of what a module defines (the steps
  `DEFINITION_STEPS` names) whose first part is the standard library's, each module it lies in, by
  its dotted name, with `dir()` of it and the next part of the name where the module serves it;
  `None` for one that cannot be imported here (another platform's). Never a module of anybody
  else's: importing one runs its code.

It is read in a child interpreter, `sys.executable -I -B` unless another is named, for no other
reading gives `-I`'s path from inside a process that `PYTHONPATH`, a script's folder or pytest has
changed; one child per reading. As `native/conformance/record/py/rules.py` and `wide_resolve.py` read
it, which the tests compare. Standard library only."""

from __future__ import annotations

import json
import subprocess
import sys
from collections.abc import Iterable, Mapping
from typing import Any, Final, TypedDict

from eess_py import _roots, _steps
from eess_py._refusals import ArchConfigError

__all__ = ["DEFINITION_STEPS", "Environment", "EnvironmentNotRead", "for_rule", "names_asked", "read"]

#: The steps whose arguments name what a module defines (`"names": "definition"`): what
#: `named_stdlib_modules` is read for. Generated from eess-py's description (`eess_py._steps`).
DEFINITION_STEPS: Final = _steps.DEFINITION_STEPS


class Environment(TypedDict):
    """`eess-py-environment` of `native/conformance/eess-plan-1.schema.json`, as a rule's request
    carries it."""

    version_info: list[int]
    unidata_version: str
    sys_path: list[str]
    builtin_module_names: list[str]
    frozen_module_names: list[str]
    frozen_package_names: list[str]
    stdlib_module_names: list[str]
    extension_suffixes: list[str]
    meta_path_finders: list[str]
    pth_import_lines: list[str]
    builtin_names: list[str]
    named_stdlib_modules: dict[str, list[str] | None]


class EnvironmentNotRead(ArchConfigError, RuntimeError):
    """The interpreter could not be asked: it is not there, or its reading failed. A rule is never
    judged on an environment guessed in its place: a refusal by name, `environment-not-read`."""

    reason = "environment-not-read"


# Runs in the interpreter read, `-I -B`, the names asked on stdin. The names are imported first, with
# no module imported before them but those `rules.py`'s reading imports, for what a module holds can
# depend on what was imported before it (`importlib.machinery` is an attribute of `importlib` only
# once it is imported). Its last line of output is the answer: an imported module may print.
READ: Final = r"""
import contextlib, importlib, io, json, sys, warnings

warnings.simplefilter("ignore")
named = {}
for name in json.load(sys.stdin):
    parts = name.split(".")
    if parts[0] not in sys.stdlib_module_names:
        continue
    for n in range(1, len(parts) + 1):
        module = ".".join(parts[:n])
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                held = importlib.import_module(module)
                more = {each for each in parts[n:n + 1] if hasattr(held, each)}
        except ModuleNotFoundError as error:
            if n == 1 or error.name != module:
                named[module] = None
            # Else no module of that name is there: what is past the one before it is a name in it.
            break
        except Exception:
            named[module] = None
            break
        named[module] = sorted({*(named.get(module) or ()), *dir(held), *more})

import _imp, builtins, importlib.machinery as machinery, os, site, unicodedata

own = ("_frozen_importlib", "_frozen_importlib_external")
finders = []
for finder in sys.meta_path:
    kind = finder if isinstance(finder, type) else type(finder)
    if kind.__module__ not in own:
        finders.append(f"{kind.__module__}.{kind.__qualname__}")
lines = []
# What the path rests on, named for the host to stamp (bugs 0797 and 0832): each site folder, listed for its `.pth`
# files, each of those, each folder a `.pth` line names (`site` puts it on the path only if it exists), and the venv's
# `pyvenv.cfg`.
folders, files = [], [os.path.join(sys.prefix, "pyvenv.cfg")]
for folder in site.getsitepackages():
    if os.path.isdir(folder):
        folders.append(folder)
        for name in sorted(os.listdir(folder)):
            if name.endswith(".pth"):
                files.append(os.path.join(folder, name))
                with open(os.path.join(folder, name), encoding="utf-8", errors="replace") as pth:
                    for line in pth:
                        if line.startswith(("import ", "import\t")):
                            lines.append(line.rstrip("\n"))
                        elif line.strip() and not line.startswith("#"):
                            files.append(os.path.abspath(os.path.join(folder, line.rstrip())))
    else:
        files.append(folder)
print()
print(json.dumps({
    "version_info": list(sys.version_info[:3]),
    "unidata_version": unicodedata.unidata_version,
    "sys_path": list(sys.path),
    "builtin_module_names": sorted(sys.builtin_module_names),
    "frozen_module_names": sorted(_imp._frozen_module_names()),
    "frozen_package_names": sorted(n for n in _imp._frozen_module_names() if _imp.is_frozen_package(n)),
    "stdlib_module_names": sorted(sys.stdlib_module_names),
    "extension_suffixes": list(machinery.EXTENSION_SUFFIXES),
    "meta_path_finders": finders,
    "pth_import_lines": lines,
    "builtin_names": sorted(dir(builtins)),
    "named_stdlib_modules": named,
    "read": {"folders": folders, "files": files},
}))
"""


def dotted(text: object) -> bool:
    """A dotted name, as the engine and the reference evaluator read one: identifiers joined by dots."""
    return isinstance(text, str) and all(part.isidentifier() for part in text.split("."))


def names_asked(plan: Mapping[str, Any]) -> list[str]:
    """The dotted names a rule's plan asks for of what modules define: each argument of a step of
    `DEFINITION_STEPS` that is one, in the plan's order."""
    chain = plan.get("chain")
    if not isinstance(chain, list):
        raise ValueError("a plan with no `chain`")
    return [
        text
        for step in chain[1:]
        if isinstance(step, Mapping) and step.get("name") in DEFINITION_STEPS
        for text in step.get("args", [])
        if dotted(text)
    ]


def read(names: Iterable[str] = (), python: str | None = None, record: _roots.Read | None = None) -> Environment:
    """The environment of `python` (by default the interpreter running this), with
    `named_stdlib_modules` for `names` (none by default: `{}`). Into `record`, what the path it gives rests on:
    the site folders and their `.pth` files, each folder a `.pth` line names, and the venv's `pyvenv.cfg` (bugs 0797 and
    0832). They are stamped after the interpreter read them, so each is stamped with its times (`listed`, a folder as a
    file): a change after `record` began is then younger than the racily-clean rule trusts, whatever the path is. A
    folder stamped only for what it is keeps no times, and one made in that gap would vouch for an environment that
    lacks it (the enforcement review of #399, its re-check's N1)."""
    interpreter = python if python is not None else sys.executable
    if not interpreter:
        raise EnvironmentNotRead("this process names no interpreter (`sys.executable` is empty) to read")
    asked = json.dumps(sorted(set(names)))
    try:
        ran = subprocess.run(
            [interpreter, "-I", "-B", "-c", READ], input=asked, capture_output=True, text=True, encoding="utf-8"
        )
    except OSError as error:
        raise EnvironmentNotRead(f"{interpreter} does not run: {error}") from error
    if ran.returncode != 0:
        said = ran.stderr.strip().splitlines()[-1:] or [f"exit {ran.returncode}"]
        raise EnvironmentNotRead(f"{interpreter} -I could not read its environment: {said[0]}")
    said = json.loads(ran.stdout.splitlines()[-1])
    read_from = said.pop("read", {})
    if record is not None:
        for path in [*read_from.get("folders", []), *read_from.get("files", [])]:
            record.saw(path, _roots.LISTED)
    environment: Environment = said
    return environment


def for_rule(plan: Mapping[str, Any], python: str | None = None) -> Environment:
    """The environment a rule's request carries: `read()` for the names its plan asks for."""
    return read(names_asked(plan), python)
