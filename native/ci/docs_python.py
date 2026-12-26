"""`docs/python.md` shows a first rule of every other dialect in Python and what a Python host refuses (plan 0686,
task 91): every example of that part of the page is run here, and what the page shows of a run is what the run said.

    python native/ci/docs_python.py

Run by the Python of an environment that holds eess and every dialect (`no_node.py` calls it, in CI's `py-no-node`).
From the heading `START` to the page's end, every fenced block is one of three things, and anything else is refused,
so that no example stands there unrun:

- a file, named by its first line as a comment of its own language (`# docs_rules.py`, `<!-- docs/guide.md -->`,
  `%% docs/shop.mmd`): all of them are written into one empty folder, as the project the commands run in;
- a command, in a `sh` block: `eess check <rule files>`, `python <file>` or `python -m pytest -q <file>`, run in that
  folder (a line that installs is not run);
- what the command said, in the block after it: each run of lines there, between lines of `…` where the page cuts,
  stands in what the command wrote, in that order. A time is compared as a time, whatever it was.

Three more things are held. A rule file that `eess check` judged alone fails the same rules by `.check()`, the other
door. Every Python file is run by a command, or imported by one that is. And each function that refuses by name when
it is called (`mermaid_parser()`, and those of eess-crossvalidate that bind a TypeScript project) is named under
`REFUSES`. Standard library only."""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
from typing import NamedTuple, NoReturn

REPO = pathlib.Path(__file__).resolve().parents[2]
PAGE = REPO / "docs/python.md"
START = "## The other dialects, in Python"
REFUSES = "## What a Python host refuses"
#: A fenced block: its fence, its language and its text. One that holds a fence is fenced by a longer one.
FENCE = re.compile(r"^(`{3,})([a-z]*)\n(.*?)^\1$", re.M | re.S)
#: The first line of a block that is a file: its path, in a comment of the file's own language.
NAMED = re.compile(r"(?:# |%% |<!-- )(\S+\.(?:py|feature|mmd|md))(?: -->)?")
#: A time as a run says it, which differs from run to run.
TIME = re.compile(r"\(\d+(?:\.\d+)?m?s\)")
#: A line of a `sh` block that installs: what a reader types once, and nothing a run could show.
INSTALLS = ("pip install ", "uv add ")
#: Where the page cuts what a command said.
CUT = "…"
#: The fewest commands the page runs: a first rule of each of three dialects, eess-crossvalidate's two calls, the
#: run of several files, pytest, `.check()`, and two refusals.
FEWEST = 10

#: Run in the folder of the examples: a rule file's own rules through `.check()`, or what stopped the file.
BY_CHECK = """
import json, runpy, sys
from eess import ArchConfigError, ArchRuleError, rules_of
sys.path.insert(0, ".")
try:
    held = runpy.run_path(sys.argv[1])
except (ArchConfigError, ArchRuleError) as stopped:
    print(json.dumps({"stopped": type(stopped).__name__}))
    raise SystemExit(0)
failing = []
for rule in rules_of(held["RULES"]):
    try:
        rule.check()
    except ArchRuleError:
        failing.append(rule.id)
print(json.dumps({"failing": failing}))
"""

#: Run in the same folder: every function of the two packages that refuses by name where it is called with nothing.
REFUSING = """
import json
import eess_crossvalidate, eess_mermaid
from eess import Refused
found = []
for package in (eess_crossvalidate, eess_mermaid):
    for name in package.__all__:
        function = getattr(package, name)
        if not callable(function) or isinstance(function, type):
            continue
        try:
            function()
        except Refused as refused:
            found.append([name, refused.reason])
        except Exception:
            pass
print(json.dumps(found))
"""


class Block(NamedTuple):
    """A fenced block of the page: its language, its text, and the line of the page it opens on."""

    language: str
    text: str
    line: int


def die(message: str) -> NoReturn:
    print(f"docs-python: {message}", file=sys.stderr)
    raise SystemExit(1)


def blocks(page: str) -> list[Block]:
    """The fenced blocks from `START` to the page's end."""
    at = page.find(f"\n{START}\n")
    if at < 0:
        die(f"{PAGE.name} has no heading `{START}`, so no example of it would be run")
    return [Block(found[2], found[3], page.count("\n", 0, found.start()) + 1) for found in FENCE.finditer(page, at)]


def command(line: str) -> list[str] | None:
    """What a line of a `sh` block runs, with this environment's own Python and `eess`; nothing for one that installs."""
    if line.startswith(INSTALLS):
        return None
    words = line.split()
    if words[:2] == ["eess", "check"] and len(words) > 2:
        # The format of a terminal, said: on GitHub's runners the report is annotations where no format is given.
        return [str(pathlib.Path(sys.executable).parent / "eess"), "check", *words[2:], "--format", "terminal"]
    if words[:4] == ["python", "-m", "pytest", "-q"] and len(words) == 5:
        return [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", words[4]]
    if words[:1] == ["python"] and len(words) == 2 and words[1].endswith(".py"):
        return [sys.executable, words[1]]
    die(f"`{line}` is no command this check runs: `eess check <files>`, `python <file>.py` or `python -m pytest -q <file>`")


def ran(given: list[str], folder: pathlib.Path) -> tuple[int, str]:
    """A command's exit code and all it wrote, in the folder of the examples."""
    # pytest writes its lines to the terminal's width, which is said, so that they are the page's on any machine.
    env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1", "NO_COLOR": "1", "COLUMNS": "80"}
    done = subprocess.run(given, cwd=folder, capture_output=True, text=True, env=env)
    return done.returncode, done.stdout + done.stderr


def lines_of(text: str) -> list[str]:
    return [TIME.sub("(a time)", line.rstrip()) for line in text.strip("\n").splitlines()]


def missing(shown: str, said: str) -> str | None:
    """The first run of the page's lines that the command did not write, in the order the page shows them; or nothing."""
    written, start = lines_of(said), 0
    pieces: list[list[str]] = [[]]
    for line in lines_of(shown):
        if line == CUT:
            pieces.append([])
        else:
            pieces[-1].append(line)
    for piece in filter(None, pieces):
        at = next((i for i in range(start, len(written) - len(piece) + 1) if written[i:i + len(piece)] == piece), None)
        if at is None:
            return "\n".join(piece)
        start = at + len(piece)
    return None


def by_check(file: str, folder: pathlib.Path, said: str) -> None:
    """The rules `eess check` failed of one rule file are the rules that `.check()` fails of it."""
    code, answer = ran([sys.executable, "-c", BY_CHECK, file], folder)
    try:
        other = json.loads(answer.strip().splitlines()[-1])
    except (ValueError, IndexError):
        die(f"{file}: its rules could not be judged by `.check()` (exit {code}):\n{answer}")
    failed = set(re.findall(r"^  Rule: (\S+) — ", said, re.M))
    stopped = "  Rule: eess: rule file\n" in said
    if ("stopped" in other) != stopped or set(other.get("failing", failed)) != failed:
        die(f"{file}: `eess check` failed {sorted(failed)} (the file stopped: {stopped}), and `.check()` said {other}")


def refusing(folder: pathlib.Path, page: str) -> int:
    """Each function that refuses by name is named, with the name of its reason, under `REFUSES`."""
    at = page.find(f"\n{REFUSES}\n")
    if at < 0:
        die(f"{PAGE.name} has no heading `{REFUSES}`")
    section = page[at:]
    code, answer = ran([sys.executable, "-c", REFUSING], folder)
    try:
        found = json.loads(answer.strip().splitlines()[-1])
    except (ValueError, IndexError):
        die(f"what refuses by name could not be asked (exit {code}):\n{answer}")
    if len(found) < 2:
        die(f"only {found} refuse by name, and the page's list is of more: this check asks them wrongly")
    for name, reason in found:
        if f"`{name}()`" not in section or f"`{reason}`" not in section:
            die(f"`{name}()` refuses by the name `{reason}`, and `{REFUSES}` does not say both")
    return len(found)


def main() -> None:
    started = time.monotonic()
    page = PAGE.read_text(encoding="utf-8")
    found = blocks(page)
    files: dict[str, str] = {}
    commands: list[tuple[Block, list[str], Block]] = []
    for at, block in enumerate(found):
        first = block.text.split("\n", 1)[0]
        named = NAMED.fullmatch(first)
        if named is not None and block.language in ("python", "markdown", "gherkin", "mermaid"):
            if named[1] in files:
                die(f"line {block.line}: {named[1]} is written twice, so one of the two is not the file the commands read")
            files[named[1]] = block.text
        elif block.language == "sh":
            run = [given for given in map(command, filter(None, map(str.strip, block.text.splitlines()))) if given is not None]
            if len(run) > 1:
                die(f"line {block.line}: one command to a block, so that what it said stands under it")
            if run:
                after = found[at + 1] if at + 1 < len(found) else None
                if after is None or after.language != "":
                    die(f"line {block.line}: the command is followed by no block of what it said")
                commands.append((block, run[0], after))
        elif block.language == "" and at > 0 and found[at - 1].language == "sh":
            pass  # what the command before it said
        else:
            die(f"line {block.line}: a block that is no file (its first line names none), no `sh` command and no command's output, so nothing runs it")
    if len(commands) < FEWEST:
        die(f"only {len(commands)} commands are run of the page, and it shows at least {FEWEST}: the blocks are not read as they are written")

    with tempfile.TemporaryDirectory() as made:
        folder = pathlib.Path(made).resolve()
        for name, text in files.items():
            (folder / name).parent.mkdir(parents=True, exist_ok=True)
            (folder / name).write_text(text, encoding="utf-8")
        both = 0
        for block, given, shown in commands:
            code, said = ran(given, folder)
            passes = "\n✓ " in f"\n{shown.text}"
            if (code == 0) != passes or code not in (0, 1):
                die(f"line {block.line}: `{block.text.strip()}` exited {code}, and the page shows a run that {'passes' if passes else 'fails'}:\n{said}")
            lacking = missing(shown.text, said)
            if lacking is not None:
                die(f"line {shown.line}: `{block.text.strip()}` did not say what the page shows of it:\n{lacking}\n\nIt said:\n{said}")
            rule_files = given[2:-2] if given[1:2] == ["check"] else []
            if len(rule_files) == 1:
                by_check(rule_files[0], folder, said)
                both += 1
        named_in = {word for _, given, _ in commands for word in given}
        imported = {module for text in files.values() for module in re.findall(r"^(?:from|import) (\w+)", text, re.M)}
        unrun = [name for name in files if name.endswith(".py") and name not in named_in and pathlib.PurePath(name).stem not in imported]
        if unrun:
            die(f"{unrun} are run by no command and imported by no file that is")
        refused = refusing(folder, page)
    print(f"✓ docs/python.md — {len(commands)} commands run over {len(files)} files, each saying what the page shows of it; "
          f"{both} rule files failing the same rules by `.check()`; {refused} functions that refuse by name, each named "
          f"({time.monotonic() - started:.1f} s)")


if __name__ == "__main__":
    main()
