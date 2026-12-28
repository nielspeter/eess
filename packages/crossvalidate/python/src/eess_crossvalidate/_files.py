"""`files()`, written by hand (plan 1075): a set of files as one side of a `correspondence()`. It is no rule and judges nothing: it
asks eess-crossvalidate's engine which files its globs name, as it is called, and hands them back with the label and the function
its author gave, which the correspondence asks of each. Standard library, `eess` and `eess_binding` only."""

from __future__ import annotations

import os
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any

from eess import ArchConfigError, ElementInfo, EngineFault, Refused, SelectionDict
from eess.internal import UNSET, asked, not_given, refusing

from eess_crossvalidate._runtime import HOOK

__all__ = ["FileEntry", "files"]

__tracebackhide__ = refusing


@dataclass(frozen=True, slots=True)
class FileEntry:
    """A file that `files()` selected. Its text is not read: a function of yours that needs it reads `abs_path`.
    - `path`: Its path from the folder the globs are read from, with `/` between its parts: `adr/001-toolchain.md`.
    - `abs_path`: Its whole path."""

    path: str
    abs_path: str


def _globs(name: str, given: object, *, one: bool) -> list[str]:
    __tracebackhide__ = True
    if one and isinstance(given, str):
        return [given]
    if not isinstance(given, (list, tuple)) or not all(isinstance(each, str) for each in given):
        raise TypeError(f"`{name}` takes {'a glob, a text, or ' if one else ''}a list of globs, and was given {type(given).__name__}")
    return [*given]


def files(*, glob: str | list[str] | tuple[str, ...], label: str, identify: Callable[[FileEntry], ElementInfo],
          cwd: str = UNSET, ignore: list[str] | tuple[str, ...] = UNSET) -> SelectionDict[FileEntry]:
    """A set of files as one side of a `correspondence()`: the files of an index, the packages of a workspace. The files are
    selected by their paths as this is called, sorted, and their texts are not read; where what names a file stands in its text,
    `identify` reads `abs_path`. Folders no project keeps its own files in (`node_modules`, `.git`, a build's output) are not
    walked.
    - `glob`: The glob, or the globs, of the files, each matched against a file's path from `cwd`, with `/` between its parts.
    - `label`: What a finding calls one of them: `"ADR file"`.
    - `identify`: How a finding names a file, and what it corresponds by where the correspondence has no `key_by`: a function of
      yours, handed each `FileEntry` and answering a dict of its `"name"` and, where it has them, its `"file"` and `"line"`.
    - `cwd`: The folder the globs are read from; left out, the one the process stands in.
    - `ignore`: Globs of files that are left out."""
    __tracebackhide__ = True
    if not isinstance(label, str) or not callable(identify):
        raise TypeError("files() takes `label`, a text, and `identify`, a function of yours")
    options: dict[str, Any] = {"glob": _globs("glob", glob, one=True)}
    if not not_given("cwd", cwd):
        if not isinstance(cwd, str):
            raise TypeError(f"`cwd` takes a folder, a text, and was given {type(cwd).__name__}")
        options["cwd"] = cwd
    if not not_given("ignore", ignore):
        options["ignore"] = _globs("ignore", ignore, one=False)
    request = {"version": "eess-plan/1", "dialect": "eess-crossvalidate", "op": "call", "cwd": os.getcwd(), "function": "files",
               "args": [options], "host": HOOK.host}
    said = asked(HOOK.engine.judge, request, "files")
    if isinstance(said.get("refused"), str):
        raise Refused("files", said["refused"], str(said.get("detail", "")))
    if isinstance(said.get("threw"), str):
        raise ArchConfigError(said["threw"], reason="files-not-read", subject=str(said.get("subject", "files")))
    returned: dict[str, Any] = said["returned"] if isinstance(said.get("returned"), dict) else {}
    found = returned.get("elements")
    if not isinstance(found, list) or not all(isinstance(one, dict) and isinstance(one.get("path"), str) and isinstance(one.get("absPath"), str) for one in found):
        # Never a selection of fewer files than were found: what is not read whole is a fault, not an empty side.
        raise EngineFault("files", f"the engine answered no list of files: {str(said)[:200]}")
    selection: SelectionDict[FileEntry] = {"elements": [FileEntry(one["path"], one["absPath"]) for one in found], "label": label, "identify": identify}
    if returned.get("sourceEmpty") is True:
        selection["source_empty"] = True
    return selection
