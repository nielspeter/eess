"""`docs/python.md` shows a first rule of every other dialect in Python and what a Python host refuses (plan 0686,
task 91): every example of that part of the page is run here, and what the page shows of a run is what the run said.
So is the section that says which folders an import is looked up in (`ROOTS`; bug 1080), in a folder of its own: what
it shows of a run is the roots eess-py derives and the finding that names them.

    python native/ci/docs_python.py

Run by the Python of an environment that holds eess and every dialect (`no_node.py` calls it, in CI's `py-no-node`).
From the heading `START` to the page's end, the page is followed as its reader follows it, in one empty folder, block
by block. Every fenced block is one of three things, and anything else is refused, as is a fence this does not read
(one of tildes, or one that is indented), so that no example stands there unrun:

- a file, named by its first line as a comment of its own language (`# docs_rules.py`, `<!-- docs/guide.md -->`,
  `%% docs/shop.mmd`, `# pyproject.toml`): written where it stands on the page, so one shown a second time is the file as it was mended;
- a command, in a `sh` block: `eess check <rule files>`, `eess baseline <rule files>`, `python <file>` or `python -m pytest -v <file>`, run there
  and then (a line that installs is not run);
- what the command said, in the block after it: each run of lines there, between lines of `…` where the page cuts,
  stands in what the command wrote, in that order, and a time is compared as a time, whatever it was. It shows a pass
  (a line that begins `✓`, or pytest's count of what passed) or a failure, and the command must have ended so. Of a
  script that failed it shows the line of the exception, for a script that broke fails too. A command with no such
  block after it must pass and say nothing.

More is held. A rule file that `eess check` judged alone fails the same rules by `.check()`, the other door, and none
where it passed. Every
Python file is run by a command, or imported by one that is, or is code that a rule judges: one that imports nothing of eess's,
which what a command said names at a line. Each function that refuses by name when it is called
(`mermaid_parser()`, and those of eess-crossvalidate that bind a TypeScript project) is named under `REFUSES`, and each
one named there refuses. Each call the prose names in Python's spelling (`have_tag()`) is a name the installed
packages have, each one the page says is not offered is a name they do not have, and there is no `eess_ts`. Standard
library only."""

from __future__ import annotations

import builtins
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
from typing import Any, NamedTuple, NoReturn

REPO = pathlib.Path(__file__).resolve().parents[2]
PAGE = REPO / "docs/python.md"
START = "## The other dialects, in Python"
#: The section on the roots, which is followed in a folder of its own, from its heading to the next of its depth.
ROOTS = "## Which folders an import is looked up in"
#: The fewest commands that section runs: the run that names a derived root, and the one after what it says to do.
FEWEST_OF_ROOTS = 2
REFUSES = "## What a Python host refuses"
#: The paragraphs of `REFUSES` whose lists are held: the functions that refuse by name, and the names not offered.
BY_NAME, NOT_OFFERED = "**Refused by name, where it is called.**", "**Not offered.**"
#: A fenced block: its fence, its language and its text. One that holds a fence is fenced by a longer one.
FENCE = re.compile(r"^(`{3,})([a-z]*)\n(.*?)^\1$", re.M | re.S)
#: A line that opens or closes a fence of any kind, at any depth: what is left of them once the blocks are read is unread.
ANY_FENCE = re.compile(r"^[ \t>]*(?:`{3,}|~{3,}).*$", re.M)
#: The first line of a block that is a file: its path, in a comment of the file's own language.
NAMED = re.compile(r"(?:# |%% |<!-- )(\S+\.(?:py|feature|mmd|md|toml))(?: -->)?")
#: A time as a run says it, which differs from run to run.
TIME = re.compile(r"\(\d+(?:\.\d+)?m?s\)|\bin \d+\.\d+s\b")
#: A line of a `sh` block that installs: what a reader types once, and nothing a run could show.
INSTALLS = ("pip install ", "uv add ", "python native/crates/eess-seam-python/wheels.py ")
#: A file that writes rules, or runs them: it imports a package of eess's.
WRITES_RULES = re.compile(r"^[ \t]*(?:from|import)[ \t]+eess(?:_\w+)?\b", re.M)
#: Where the page cuts what a command said.
CUT = "…"
#: The fewest commands the page runs: three dialects' first rules, each failing and passing, eess-crossvalidate's
#: two calls likewise, the run of several files, pytest, `.check()`, and two refusals.
FEWEST = 15
#: A call as prose names it in Python's spelling, in a code span: `have_tag()`, `.check()`, `rules_test(RULES)`.
CALLED = re.compile(r"(?<![\w.])\.?([a-z][a-z0-9]*(?:_[a-z0-9]+)*)\(")
#: A name of TypeScript's, as the list of what is not offered writes them.
CAMEL = re.compile(r"(?<![\w.])\.?([a-z]+(?:[A-Z][a-z0-9]*)+)\(")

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

#: Run in the same folder: what the installed packages have. Every function of the two packages that refuses by name
#: where it is called with nothing; every public name of a package and of its classes that can be called; and what the
#: fallback refuses by.
INSTALLED = """
import importlib.util, json
import eess, eess_binding, eess_crossvalidate, eess_gherkin, eess_md, eess_mermaid, eess_py
refusing, names = [], {}
for package in (eess_crossvalidate, eess_mermaid):
    for name in package.__all__:
        function = getattr(package, name)
        if not callable(function) or isinstance(function, type):
            continue
        try:
            function()
        except eess.Refused as refused:
            refusing.append([name, refused.reason])
        except Exception:
            pass
for package in (eess, eess_md, eess_gherkin, eess_mermaid, eess_crossvalidate, eess_py):
    held = set()
    for name in dir(package):
        one = getattr(package, name)
        if not name.startswith("_") and callable(one):
            held.add(name)
            if isinstance(one, type):
                held.update(each for each in dir(one) if not each.startswith("_") and callable(getattr(one, each)))
    names[package.__name__] = sorted(held)
print(json.dumps({"refusing": refusing, "names": names, "no_library": eess_binding.NO_LIBRARY,
                  "eess_ts": importlib.util.find_spec("eess_ts") is not None}))
"""


class Block(NamedTuple):
    """A fenced block of the page: its language, its text, and the line of the page it opens on."""

    language: str
    text: str
    line: int


def die(message: str) -> NoReturn:
    print(f"docs-python: {message}", file=sys.stderr)
    raise SystemExit(1)


def blocks(page: str, start: str = START, to_the_next: bool = False) -> list[Block]:
    """The fenced blocks from the heading `start` to the page's end, or to the next heading of its depth. A fence that is
    none of them is refused: it holds what nothing runs."""
    at = page.find(f"\n{start}\n")
    if at < 0:
        die(f"{PAGE.name} has no heading `{start}`, so no example of it would be run")
    end = page.find("\n## ", at + 1) if to_the_next else -1
    end = len(page) if end < 0 else end
    found = [Block(each[2], each[3], page.count("\n", 0, each.start()) + 1) for each in FENCE.finditer(page, at, end)]
    unread = ANY_FENCE.search(FENCE.sub("", page[at:end]))
    if unread is not None:
        die(f"a fence that is not read as a block, so what it holds is not run: `{unread[0].strip()}`. Fence a block with backticks, at the left margin")
    return found


def command(line: str) -> list[str] | None:
    """What a line of a `sh` block runs, with this environment's own Python and `eess`; nothing for one that installs."""
    if line.startswith(INSTALLS):
        return None
    words = line.split()
    if words[:2] == ["eess", "check"] and len(words) > 2:
        # The format of a terminal, said: on GitHub's runners the report is annotations where no format is given.
        return [str(pathlib.Path(sys.executable).parent / "eess"), "check", *words[2:], "--format", "terminal"]
    if words[:2] == ["eess", "baseline"] and len(words) > 2:
        return [str(pathlib.Path(sys.executable).parent / "eess"), *words[1:]]
    if words[:4] == ["python", "-m", "pytest", "-v"] and len(words) == 5:
        return [sys.executable, "-m", "pytest", "-v", "-p", "no:cacheprovider", words[4]]
    if words[:1] == ["python"] and len(words) == 2 and words[1].endswith(".py"):
        return [sys.executable, words[1]]
    die(f"`{line}` is no command this check runs: `eess check <files>`, `eess baseline <files>`, `python <file>.py` or `python -m pytest -v <file>`")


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


def raised(said: str) -> str | None:
    """The line of the exception a script ended on, as Python's traceback writes it: the first line at the margin after it begins."""
    lines = lines_of(said)
    if "Traceback (most recent call last):" not in lines:
        return None
    after = lines[len(lines) - lines[::-1].index("Traceback (most recent call last):"):]
    return next((line for line in after if line and not line.startswith(" ")), None)


def judged(block: Block, given: list[str], shown: Block | None, folder: pathlib.Path) -> tuple[bool, str]:
    """One command, run, and held to what the page shows of it. Whether it was one rule file, judged by `.check()` too; and
    all it wrote."""
    code, said = ran(given, folder)
    typed = block.text.strip()
    if shown is None:
        if code != 0 or said.strip():
            die(f"line {block.line}: `{typed}` is followed by no block of what it said, so it is to pass and say nothing, and it exited {code}:\n{said}")
        return False, said
    told = [line for line in lines_of(shown.text) if line and line != CUT]
    if not told:
        die(f"line {shown.line}: what `{typed}` said is cut to nothing, which any run would match")
    passes = any(line.startswith("✓ ") or re.fullmatch(r"=* ?\d+ passed \(a time\) ?=*", line) for line in told)
    if given[1:2] == ["baseline"]:
        # `eess baseline` has no summary line: it passes where it says what it wrote and lists nothing it left out.
        passes = any(line.startswith("Written to: ") for line in told) and not any("could NOT be baselined" in line for line in told)
    if (code == 0) != passes or code not in (0, 1):
        die(f"line {block.line}: `{typed}` exited {code}, and the page shows a run that {'passes' if passes else 'fails'}:\n{said}")
    lacking = missing(shown.text, said)
    if lacking is not None:
        die(f"line {shown.line}: `{typed}` did not say what the page shows of it:\n{lacking}\n\nIt said:\n{said}")
    if given[0] == sys.executable and given[1:2] != ["-m"] and code == 1:
        ended = raised(said)
        if ended is None or ended not in told:
            die(f"line {shown.line}: `{typed}` failed, and the page does not show the line it ended on, so a script that broke would do as well:\n{ended}")
    # A run with a baseline is not `.check()`'s to repeat, which takes none: its files are more than the one rule file.
    rule_files = given[2:-2] if given[1:2] == ["check"] else []
    if len(rule_files) != 1:
        return False, said
    by_check(rule_files[0], folder, said)
    return True, said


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


def paragraph(section: str, opening: str) -> str:
    """The paragraph of `REFUSES` that opens so, with the list under it."""
    at = section.find(f"\n{opening}")
    if at < 0:
        die(f"`{REFUSES}` has no paragraph that opens `{opening}`")
    rest = section[at + 1:].split("\n\n")
    return "\n\n".join(rest[:2] if len(rest) > 1 and rest[1].startswith("- ") else rest[:1])


def spans(prose: str) -> list[str]:
    """The code spans of prose: what stands between backticks on one line."""
    return re.findall(r"`([^`\n]+)`", prose)


def snake(name: str) -> str:
    return re.sub(r"[A-Z]", lambda capital: f"_{capital[0].lower()}", name)


def installed(folder: pathlib.Path, page: str) -> tuple[int, int, int]:
    """What the prose says of the installed packages is so: who refuses by name, which calls there are, and which there are not."""
    start, at = page.find(f"\n{START}\n"), page.find(f"\n{REFUSES}\n")
    if at < 0:
        die(f"{PAGE.name} has no heading `{REFUSES}`")
    section = page[at:]
    code, answer = ran([sys.executable, "-c", INSTALLED], folder)
    try:
        has: dict[str, Any] = json.loads(answer.strip().splitlines()[-1])
    except (ValueError, IndexError):
        die(f"what the installed packages have could not be asked (exit {code}):\n{answer}")
    refusing: dict[str, str] = dict(has["refusing"])
    if len(refusing) < 2:
        die(f"only {sorted(refusing)} refuse by name, and the page's list is of more: this check asks them wrongly")
    listed = paragraph(section, BY_NAME)
    for name, reason in refusing.items():
        if f"`{name}()`" not in listed or f"`{reason}`" not in listed:
            die(f"`{name}()` refuses by the name `{reason}`, and the list under `{BY_NAME}` does not say both")
    for name in re.findall(r"`(\w+)\(\)`", listed):
        if name not in refusing:
            die(f"`{name}()` is listed under `{BY_NAME}`, and it does not refuse where it is called")
    if f"`{has['no_library']}`" not in section:
        die(f"a machine with no library is refused by the name `{has['no_library']}`, and `{REFUSES}` does not say it")
    if has["eess_ts"] or "`eess_ts`" not in section:
        die("the page says there is no `eess_ts`, and one is installed; or it no longer says so")

    names: dict[str, list[str]] = has["names"]
    known = {name for held in names.values() for name in held} | set(dir(builtins))
    prose = FENCE.sub("", page[start:])
    not_offered = paragraph(section, NOT_OFFERED)
    called = {name for span in spans(prose.replace(not_offered, "")) for name in CALLED.findall(span)}
    unknown = sorted(called - known)
    if unknown:
        die(f"the page names {unknown} as calls, and no installed package has them: a name misspelt, or one that is gone")
    # What is not offered: each name of TypeScript's in that list, and each name the list sets in bold.
    absent = {name for span in spans(not_offered) for name in CAMEL.findall(span)}
    absent |= {name for bold in re.findall(r"\*\*(.+?)\*\*", not_offered) for span in spans(bold) for name in CALLED.findall(span)}
    others = {name for package, held in names.items() if package != "eess_py" for name in held}
    offered = sorted(name for name in absent if snake(name) in others)
    if offered or len(absent) < 10:
        die(f"the list under `{NOT_OFFERED}` names {offered}, which a package has; or it is not read as it is written ({len(absent)} names)")
    return len(refusing), len(called), len(absent)


def followed(found: list[Block], folder: pathlib.Path, fewest: int, counted: bool = False) -> tuple[list[list[str]], dict[str, str], int]:
    """The blocks of one part of the page, followed in `folder` as its reader follows them: each file written, each command
    run and held to what the page shows of it. The commands, the files, and how many runs of one rule file `.check()`
    judged alike. `counted`: the part is one Python project that a run reads whole, so its last run says how many Python
    files it read, and that is every one the page wrote: a file that only lies there is read, where elsewhere a file must
    be run, imported, or named at a line."""
    files: dict[str, str] = {}
    commands: list[list[str]] = []
    said: list[str] = []
    wrote: list[str] = []
    both = 0
    at = 0
    while at < len(found):
        block = found[at]
        at += 1
        named = NAMED.fullmatch(block.text.split("\n", 1)[0])
        if named is not None and block.language in ("python", "markdown", "gherkin", "mermaid", "toml"):
            files[named[1]] = block.text
            (folder / named[1]).parent.mkdir(parents=True, exist_ok=True)
            (folder / named[1]).write_text(block.text, encoding="utf-8")
        elif block.language == "sh":
            run = [given for given in map(command, filter(None, map(str.strip, block.text.splitlines()))) if given is not None]
            if len(run) > 1:
                die(f"line {block.line}: one command to a block, so that what it said stands under it")
            if run:
                shown = found[at] if at < len(found) and found[at].language == "" else None
                at += shown is not None
                alike, written = judged(block, run[0], shown, folder)
                both += alike
                wrote.append(written)
                commands.append(run[0])
                said.append("" if shown is None else shown.text)
        else:
            die(f"line {block.line}: a block that is no file (its first line names none), no `sh` command and not what a command that ran said, so nothing runs it")
    if len(commands) < fewest:
        die(f"only {len(commands)} commands are run of the page from line {found[0].line if found else 0}, and it shows at least {fewest}: the blocks are not read as they are written")
    # A Python file is run by a command, or imported by one that is, however many files stand between them.
    used = {word for given in commands for word in given if word in files}
    while True:
        more = {name for name in files if name not in used and name.endswith(".py")
                and any(re.search(rf"^(?:from|import) {re.escape(pathlib.PurePath(name).stem)}\b", files[by], re.M) for by in used)}
        if not more:
            break
        used |= more
    # Or it is code that a rule judges: it writes no rule (it imports nothing of eess's), and what a command said names it at
    # a line (`app/stock.py:2`), which the run was held to. Counted after the files that run, so what only judged code
    # imports is still run by nothing.
    used |= {name for name in files if name.endswith(".py") and not WRITES_RULES.search(files[name])
             and any(re.search(rf"(?<![\w/.]){re.escape(name)}:\d+", shown) for shown in said)}
    unrun = [name for name in files if name.endswith(".py") and name not in used]
    if counted:
        read = f"read {sum(name.endswith('.py') for name in files)} Python files under "
        unread = [written for written in wrote[-1:] if read not in written]
        if unread or not wrote:
            die(f"the last run of `{ROOTS}` did not say `{read}…`, the count of the Python files the page wrote there:\n{unread}")
        unrun = []
    if unrun:
        die(f"{unrun} are run by no command and imported by no file that is, and are no code that a rule judged: one that imports nothing of eess's and is named at a line in what a command said")
    return commands, files, both


def main() -> None:
    started = time.monotonic()
    page = PAGE.read_text(encoding="utf-8")
    with tempfile.TemporaryDirectory() as made:
        # The roots are derived from every file of the folder, so their section has one of its own.
        of_roots = pathlib.Path(made).resolve() / "roots"
        of_roots.mkdir()
        roots_commands, roots_files, _ = followed(blocks(page, ROOTS, to_the_next=True), of_roots, FEWEST_OF_ROOTS, counted=True)
        folder = pathlib.Path(made).resolve() / "dialects"
        folder.mkdir()
        commands, files, both = followed(blocks(page), folder, FEWEST)
        refused, called, absent = installed(folder, page)
    print(f"✓ docs/python.md — {len(commands)} commands run over {len(files)} files, and {len(roots_commands)} over the "
          f"{len(roots_files)} of `{ROOTS}`, each saying what the page shows of it; "
          f"{both} runs of one rule file judged alike by `.check()`; {refused} functions that refuse by name, each "
          f"named and no other; {called} calls named in prose, each one the packages have, and {absent} not offered, which "
          f"none has ({time.monotonic() - started:.1f} s)")


if __name__ == "__main__":
    main()
