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
violation does.

`eess baseline <rules.py>… --output <file>` and `eess check --baseline <file>` (plan 1063) are eess-ts's two, by the same
names: the first writes what the rules find now, the second passes on those and fails on a new one. Both ends are the
kernel's, as the run's is: this reads the flags and hands the file's name on. What may not be filtered (a cause, a rule that
examined nothing) is in no baseline, and fails both.

One command for the rules of every dialect, as `eess-ts check` is in TypeScript: it asks each rule for its
receipt and knows no dialect. Standard library and `eess_binding` only."""

from __future__ import annotations

import importlib.metadata
import importlib.util
import json
import os
import re
import sys
import time
from collections.abc import Sequence
from importlib.machinery import SourceFileLoader
from pathlib import Path
from types import ModuleType
from typing import Any

import eess_binding

from eess._engine import asked, reporter, reset
from eess._refusals import ArchConfigError, ArchRuleError, EngineFault, Finding, line_of, said_of
from eess._runtime import HOST, Terminals, left_to_run, one_run, rules_of

__all__ = ["main"]

FORMATS = ("terminal", "json", "github", "auto")

#: Where `eess baseline` writes with no `--output`: eess-ts's default.
BASELINE = "arch-baseline.json"

#: Each command's options that take a value, each with the value its command's line names, the name of that value and the
#: line that says it: the parser reads its options from here (`OPTIONS`), and the help is written from here, so an option has
#: its line.
COMMANDS: dict[str, dict[str, tuple[str, str, str]]] = {
    "check": {
        "--format": ("|".join(FORMATS), "<format>", "how the findings are written (default: auto, which is github in a GitHub Actions run)"),
        "--baseline": ("<file>", "<file>", "pass on the findings the file holds, fail on a new one"),
    },
    "baseline": {
        "--output": ("<file>", "<file>", f"where to write what the rules find now (default: {BASELINE})"),
    },
}

#: The options that take a value, by the command that reads each.
OPTIONS = {command: tuple(options) for command, options in COMMANDS.items()}

#: What each command does, under its first line.
_DOES = {
    "check": "Judges the rules each file holds in `RULES` (a list of rules, or a function returning one), from the\n"
             "folder it is run in, which is where `project(\".\")` points. Exits 1 where a finding is left, 0 where none is.",
    "baseline": "Writes what the rules of each file find now, for `eess check --baseline` to pass on. Exits 1 where a\n"
                "finding is one no baseline accepts, or where nothing was written.",
}

_EXAMPLES = {
    "check": ("eess check tools/arch_rules.py", f"eess check tools/arch_rules.py --baseline {BASELINE}"),
    "baseline": (f"eess baseline tools/arch_rules.py --output {BASELINE}",),
}

_HELP = "  -h, --help          this text, wherever it stands on the line"


def _first(command: str) -> str:
    return " ".join([f"eess {command}", *(f"[{option} {value}]" for option, (value, _, _) in COMMANDS[command].items()), "<rules.py>..."])


def _lines(command: str) -> list[str]:
    return [f"  {f'{option} {value}':<19} {command}: {says}" for option, (_, value, says) in COMMANDS[command].items()]


def usage(command: str) -> str:
    """What `eess <command> --help` prints: the command's line, what it does, each option it reads, and an example."""
    options = [line.replace(f" {command}: ", " ", 1) for line in _lines(command)]
    return "\n".join([f"Usage: {_first(command)}", "", _DOES[command], "", *options, _HELP, "", *(f"  {example}" for example in _EXAMPLES[command])])


#: What `eess --help` prints: every command.
USAGE = "\n".join([
    "\n".join(f"{'Usage:' if n == 0 else '      '} {_first(command)}" for n, command in enumerate(COMMANDS)),
    "",
    _DOES["check"],
    "",
    *(line for command in COMMANDS for line in _lines(command)),
    _HELP,
    "",
    "  eess check tools/arch_rules.py",
    f"  eess baseline tools/arch_rules.py --output {BASELINE}",
    f"  eess check tools/arch_rules.py --baseline {BASELINE}",
    "  eess <command> --help",
    "  eess --version",
])

#: A requirement of `eess` itself: what stands on it is a dialect.
_ON_EESS = re.compile(r"eess(?![\w.-])")

def main(argv: Sequence[str] | None = None) -> int:
    """The command line: its exit code."""
    args = list(sys.argv[1:] if argv is None else argv)
    # Help is read wherever it stands, as `eess-ts` reads it, and before anything else is asked of the line (bug 1089).
    if "--help" in args or "-h" in args:
        print(usage(args[0]) if args[0] in COMMANDS else USAGE)
        return 0
    if args == []:
        print(USAGE)
        return 1
    if args == ["--version"]:
        print(_version())
        return 0
    command, rest = args[0], args[1:]
    if command not in OPTIONS:
        print(f'Error: Unknown command "{command}". Use --help for usage.', file=sys.stderr)
        return 1
    given: dict[str, str] = {}
    files: list[str] = []
    while rest:
        arg = rest.pop(0)
        name, equals, value = arg.partition("=")
        if name in OPTIONS[command]:
            if not equals:
                if not rest:
                    print(f"Error: {name} takes a value. Use --help for usage.", file=sys.stderr)
                    return 1
                value = rest.pop(0)
            given[name] = value
        elif arg.startswith("-"):
            print(f'Error: Unknown option "{arg}". Use --help for usage.', file=sys.stderr)
            return 1
        else:
            files.append(arg)
    format = given.get("--format", "auto")
    if format not in FORMATS:
        print(f"Error: --format takes one of {', '.join(FORMATS)}.", file=sys.stderr)
        return 1
    if "" in (given.get("--baseline"), given.get("--output")):
        print("Error: name the baseline's file. Use --help for usage.", file=sys.stderr)
        return 1
    if not files:
        print(f"Error: name the rule files: eess {command} <rules.py>...", file=sys.stderr)
        return 1
    if command == "baseline":
        return baseline(files, given.get("--output", BASELINE))
    return check(files, format, given.get("--baseline"))


def check(files: Sequence[str], format: str = "auto", baseline: str | None = None) -> int:
    """`eess check`: each file's rules judged, the run ended by the kernel. Its exit code. `baseline` names the file whose
    findings the run passes on, read by the kernel as the run ends."""
    started = int(time.time() * 1000)
    waived: list[dict[str, Any]] = []
    notes: list[dict[str, Any]] = []
    try:
        reset()
        # One run of the tool: each environment is read once for all its rules (`one_run`; bug 0832).
        with one_run():
            rule_files = [_rule_file(file, waived, notes) for file in files]
            _left_over(rule_files)
        said = _ended(rule_files, waived, notes, format, started, baseline)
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


def baseline(files: Sequence[str], output: str = BASELINE) -> int:
    """`eess baseline`: each file's rules judged, and what they find now written to `output` by the kernel, which says what it
    wrote and lists what no baseline accepts. Its exit code: the kernel's, 1 where anything was left out or nothing was written."""
    try:
        reset()
        with one_run():
            rule_files = [_rule_file(file, [], []) for file in files]
        said = asked(reporter().judge, {
            "version": "eess-plan/1",
            "dialect": "eess",
            "op": "run",
            "run": "eess-baseline",
            "cwd": os.getcwd(),
            "env": eess_binding.environment(),
            "host": HOST,
            "ruleFiles": rule_files,
            "output": output,
        }, "eess baseline")
    except (ArchConfigError, EngineFault) as error:
        name = error.fault if isinstance(error, EngineFault) else error.reason
        print(f"eess: the baseline could not be written ({name}): {getattr(error, 'detail', error)}", file=sys.stderr)
        return 1
    _written(said)
    code = said.get("code")
    if isinstance(said.get("fs"), dict):
        print(f"eess: the baseline could not be written: {said['fs'].get('message', said['fs'])}", file=sys.stderr)
        return 1
    return code if isinstance(code, int) and not isinstance(code, bool) and code >= 0 and "raise" not in said else 1


def _ended(rule_files: list[dict[str, Any]], waived: list[dict[str, Any]], notes: list[dict[str, Any]],
           format: str, started: int, baseline: str | None = None) -> dict[str, Any]:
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
        # The baseline's file, which the kernel reads and filters by as the run ends (plan 1063); none where none is named.
        **({} if baseline is None else {"filters": {"baseline": baseline, "changed": False}}),
    }, "eess check")


def _rule_file(file: str, waived: list[dict[str, Any]], notes: list[dict[str, Any]]) -> dict[str, Any]:
    """One rule file as the command found it: what loading it raised, or each rule's receipt, or what
    judging it raised, as the kernel's run reads them; what comments waived in each rule is added to `waived`,
    and what its verdict rests on to `notes`."""
    try:
        rules = _loaded(Path(file), file)
    except ArchConfigError as error:
        return {"file": file, "threw": {**_config(error.subject or "RULES", error), **_at(error, file)}}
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
        except KeyboardInterrupt:
            raise
        except BaseException as error:  # noqa: BLE001 - what judging a rule raised is a finding of the file's, never a stack, and `sys.exit(0)` no pass
            builders.append({"threw": _threw(error, file)})
            continue
        # What the kernel's terminal wrote of the rule (an exclusion's notice, for one) is written here too.
        _written(said)
        waived.extend(s for s in said.get("suppressions", []) if isinstance(s, dict))
        # Each waiver that waived nothing rides the receipt, beside its findings, and the run reports it (ADR-028).
        builders.append({"receipt": {"violations": said["result"]["violations"], "evidence": said["result"]["evidence"],
                                     "staleWaivers": said.get("staleWaivers") or []}})
        notes.extend(said.get("notes", []))
    # What a terminal the file itself called (a `.check()` as it loaded) left to the run goes with its last receipt:
    # the kernel reports each comment of each rule once. A file with no receipt leaves it for `_left_over`.
    last = next((b["receipt"] for b in reversed(builders) if "receipt" in b), None)
    if last is not None:
        last["staleWaivers"] = [*last["staleWaivers"], *left_to_run()]
    return {"file": file, "builders": builders}


def _left_over(rule_files: list[dict[str, Any]]) -> None:
    """What the terminals of rule files that have no receipt left to the run (a file whose every rule was refused, after
    a `.check()` of its own): carried with the last receipt any file has. Where no file has one there is no rule to report
    it by, and every file of the run is a finding of its own, so the run is red already."""
    receipts = [b["receipt"] for one in rule_files for b in one.get("builders", []) if "receipt" in b]
    if receipts:
        receipts[-1]["staleWaivers"] = [*receipts[-1]["staleWaivers"], *left_to_run()]


def _found(error: BaseException, file: str) -> dict[str, Any] | None:
    """What a preset or a rule's `.check()` found as the rule file was loaded, as eess-ts's command hands it on: each finding as
    the kernel wrote it. None where `error` is no such thing, or holds a finding the kernel did not write (an author's own)."""
    if not isinstance(error, ArchRuleError):
        return None
    written = [dict(one.data) for one in error.violations if isinstance(one, Finding) and one.data]
    if not written or len(written) != len(error.violations):
        return None
    return {"rule": {"message": said_of(error, file, file), "violations": written}, **_at(error, file)}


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
    return {"error": said_of(error, file, file), **_at(error, file)}


def _at(error: BaseException, file: str) -> dict[str, int]:
    """The line of a rule file where `error` was raised, or, of a file that is no Python, the one the error names."""
    no_python = isinstance(error, SyntaxError) and error.filename in (file, str(Path(file)), str(Path(file).resolve()))
    line = error.lineno if isinstance(error, SyntaxError) and no_python else line_of(error, file)
    return {} if line is None else {"line": line}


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
