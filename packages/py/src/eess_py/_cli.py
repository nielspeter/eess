"""`eess check <rules.py>…` (plan 0686, task 57): each rule file loaded with `importlib`, as `python
<file>` runs it (its folder first on the path while it loads), each rule of its `RULES` judged on its
project's handle, and the end of the run handed to the kernel, which gates, reports and says what was
checked as eess-ts's `check` does: its exit code is the kernel's, 1 where an error is left and 0 where
none is.

A rule file holds its rules in `RULES`, a list (or a function returning one), as an eess-ts rule file's
default export holds its builders: a rule bound anywhere else is not one of the file's, so a helper's
chain is never judged by being named. A file that defines no `RULES`, or an entry that is no rule, is a
configuration finding of the file's; a file that does not load is one too, its error named and no
stack written; a rule the engine refuses is a finding naming the refusal, and fails the run as a
violation does. Until eess's own Python distribution (plan 0686, task 89) ships the command, it ships
with eess-py as the console script `eess`. Standard library and `eess_binding` only."""

from __future__ import annotations

import importlib.metadata
import importlib.util
import json
import os
import sys
import time
import traceback
import warnings
from collections.abc import Sequence
from pathlib import Path
from types import ModuleType
from typing import Any

import eess_binding

from eess_py._refusals import ArchConfigError, EngineFault
from eess_py._runtime import DeclarationContradicted, Terminals

__all__ = ["main"]

USAGE = """Usage: eess check [--format terminal|json|github|auto] <rules.py>...

Judges the rules each file holds in `RULES` (a list of rules, or a function returning one), from the
folder it is run in, which is where `project(".")` points. Exits 1 where a finding is left, 0 where none is.

  eess check tools/arch_rules.py
  eess --version"""

FORMATS = ("terminal", "json", "github", "auto")


def main(argv: Sequence[str] | None = None) -> int:
    """The command line: its exit code."""
    args = list(sys.argv[1:] if argv is None else argv)
    if args in (["--help"], ["-h"]) or args == []:
        print(USAGE)
        return 0 if args else 1
    if args == ["--version"]:
        print(_version())
        return 0
    command, rest = args[0], args[1:]
    if command != "check":
        print(f'Error: Unknown command "{command}". Use --help for usage.', file=sys.stderr)
        return 1
    format = "auto"
    files: list[str] = []
    while rest:
        arg = rest.pop(0)
        if arg == "--format":
            if not rest or rest[0] not in FORMATS:
                print(f"Error: --format takes one of {', '.join(FORMATS)}.", file=sys.stderr)
                return 1
            format = rest.pop(0)
        elif arg.startswith("--format="):
            format = arg.split("=", 1)[1]
            if format not in FORMATS:
                print(f"Error: --format takes one of {', '.join(FORMATS)}.", file=sys.stderr)
                return 1
        elif arg.startswith("-"):
            print(f'Error: Unknown option "{arg}". Use --help for usage.', file=sys.stderr)
            return 1
        else:
            files.append(arg)
    if not files:
        print("Error: name the rule files to check: eess check <rules.py>...", file=sys.stderr)
        return 1
    return check(files, format)


def check(files: Sequence[str], format: str = "auto") -> int:
    """`eess check`: each file's rules judged, the run ended by the kernel. Its exit code."""
    started = int(time.time() * 1000)
    rule_files = [_rule_file(file) for file in files]
    run = eess_binding.Engine()
    request = {
        "version": "eess-plan/1",
        "dialect": "eess",
        "op": "run",
        "run": "eess",
        "cwd": os.getcwd(),
        "env": eess_binding.environment(),
        "stdoutIsTerminal": sys.stdout.isatty(),
        "format": _resolved(format),
        "started": started,
        "ruleFiles": rule_files,
    }
    answer = eess_binding.parse(run.judge(json.dumps(request)))
    if "stdout" not in answer:
        detail = answer.get("detail", answer)
        print(f"eess: the run could not be ended ({answer.get('declined') or answer.get('fault')}): {detail}", file=sys.stderr)
        return 1
    said = json.loads(answer["stdout"])
    for stream, text in said.get("writes", []):
        if isinstance(text, str):
            (sys.stdout if stream == "stdout" else sys.stderr).write(text)
    if "raise" in said:
        print(f"eess: {said['raise'].get('message', said['raise'])}", file=sys.stderr)
        return 1
    count = said.get("count")
    return 1 if not isinstance(count, int) or count > 0 else 0


def _rule_file(file: str) -> dict[str, Any]:
    """One rule file as the command found it: what loading it raised, or each rule's receipt, or what
    judging it raised, as the kernel's run reads them."""
    try:
        rules = _rules(_load(Path(file)), file)
    except ArchConfigError as error:
        return {"file": file, "threw": _config(error.subject or "RULES", error)}
    except Exception as error:  # noqa: BLE001 - whatever a rule file raises is a finding of the file's
        return {"file": file, "threw": {"error": _said(error, file)}}
    builders: list[dict[str, Any]] = []
    for rule in rules:
        try:
            # What a green rests on the kernel says beside the run's summary, not as a warning of each rule's.
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", DeclarationContradicted)
                said = rule._terminal("violations", None)
        except ArchConfigError as error:
            builders.append({"threw": _config(error.subject or rule.id or "(no id)", error)})
            continue
        except EngineFault as error:
            builders.append({"threw": {"error": str(error)}})
            continue
        except Exception as error:  # noqa: BLE001 - what judging a rule raised is a finding of the file's, never a stack
            builders.append({"threw": {"error": _said(error, file)}})
            continue
        result = said.get("result") or {}
        builder: dict[str, Any] = {"receipt": {"violations": result.get("violations", []), "evidence": result.get("evidence")}}
        if "declared" in said:
            builder["declared"] = said["declared"]
        builders.append(builder)
    return {"file": file, "builders": builders}


def _load(path: Path) -> ModuleType:
    """The rule file `path`, run as a module of its own, its folder first on the path while it runs."""
    spec = importlib.util.spec_from_file_location(f"eess_rules_{abs(hash(str(path.resolve())))}", path)
    if spec is None or spec.loader is None:
        raise ArchConfigError(f"{path} is no Python file eess can load", reason="rule-file-not-loaded", subject=str(path))
    module = importlib.util.module_from_spec(spec)
    folder = str(path.resolve().parent)
    sys.path.insert(0, folder)
    try:
        spec.loader.exec_module(module)
    finally:
        if sys.path and sys.path[0] == folder:
            del sys.path[0]
    return module


def _rules(module: ModuleType, file: str) -> list[Terminals]:
    """The rules a rule file holds in `RULES`: a list or tuple of rules, or a function that returns one.
    Anything else is the file's configuration finding, never a rule passed over."""
    if not hasattr(module, "RULES"):
        raise ArchConfigError(
            f'Rule file "{file}" defines no RULES: hold its rules in a module-level list, '
            "`RULES = [rule1, rule2]`, as eess check and pytest read them.",
            reason="rule-file-has-no-rules",
            subject="RULES",
        )
    held = module.RULES
    if callable(held):
        held = held()
    if not isinstance(held, (list, tuple)):
        raise ArchConfigError(
            f'Rule file "{file}": RULES is {type(held).__name__}, not a list of rules.',
            reason="rule-file-has-no-rules",
            subject="RULES",
        )
    rules: list[Terminals] = []
    for index, item in enumerate(held):
        if not isinstance(item, Terminals):
            raise ArchConfigError(
                f'Rule file "{file}": RULES[{index}] is not a rule (got {type(item).__name__}). Every entry must be a '
                "rule with a condition, `modules(p).that()…should()…`; a chain with no condition is none.",
                reason="rule-file-has-no-rules",
                subject="RULES",
            )
        rules.append(item)
    return rules


def _config(subject: str, error: ArchConfigError) -> dict[str, Any]:
    return {"config": {"subject": subject, "message": str(error), "cause": None}}


def _said(error: BaseException, file: str) -> str:
    """What a rule file raised, as one line: its kind, its words, and where in the file it was raised."""
    where = ""
    resolved = str(Path(file).resolve())
    for frame in reversed(traceback.extract_tb(error.__traceback__)):
        if frame.filename == resolved:
            where = f" (at {file}:{frame.lineno})"
            break
    return f"{type(error).__name__}: {error}{where}"


def _resolved(format: str) -> str:
    """`auto` as the kernel tells it (`detectFormat()`): GitHub's annotations in a GitHub Actions run."""
    if format != "auto":
        return format
    request = {"version": "eess-plan/1", "dialect": "eess", "op": "call", "function": "detectFormat",
               "args": [eess_binding.environment()], "cwd": os.getcwd()}
    try:
        said = json.loads(eess_binding.parse(eess_binding.judge(json.dumps(request)))["stdout"])
    except (KeyError, ValueError):
        return "terminal"
    value = said.get("value")
    return value if value in ("terminal", "github", "json") else "terminal"


def _version() -> str:
    try:
        return importlib.metadata.version("eess-py")
    except importlib.metadata.PackageNotFoundError:
        return "unknown"


if __name__ == "__main__":
    sys.exit(main())
