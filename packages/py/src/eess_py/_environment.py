"""What only the interpreter knows, read from it and handed to the engine as data (ADR-026 clause 1;
plan 0686, task 49). The engine never starts an interpreter and never guesses one, so the host reads,
from the interpreter that runs the rules, as `python -I` gives it (no `PYTHONPATH`, no script folder,
no user site, so a request never depends on the caller's shell):

- `version_info`, `unidata_version`;
- `sys_path`;
- `builtin_module_names`, the frozen module and frozen package names, `stdlib_module_names`;
- `extension_suffixes`;
- `meta_path_finders`: the finders on `sys.meta_path` that are not importlib's own, by class name;
- `pth_import_lines`: the lines of the site folders' `.pth` files that run code, and `pth_import_files` those files' names;
- `builtin_names`: `dir(builtins)`;
- `named_stdlib_modules`: for each dotted name a rule asks for of what a module defines (the steps
  `DEFINITION_STEPS` names, and the options `DEFINITION_OPTIONS` does) whose first part is the standard library's, each module it lies in, by
  its dotted name, with `dir()` of it and the next part of the name where the module serves it;
  `None` for one that cannot be imported here (another platform's). Never a module of anybody
  else's: importing one runs its code;
- `compiled_classes`, for a rule that asks what a class extends (the steps `CLASS_STEPS` names) and for no other: of
  `builtins` and of each compiled module of the standard library, its classes, each with what it is and extends, itself
  first, by the names that these modules have for them; or, of a module that cannot be imported here, why. No source says it.

It is read in a child interpreter, `sys.executable -I -B` unless another is named, for no other
reading gives `-I`'s path from inside a process that `PYTHONPATH`, a script's folder or pytest has
changed; one child per reading, and another for `compiled_classes`. As `native/conformance/record/py/rules.py` and `wide_resolve.py` read
it, which the tests compare. Standard library only."""

from __future__ import annotations

import json
import signal
import subprocess
import sys
from collections.abc import Iterable, Mapping
from typing import Any, Final, NotRequired, TypedDict

from eess import ArchConfigError
from eess.internal import refusing

from eess_py import _steps

__all__ = ["CLASS_STEPS", "DEFINITION_OPTIONS", "DEFINITION_STEPS", "CompiledClasses", "Environment", "EnvironmentNotRead", "asks_what_classes_extend", "for_rule",
           "names_asked", "read", "read_classes"]

__tracebackhide__ = refusing

#: The steps whose arguments name what a module defines (`"names": "definition"`, or `"class"`): what
#: `named_stdlib_modules` is read for. Generated from eess-py's description (`eess_py._steps`).
DEFINITION_STEPS: Final = _steps.DEFINITION_STEPS

#: The options of a step that do, each a list of names.
DEFINITION_OPTIONS: Final = _steps.DEFINITION_OPTIONS

#: Those of them that ask whose base it is (`"names": "class"`): what `compiled_classes` is read for.
CLASS_STEPS: Final = _steps.CLASS_STEPS

#: Of each compiled module, its classes with what each is and extends, or why it has none here.
CompiledClasses = dict[str, dict[str, list[str]] | str]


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
    pth_import_files: list[str]
    builtin_names: list[str]
    named_stdlib_modules: dict[str, list[str] | None]
    compiled_classes: NotRequired[CompiledClasses]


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
lines, files = [], []
for folder in site.getsitepackages():
    if os.path.isdir(folder):
        for name in sorted(os.listdir(folder)):
            if name.endswith(".pth"):
                with open(os.path.join(folder, name), encoding="utf-8", errors="replace") as pth:
                    run = [line.rstrip("\n") for line in pth if line.startswith(("import ", "import\t"))]
                lines += run
                files += [name] if run else []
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
    "pth_import_files": files,
    "builtin_names": sorted(dir(builtins)),
    "named_stdlib_modules": named,
}))
"""

# Runs in the interpreter read, `-I -S -B`: without `site`, its path is Python's own folders alone, so that no module of
# anybody else's is found, whatever its name. Its answers go by a way of their own, for a compiled module may write to stdout
# as it is imported; and what reads stdin reads nothing. It says which module it is about to import, so that one that ends the
# interpreter is known, and leaves by `_exit`, so that nothing that a module left to be done ends it otherwise.
READ_CLASSES: Final = r"""
import os, sys

answers = os.fdopen(os.dup(1), "w", encoding="utf-8")
os.dup2(2, 1)

import importlib, json, warnings
from importlib.machinery import ExtensionFileLoader, PathFinder

left_out = json.load(sys.stdin)
os.dup2(os.open(os.devnull, os.O_RDONLY), 0)
warnings.simplefilter("ignore")


def say(said):
    print(json.dumps(said), file=answers, flush=True)


def is_compiled(name):
    if name in sys.builtin_module_names:
        return True
    spec = PathFinder.find_spec(name)
    return spec is not None and isinstance(spec.loader, ExtensionFileLoader)


import builtins

held, modules = {"builtins": builtins}, {}
for name in sorted(sys.stdlib_module_names):
    if name in left_out:
        modules[name] = left_out[name]
    elif is_compiled(name):
        say({"begins": name})
        try:
            held[name] = importlib.import_module(name)
        except BaseException as error:
            modules[name] = f"{type(error).__name__}: {error}"

known = {}
for module, holds in held.items():
    for name, value in sorted(vars(holds).items()):
        if isinstance(value, type) and not name.startswith("__"):
            known.setdefault(value, []).append(name if module == "builtins" else f"{module}.{name}")
# One class is one, whichever module has it: by its own name before another (`OSError`, which `IOError` is too).
known = {value: next((full for full in names if full.rpartition(".")[2] == value.__name__), names[0]) for value, names in known.items()}
for module, holds in held.items():
    modules[module] = {
        name: [known.get(each) or f"{each.__module__}.{each.__qualname__}" for each in value.__mro__]
        for name, value in sorted(vars(holds).items())
        if isinstance(value, type) and not name.startswith("__")
    }
say({"modules": modules})
os._exit(0)
"""


def dotted(text: object) -> bool:
    """A dotted name, as the engine and the reference evaluator read one: identifiers joined by dots."""
    return isinstance(text, str) and all(part.isidentifier() for part in text.split("."))


def names_asked(plan: Mapping[str, Any]) -> list[str]:
    """The dotted names a rule's plan asks for of what modules define: each argument of a step of
    `DEFINITION_STEPS` that is one, and each in an option of `DEFINITION_OPTIONS`, in the plan's order."""
    chain = plan.get("chain")
    if not isinstance(chain, list):
        raise ValueError("a plan with no `chain`")
    asked: list[Any] = []
    for step in chain[1:]:
        if isinstance(step, Mapping):
            args = step.get("args", [])
            asked += args if step.get("name") in DEFINITION_STEPS else []
            options = [option for arg in args if isinstance(arg, Mapping) for option in arg.items()]
            asked += [text for name, texts in options if name in DEFINITION_OPTIONS and isinstance(texts, list) for text in texts]
    return [text for text in asked if dotted(text)]


def asks_what_classes_extend(plan: Mapping[str, Any]) -> bool:
    """Whether a rule's plan asks what a class extends, for which `compiled_classes` is read."""
    chain = plan.get("chain")
    return isinstance(chain, list) and any(isinstance(step, Mapping) and step.get("name") in CLASS_STEPS for step in chain[1:])


def _interpreter(python: str | None) -> str:
    interpreter = python if python is not None else sys.executable
    if not interpreter:
        raise EnvironmentNotRead("this process names no interpreter (`sys.executable` is empty) to read")
    return interpreter


#: How many seconds the interpreter has to say its classes, for which it takes a tenth of one: past them it is waiting, not slow.
CLASSES_WITHIN: Final = 60.0


def _said(printed: str) -> list[dict[str, Any]]:
    """What `READ_CLASSES` has said so far. A line that was not written to its end says nothing."""
    return [json.loads(line) for line in printed.splitlines(keepends=True) if line.endswith("\n")]


def read_classes(python: str | None = None, within: float = CLASSES_WITHIN) -> CompiledClasses:
    """`compiled_classes` of `python` (by default the interpreter running this). A module that ends the interpreter as it is
    imported is left out, with that as the reason, and the rest are asked again without it. One that is not imported `within`
    so many seconds is refused by its name: how long it takes is the machine's, so it is no fact of the environment (ADR-016)."""
    interpreter = _interpreter(python)
    left_out: dict[str, str] = {}
    while True:
        try:
            ran = subprocess.run([interpreter, "-I", "-S", "-B", "-c", READ_CLASSES], input=json.dumps(left_out),
                                 capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=within)
        except OSError as error:
            raise EnvironmentNotRead(f"{interpreter} does not run: {error}") from None
        except subprocess.TimeoutExpired as waited:
            # What was read before the limit is given as bytes, whatever `text` asks for.
            said = _said((waited.stdout or b"").decode("utf-8", "replace"))
            at = f"it was still importing `{said[-1]['begins']}`" if said and "begins" in said[-1] else "it had said nothing"
            raise EnvironmentNotRead(
                f"{interpreter} -I -S could not say what its compiled classes extend: {at} after {within:g} s, and was stopped"
            ) from None
        said = _said(ran.stdout)
        if said and "modules" in said[-1]:
            classes: CompiledClasses = said[-1]["modules"]
            return classes
        begun, ended = said[-1]["begins"] if said else None, _ended(ran.returncode)
        if begun is None or begun in left_out:
            # What a module prints goes to stderr too, so its last line is the reason only before the first of them.
            why = f"it ends as it imports `{begun}`, which it was told to leave out ({ended})" if begun else [ended, *ran.stderr.strip().splitlines()][-1]
            raise EnvironmentNotRead(f"{interpreter} -I -S could not say what its compiled classes extend: {why}")
        left_out[begun] = f"the interpreter ends as it imports it ({ended})"


def _ended(code: int) -> str:
    """How a process ended, by its exit code or by the signal that ended it."""
    named = {each.value: each.name for each in signal.Signals}
    return named.get(-code, f"signal {-code}") if code < 0 else f"exit {code}"


def read(names: Iterable[str] = (), python: str | None = None) -> Environment:
    """The environment of `python` (by default the interpreter running this), with
    `named_stdlib_modules` for `names` (none by default: `{}`)."""
    interpreter = _interpreter(python)
    asked = json.dumps(sorted(set(names)))
    try:
        ran = subprocess.run(
            [interpreter, "-I", "-B", "-c", READ], input=asked, capture_output=True, text=True, encoding="utf-8"
        )
    except OSError as error:
        raise EnvironmentNotRead(f"{interpreter} does not run: {error}") from None
    if ran.returncode != 0:
        said = ran.stderr.strip().splitlines()[-1:] or [f"exit {ran.returncode}"]
        raise EnvironmentNotRead(f"{interpreter} -I could not read its environment: {said[0]}")
    environment: Environment = json.loads(ran.stdout.splitlines()[-1])
    return environment


def for_rule(plan: Mapping[str, Any], python: str | None = None) -> Environment:
    """The environment a rule's request carries: `read()` for the names its plan asks for, and `read_classes()` where it asks
    what a class extends."""
    environment = read(names_asked(plan), python)
    return {**environment, "compiled_classes": read_classes(python)} if asks_what_classes_extend(plan) else environment
