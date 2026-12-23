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
violation does. One command for the rules of every dialect, as `eess-ts check` is in TypeScript: it asks each rule for its
receipt and knows no dialect. Standard library and `eess_binding` only."""

from __future__ import annotations

import importlib.metadata
import importlib.util
import json
import os
import re
import sys
import time
import traceback
from collections.abc import Sequence
from importlib.machinery import SourceFileLoader
from pathlib import Path
from types import ModuleType
from typing import Any

import eess_binding

from eess._engine import asked, reporter, reset
from eess._refusals import ArchConfigError, ArchRuleError, EngineFault, Finding
from eess._runtime import HOST, Terminals, one_run, rules_of

__all__ = ["main"]

USAGE = """Usage: eess check [--format terminal|json|github|auto] <rules.py>...

Judges the rules each file holds in `RULES` (a list of rules, or a function returning one), from the
folder it is run in, which is where `project(".")` points. Exits 1 where a finding is left, 0 where none is.

  eess check tools/arch_rules.py
  eess --version"""

#: A requirement of `eess` itself: what stands on it is a dialect.
_ON_EESS = re.compile(r"eess(?![\w.-])")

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
    waived: list[dict[str, Any]] = []
    notes: list[dict[str, Any]] = []
    try:
        reset()
        # One run of the tool: each environment is read once for all its rules (`one_run`; bug 0832).
        with one_run():
            rule_files = [_rule_file(file, waived, notes) for file in files]
        said = _ended(rule_files, waived, notes, format, started)
    except (ArchConfigError, EngineFault) as error:
        name = error.fault if isinstance(error, EngineFault) else error.reason
        print(f"eess: the run could not be ended ({name}): {getattr(error, 'detail', error)}", file=sys.stderr)
        return 1
    for stream, text in said.get("writes", []):
        if isinstance(text, str):
            (sys.stdout if stream == "stdout" else sys.stderr).write(text)
    if "raise" in said:
        print(f"eess: {said['raise'].get('message', said['raise'])}", file=sys.stderr)
        return 1
    count = said.get("count")
    return 1 if not isinstance(count, int) or count > 0 else 0


def _ended(rule_files: list[dict[str, Any]], waived: list[dict[str, Any]], notes: list[dict[str, Any]],
           format: str, started: int) -> dict[str, Any]:
    """The end of the run, on the engine that ended its rules (`reporter`), whose report counts what each of them waived. What an
    engine that ends its dialect's rules itself (eess-py's) waived is taken in first, by the kernel's `state`."""
    run = reporter()
    if waived:
        asked(run.judge, {"version": "eess-plan/1", "dialect": "eess", "op": "state", "cwd": os.getcwd(), "record": waived}, "eess check")
    return asked(run.judge, {
        "version": "eess-plan/1",
        "dialect": "eess",
        "op": "run",
        "run": "eess",
        "cwd": os.getcwd(),
        "env": eess_binding.environment(),
        "stdoutIsTerminal": sys.stdout.isatty(),
        "format": _resolved(format),
        "started": started,
        "host": HOST,
        "ruleFiles": rule_files,
        # What the rules' verdicts rest on, which the kernel says once beside the run's summary (task 42).
        "notes": notes,
    }, "eess check")


def _rule_file(file: str, waived: list[dict[str, Any]], notes: list[dict[str, Any]]) -> dict[str, Any]:
    """One rule file as the command found it: what loading it raised, or each rule's receipt, or what
    judging it raised, as the kernel's run reads them; what comments waived in each rule is added to `waived`,
    and what its verdict rests on to `notes`."""
    try:
        rules = _loaded(Path(file), file)
    except ArchConfigError as error:
        return {"file": file, "threw": _config(error.subject or "RULES", error)}
    except KeyboardInterrupt:
        raise
    except BaseException as error:  # noqa: BLE001 - whatever a rule file raises, `sys.exit()` and pytest's `skip()` among it, is a finding of the file's
        return {"file": file, "threw": _found(error, file) or _threw(error, file)}
    builders: list[dict[str, Any]] = []
    for rule in rules:
        subject = rule.id or "(no id)"
        try:
            said = rule._received()
        except ArchConfigError as error:
            builders.append({"threw": _config(error.subject or subject, error)})
            continue
        except EngineFault as error:
            builders.append({"threw": {"fault": {"subject": subject, "message": str(error)}}})
            continue
        except Exception as error:  # noqa: BLE001 - what judging a rule raised is a finding of the file's, never a stack
            builders.append({"threw": _threw(error, file)})
            continue
        # What the kernel's terminal wrote of the rule (an exclusion's notice, for one) is written here too.
        _written(said)
        waived.extend(s for s in said.get("suppressions", []) if isinstance(s, dict))
        builders.append({"receipt": {"violations": said["result"]["violations"], "evidence": said["result"]["evidence"]}})
        notes.extend(said.get("notes", []))
    return {"file": file, "builders": builders}


def _found(error: BaseException, file: str) -> dict[str, Any] | None:
    """What a preset or a rule's `.check()` found as the rule file was loaded, as eess-ts's command hands it on: each finding as
    the kernel wrote it. None where `error` is no such thing, or holds a finding the kernel did not write (an author's own)."""
    if not isinstance(error, ArchRuleError):
        return None
    written = [dict(one.data) for one in error.violations if isinstance(one, Finding) and one.data]
    if not written or len(written) != len(error.violations):
        return None
    line = _line(error, file)
    return {"rule": {"message": _said(error, file, line), "violations": written}, **_at(line)}


def _written(said: dict[str, Any]) -> None:
    for stream, text in said.get("writes", []):
        if isinstance(text, str):
            (sys.stdout if stream == "stdout" else sys.stderr).write(text)


def _loaded(path: Path, file: str) -> list[Terminals]:
    """The rules of the rule file `path`, run as a module of its own, its folder first on the path while it
    runs and gives its rules. The modules it imported from its own folder are forgotten after, so another
    rule file's helper of the same name is never taken for its own: a rule's scope never changes silently
    (the customer review of tasks 97, 56 and 57, its F9)."""
    spec = importlib.util.spec_from_file_location(f"eess_rules_{abs(hash(str(path.resolve())))}", path)
    if spec is None or spec.loader is None:
        raise ArchConfigError(f"{path} is no Python file eess can load", reason="rule-file-not-loaded", subject=str(path))
    module = importlib.util.module_from_spec(spec)
    folder = path.resolve().parent
    before = set(sys.modules)
    sys.path.insert(0, str(folder))
    try:
        if isinstance(spec.loader, SourceFileLoader):
            # Its source, compiled each time, as `python <file>` compiles the file it is given: Python's bytecode cache tells
            # a changed file by its time in whole seconds and its size, and gave the rules of before an edit (bug 0901).
            source = spec.loader.get_data(spec.loader.path)
            exec(spec.loader.source_to_code(source, spec.loader.path), module.__dict__)
        else:
            spec.loader.exec_module(module)
        return _rules(module, file)
    finally:
        if sys.path and sys.path[0] == str(folder):
            del sys.path[0]
        for name in set(sys.modules) - before:
            held = getattr(sys.modules.get(name), "__file__", None)
            if isinstance(held, str) and Path(held).resolve().is_relative_to(folder):
                del sys.modules[name]


def _rules(module: ModuleType, file: str) -> list[Terminals]:
    """The rules a rule file holds in `RULES`, as `rules_of` reads them."""
    if not hasattr(module, "RULES"):
        raise ArchConfigError(
            f'Rule file "{file}" defines no RULES: hold its rules in a module-level list, '
            "`RULES = [rule1, rule2]`, as eess check and pytest read them.",
            reason="rule-file-has-no-rules",
            subject="RULES",
        )
    return rules_of(module.RULES, f'Rule file "{file}": ')


def _config(subject: str, error: ArchConfigError) -> dict[str, Any]:
    return {"config": {"subject": subject, "message": str(error), "cause": None}}


def _threw(error: BaseException, file: str) -> dict[str, Any]:
    """What a rule file raised, as the kernel's run reads it: its words, and the line of the file it is about, where it has one."""
    line = _line(error, file)
    return {"error": _said(error, file, line), **_at(line)}


def _at(line: int | None) -> dict[str, int]:
    return {} if line is None else {"line": line}


def _no_python(error: BaseException, file: str) -> bool:
    """Whether `error` is that the rule file itself is no Python, and not a module it imports."""
    return isinstance(error, SyntaxError) and error.filename in (file, str(Path(file)), str(Path(file).resolve()))


def _line(error: BaseException, file: str) -> int | None:
    """The line of a rule file where `error` was raised, or, of a file that is no Python, the one the error names."""
    if isinstance(error, SyntaxError) and _no_python(error, file):
        return error.lineno
    resolved = str(Path(file).resolve())
    raised = (frame.lineno for frame in reversed(traceback.extract_tb(error.__traceback__)) if frame.filename == resolved)
    return next(raised, None)


def _said(error: BaseException, file: str, line: int | None) -> str:
    """What a rule file raised, as one line: its kind, its words, and where in the file it was raised, which a syntax error's
    own words say."""
    where = "" if line is None or _no_python(error, file) else f" (at {file}:{line})"
    words = str(error)
    if isinstance(error, (AttributeError, NameError, ImportError)):
        # Python adds "Did you mean: …" as it prints one of these, and not to the error's own words.
        words = "".join(traceback.TracebackException.from_exception(error).format_exception_only()).strip().partition(": ")[2] or words
    return f"{type(error).__name__}: {words}{where}"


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
    """The versions the command runs with: `eess`'s, its engine's library's, and each installed dialect's. A preview build's
    carries its commit (`+<time>.g<sha>`), so the line says which build ran."""
    installed = list(importlib.metadata.distributions())
    own = [d.version for d in installed if d.name == "eess"]
    engine: object = json.loads(eess_binding.version()).get("binding")
    dialects = {f"{d.name} {d.version}" for d in installed if d.name.startswith("eess-") and any(_ON_EESS.match(r) for r in d.requires or ())}
    return ", ".join([f"eess {own[0] if own else 'unknown'}", f"eess-binding {engine if isinstance(engine, str) else 'unknown'}", *sorted(dialects)])


if __name__ == "__main__":
    sys.exit(main())
