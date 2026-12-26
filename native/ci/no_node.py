"""Python writes every dialect, with no Node (ADR-027; plan 0686, task 90): run by the Python of a venv that
holds eess's wheels, installed from their files, on a machine that has no `node`.

    python native/ci/no_node.py

It refuses to run where `node` is found. Then, with the `eess` command of the same venv, it judges the
repository's two rule files in Python (`corpus_rules.py`: a Markdown, a Gherkin and a Mermaid rule and
eess-crossvalidate's citations; `arch_rules.py`: eess-py's own) over the repository's own files, and holds
them to pass. And it shows that each of them can fail: in a copy of the files the rules read, it breaks one
thing for each dialect, and holds the run to fail by that rule at that file, and to pass again once the copy
is as it was. Each package is held to be the installed one, never a folder of the checkout. Last, every example
of `docs/python.md` that is another dialect's is run, and holds what the page shows of it (`docs_python.py`, task 91).
Standard library only."""

from __future__ import annotations

import importlib.util
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable
from typing import NamedTuple, NoReturn

REPO = pathlib.Path(__file__).resolve().parents[2]
RULE_FILES = ("corpus_rules.py", "arch_rules.py")
#: What the rule files read, and so what the copy holds.
READ = (
    "adr",
    "docs/architecture.mmd",
    "docs/crossvalidate.md",
    "packages/crossvalidate/specs",
    "packages/core/python",
    "packages/md/python",
    "packages/gherkin/python",
    "packages/mermaid/python",
    "packages/crossvalidate/python",
    "packages/py",
    *RULE_FILES,
)
PACKAGES = ("eess", "eess_binding", "eess_py", "eess_md", "eess_gherkin", "eess_mermaid", "eess_crossvalidate")
CACHES = shutil.ignore_patterns("__pycache__", ".pytest_cache", ".mypy_cache", ".venv", "node_modules")


class Planted(NamedTuple):
    """One thing broken in the copy: the dialect, the rule that is to find it, the file it is found at, and
    the text the file is given (after what it holds, where it has any)."""

    dialect: str
    rule: str
    file: str
    text: str


PLANTED = (
    Planted("eess-md", "adr/enforcement-section", "adr/999-planted.md", "# ADR-999: planted\n\n## Status\n\nNo table says what checks it.\n"),
    Planted("eess-gherkin", "specs/unique-titles", "packages/crossvalidate/specs/scenario-binding.feature",
            "\n  Scenario: A cited scenario resolves to a real scenario\n    Given the same title a second time\n"),
    Planted("eess-mermaid", "diagram/kernel-stereotype", "docs/architecture.mmd", "\nclass PlantedWithoutARole {\n  +nothing()\n}\n"),
    Planted("eess-crossvalidate", "crossval/scenario-citations-resolve", "docs/crossvalidate.md",
            "\nA planted story cites `scenario-binding.feature` · 'A scenario nobody wrote'.\n"),
    Planted("eess-py", "py/stdlib-and-the-binding-only", "packages/py/src/eess_py/_planted.py", "import pytest\n"),
)


def die(message: str) -> NoReturn:
    print(f"no-node: {message}", file=sys.stderr)
    raise SystemExit(1)


def no_node(which: Callable[[str], str | None] = shutil.which) -> None:
    for command in ("node", "nodejs"):
        found = which(command)
        if found is not None:
            die(f"`{command}` is on this machine ({found}): this check proves what runs without it")


def installed(prefix: pathlib.Path = pathlib.Path(sys.prefix)) -> None:
    """Each package is the one installed in this environment, never a folder of the repository."""
    for name in PACKAGES:
        spec = importlib.util.find_spec(name)
        if spec is None or spec.origin is None:
            die(f"{name} is not installed in {prefix}")
        at = pathlib.Path(spec.origin).resolve()
        if not at.is_relative_to(prefix.resolve()) or at.is_relative_to(REPO):
            die(f"{name} is {at}, not the package installed in {prefix}")


def judged(root: pathlib.Path) -> tuple[int, list[tuple[str, str]], str]:
    """`eess check` of the rule files in `root`: its exit code, each finding's rule and file, and what it said."""
    eess = pathlib.Path(sys.executable).parent / "eess"
    ran = subprocess.run([str(eess), "check", "--format", "json", *RULE_FILES], cwd=root, capture_output=True, text=True)
    try:
        violations = json.loads(ran.stdout)["violations"]
    except (ValueError, KeyError):
        die(f"`eess check --format json` answered no findings (exit {ran.returncode}):\n{ran.stdout}\n{ran.stderr}")
    found = []
    for violation in violations:
        file = pathlib.Path(violation.get("file") or "")
        found.append((str(violation.get("ruleId") or violation.get("rule")), file.relative_to(root).as_posix() if file.is_relative_to(root) else str(file)))
    return ran.returncode, found, ran.stdout + ran.stderr


def copy_of(folder: pathlib.Path) -> pathlib.Path:
    """What the rule files read, copied into `folder`."""
    for name in READ:
        source, to = REPO / name, folder / name
        to.parent.mkdir(parents=True, exist_ok=True)
        if source.is_dir():
            shutil.copytree(source, to, ignore=CACHES)
        else:
            shutil.copyfile(source, to)
    return folder


def main() -> None:
    started = time.monotonic()
    no_node()
    installed()
    code, found, said = judged(REPO)
    if code != 0 or found:
        die(f"the repository's own rule files do not pass (exit {code}):\n{said}")
    with tempfile.TemporaryDirectory() as made:
        copy = copy_of(pathlib.Path(made).resolve())
        code, found, said = judged(copy)
        if code != 0 or found:
            die(f"the copy of what the rules read does not pass as the repository does (exit {code}):\n{said}")
        for planted in PLANTED:
            file = copy / planted.file
            before = file.read_bytes() if file.exists() else None
            file.write_bytes((before or b"") + planted.text.encode("utf-8"))
            code, found, said = judged(copy)
            if code != 1 or (planted.rule, planted.file) not in found:
                die(f"{planted.dialect}: what was planted in {planted.file} was not found by `{planted.rule}` (exit {code}, found {found}):\n{said}")
            others = sorted({rule for rule, _ in found} - {planted.rule, "eess: rule file"})
            if others:
                die(f"{planted.dialect}: what was planted in {planted.file} was found by {others} too, so `{planted.rule}` is not what failed the run")
            if before is None:
                file.unlink()
            else:
                file.write_bytes(before)
            print(f"no-node: {planted.dialect}: `{planted.rule}` found what was planted in {planted.file}")
        code, found, said = judged(copy)
        if code != 0 or found:
            die(f"the copy does not pass once it is as it was (exit {code}):\n{said}")
    print(f"✓ no node — {len(RULE_FILES)} rule files judged by {len(PACKAGES)} installed packages with no `node` on this machine, "
          f"and each of {len(PLANTED)} planted violations, one for each dialect, found by its rule ({time.monotonic() - started:.1f} s)")
    # The page's examples, by the same interpreter: a script of its own and no module of this one's, for a script here
    # imports the standard library and what was built, and nothing beside it (`smoke_rules.py`).
    sys.stdout.flush()  # what was said so far stands above what the script says
    docs = subprocess.run([sys.executable, "-I", str(REPO / "native/ci/docs_python.py")])
    if docs.returncode != 0:
        die(f"the examples of docs/python.md do not hold (exit {docs.returncode}): what it said stands above")


if __name__ == "__main__":
    main()
