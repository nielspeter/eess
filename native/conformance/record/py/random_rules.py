"""eess-py's import rules over projects made at random (the testing review of plan 0686's tasks 33 to 37):
each rule judged by the engine, through the seam's own `judge`, and by the reference evaluator
(`rules.py`), their findings compared whole; each import of each project run by Python itself, which the
evaluator must read as Python ran it; and four of the laws of `crates/eess-py-native/tests/rule_laws.rs`
asked of the engine on the same rules (conditions apart, the order of the targets, the order of the roots, and
two imports of one file, by importlib's answers); and the law of a project's runs of pytest (plan 0686, task 97): one
request of the runs answers as the runs asked one by one, each alone with its roots and its own files, combined by hand. And every request of the three kinds asked again, shuffled and twice over, on a
handle that keeps its project's read and runs (spike 0800), each answer the fresh handle's. The rule cases hold the shapes somebody thought of; this looks for the others.

    python3 -I random_rules.py <python> [--projects 80] [--rules 6] [--seed <n>] [--keep <folder>]

A project is a few packages and modules of few names under several folders, so that names collide: with and
without an `__init__`, which binds what the package's modules are named, or lists them; links of files and
of folders, into what is installed and from it; folders the walk leaves out; what is installed in the tree, or kept there by
a version control; some test folders with a `conftest.py` each, not all of them roots; one to four roots in any order;
a path that may hold folders of the project; an `ignore`. The seed is printed, and where something
differs, the project it was and how to run it again: `--seed` makes the same projects, `--keep` leaves them.
`cargo` must be on the PATH.
"""

import argparse
import collections
import concurrent.futures
import fnmatch
import importlib.util
import json
import os
import pathlib
import random
import re
import subprocess
import sys
import tempfile
import time
import zipfile

# The other recorders are loaded from here: no bytecode written beside them.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rules, wide_rules, wide_resolve, random_names, random_elements = (load(name) for name in ("rules", "wide_rules", "wide_resolve", "random_names", "random_elements"))

TOPS, SUBS, MODULES = ("app", "lib", "space", "yaml"), ("core", "db"), ("db", "util", "core")
# The folders of a project that hold packages: the first three are ordinary, the others a marker leaves out
# or a runner makes a root of.
FOLDERS = ("src", "libs", ".", "tests/a", "tests/b", ".gen", "env")
# The conditions that take made values; the other one, `beFreeOfCycles`, takes options.
IMPORTS = ("notImport", "onlyImport")
# How few of the projects may be ones Python refuses to load where the source holds no cycle: one in this many, at most.
REFUSED_SHARE = 20
# What a module may say beside `X = 1`, so that which names it binds is not read.
ANY = ("def __getattr__(name: str) -> object:\n    raise AttributeError(name)\n", "from yaml import *\n",
       # A name a module binds only where a condition holds, or only by an import that a package's own path may serve (bug 0841).
       "if not __name__:\n    X = 1\n", "try:\n    from yaml.gone import X\nexcept ImportError:\n    pass\n",
       # A name a module binds only in a `with` whose context manager swallows what raised before it (bug 0840).
       "import contextlib\nwith contextlib.suppress(ZeroDivisionError):\n    1 / 0\n    X = 1\n",
       # `X` bound in a loop over a written sequence only after a `break`, which leaves it unbound (bug 0848).
       "for _ in [1]:\n    break\n    X = 1\n")
# Where a module imports a name from itself, `{one}` the import: at its top, in the blocks a name may be bound in only on some ways, and
# where what it raises is caught, so that the module still loads (bug 0851).
ABOVE = ("if not __name__:\n    X = Y = 1\n", "if not __name__:\n    X = Y = 1\n", "X = Y = 1\ndel X, Y\n", "X = Y = 1\n", "if __name__:\n    X = Y = 1\nelse:\n    X = Y = 2\n")
OF_ITSELF = ("{one}\n", "try:\n    {one}\nexcept ImportError:\n    pass\n", "try:\n    1 / 0\n    X = 3\nexcept ZeroDivisionError:\n    {one}\n",
             "import contextlib\nwith contextlib.suppress(ImportError):\n    {one}\n", "for _ in [1, 2]:\n    {one}\n", "class Own:\n    X = 4\n    {one}\n",
             "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    {one}\n")
# The `__init__` of the package `{t}` that binds `{m}` by an import of its own module of the name, which is not in its folder: that module
# may be where the path that `{path}` extends leads, or is nowhere. What a `*` of it gives is then not known, or nothing, but where a statement binds the name
# whichever way the import went (bug 0854).
ABSENT = ("import contextlib\n{path}with contextlib.suppress(ImportError):\n    from . import {m}\n", "{path}try:\n    from . import {m}\nexcept ImportError:\n    pass\n",
          "import contextlib\n{path}with contextlib.suppress(ImportError):\n    import {t}.{m} as {m}\n", "{path}from . import {m}\n",
          "import contextlib\n{path}with contextlib.suppress(ImportError):\n    from {t} import {m}\n__all__ = ['{m}']\n",
          "{path}if not __name__:\n    from . import {m}\n", "{path}from . import {m}\nif not {m}:\n    {m} = 1\n",
          "import contextlib\n{path}with contextlib.suppress(ImportError):\n    from . import {m}\n{m} = 1\n")
# What an `__init__` says, `{m}` a module the package may hold and `{t}` another package's name.
INITS = ("", "", "X = 1\n", "from . import {m}\n", "from .{m} import X\n", "from .{m} import X as {m}\n", "from {t} import *\n",
         '__all__ = ["{m}"]\n', '__all__ = ["{m}", "X"]\nX = 1\n', '__all__ = list("ab")\n', "{m} = 1\n", "{m}: int\n",
         "def {m}() -> None: ...\n", "def __getattr__(name: str) -> object:\n    raise AttributeError(name)\n",
         "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n",
         "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)\ntry:\n    from gone import {m}\nexcept ImportError:\n    pass\n",
         # Each form that only reads the path, and the two namespace forms that add to it. No other form that changes it: what a package
         # does to its path as it runs is outside what is judged (ADR-026), and Python's run of it would say another thing than the source.
         "import pkgutil as tools\nN = [each.name for each in tools.walk_packages(path=__path__)]\n", "A = [each for each in __path__]\nB = str(__path__[0])\n",
         "__path__: list[str]\n", "def __getattr__(name):\n    if name != 'late':\n        raise AttributeError(name)\n    globals()[name] = 1\n    return 1\n",
         "from pkgutil import extend_path as more\n__path__ = more(__path__, __name__)\n",
         "{m}, Y = 1, 2\n", "from . import {m}\nif not {m}:\n    {m} = 1\n",
         "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)\n{m} = 1\ndel {m}\n",
         "from pkgutil import iter_modules\nlist(iter_modules(__path__))\ntry:\n    {m} = 1\nexcept ImportError as {m}:\n    pass\n",
         "__all__, X = ['{m}'], 1\n", "import {t}.{m} as {m}\n", "try:\n    from . import {m}\nexcept ImportError:\n    {m} = None\n",
         # A name a package whose path is read binds only on some ways through it: under a condition that does not hold, taken away
         # again, or imported under one (bug 0840).
         "if not __name__:\n    {m} = 1\n", "{m} = 1\ndel {m}\n", "if not __name__:\n    from {t} import X as {m}\n",
         # A name bound only by an import, under a `suppress`, of what a found module lacks, or of a module of the standard
         # library's that is not there (bug 0842). Not of a module: what a `with` body imports is read as made (no fact says a
         # `with` holds it), and a module the generator writes as an extension does not load.
         *("import contextlib\nwith contextlib.suppress(ImportError):\n    " + one + "\n" for one in (
             "from {t} import missing as {m}", "from {t} import X as {m}", "from xml.nothere import X as {m}")),
         # A relative import read from the package the module sets for itself, which Python reads it from (bug 0843).
         "__package__ = '{t}.inner'\nfrom .. import {m}\n",
         # A name a package binds only in a `with` whose context manager swallows what raised before it (bug 0840).
         "import contextlib\nwith contextlib.suppress(ZeroDivisionError):\n    1 / 0\n    {m} = 1\n",
         # A name `__all__` lists that the module binds only under a condition, which a `*` of it raises on (bug 0840).
         "__all__ = ['{m}']\nif not __name__:\n    {m} = 1\n",
         # A name bound in a loop over a written sequence only after a `break`, which leaves it unbound (bug 0848).
         "for _ in [1]:\n    break\n    {m} = 1\n", "for _ in [1]:\n    continue\n    X = 1\n")


class Made:
    """One project made at random, and the rules asked of it."""

    def __init__(self, base: pathlib.Path, seed: str, count: int):
        self.rnd, self.base, self.seed = random.Random(seed), base, seed
        self.files, self.links = {}, {}
        rnd = self.rnd
        folders = [f for f in FOLDERS if rnd.random() < 0.55] or ["src"]
        for folder in folders:
            for top in rnd.sample(TOPS, rnd.choice((1, 2, 2))):
                self.package(f"proj/{folder}/{top}", 0)
            if rnd.random() < 0.3:
                self.add(f"proj/{folder}/{rnd.choice(MODULES)}.py", "X = 1\n")
        self.package("site/yaml", 1)
        # A module of a package named as what is installed, and the copy that installing the project leaves.
        inside = sorted({os.path.dirname(path) for path in self.files if path.endswith("/__init__.py")})
        if inside and rnd.random() < 0.3:
            self.add(f"{rnd.choice(inside)}/yaml.py", "X = 1\n")
        if rnd.random() < 0.15:
            folder = rnd.choice(folders)
            self.add(f"proj/{folder}/__init__.py", "")
            at = os.path.normpath(f"proj/{folder}")
            for path in [path for path in self.files if path.startswith(at + "/") and path.count("/") > at.count("/") + 1]:
                self.add("site" + path.removeprefix(at), self.files[path])
        for top in rnd.sample(TOPS[:3], rnd.choice((0, 1, 1))):
            self.package(f"site/{top}", 1)
        if "env" in folders and rnd.random() < 0.7:
            self.add("proj/env/pyvenv.cfg", "home = /usr/bin\n")
        if rnd.random() < 0.3:
            self.add(f"proj/{rnd.choice(TOPS)}/settings.yaml", "a: 1\n")
        importers = {f"proj/{rnd.choice(folders)}/uses_{n}.py" for n in range(2)}
        importers |= {os.path.dirname(path) + "/uses.py" for path in rnd.sample([p for p in self.files if p.startswith("proj/")] * 2, 2)}
        for path in sorted(importers):
            self.files[os.path.normpath(path)] = "".join(self.statement() for _ in range(5))
        # The tests of some packages, each with its `conftest.py`, which pytest has no other name for: a name it binds, one it may
        # (what a `*` gives is not read, nor what a condition holds back), and one it takes of a neighbour. Three folders of them
        # and two or three roots, so that one test is under no root of its own.
        tests, given = [folder for folder in folders if folder.startswith("tests/")], []
        if rnd.random() < 0.3:
            tests = given = ["tests/a", "tests/b"]
            folders += [folder for folder in tests if folder not in folders]
        elif tests and rnd.random() < 0.5:
            tests += [folder for folder in ("tests/c", "tests/d") if rnd.random() < 0.7]
            folders += [folder for folder in tests if folder not in folders and rnd.random() < 0.5]
        for folder in tests:
            self.add(f"proj/{folder}/conftest.py", rnd.choice(("ONE = 1\n", "ONE = 1\n", "ONE = 1\n", "TWO = 2\n", "TWO = 2\n", "ONE = TWO = 1\n", "from yaml import *\n",
                                                               "if not __name__:\n    ONE = 1\nTWO = 2\n", "from near import X\nONE = X\n", f"import test_{folder[-1]}\nONE = 1\n",
                                                               "from near import *\nONE = 1\n")))
            self.add(f"proj/{folder}/near.py", rnd.choice(("X = 1\n", "X = 1\n", "Y = 1\n")))
            self.add(f"proj/{folder}/test_{folder[-1]}.py", rnd.choice(("from conftest import ONE\n", "from conftest import ONE\n", "from conftest import TWO\n",
                                                              "from conftest import ONE, TWO\n", "from conftest import ONE\nfrom conftest import TWO\n", "import conftest.ONE\n")))
        for _ in range(rnd.choice((0, 1, 2, 3))):
            self.link(folders)
        self.theirs(rnd)
        self.root_link = rnd.random() < 0.15
        self.write()
        self.roots = [os.path.normpath(f"{self.project}/{f}") for f in rnd.sample(folders, min(len(folders), rnd.choices((1, 2, 3, 4), (20, 55, 21, 4))[0]))]
        if given:
            self.roots = [f"{self.project}/{folder}" for folder in rnd.sample(given, 2)] + self.roots[:rnd.choice((0, 0, 1))]
            self.roots = list(dict.fromkeys(self.roots))
        self.sys_path = ["site"] + [os.path.normpath(f"proj/{f}") for f in rnd.sample(folders, 1) if rnd.random() < 0.35]
        rnd.shuffle(self.sys_path)
        # A zip archive on the path, which `zipimporter` would search and eess-py does not read (bug 0844).
        if rnd.random() < 0.1:
            with zipfile.ZipFile(self.base / "proj/lib.zip", "w") as archive:
                archive.writestr(zipfile.ZipInfo("other.py", date_time=(2026, 12, 19, 0, 0, 0)), "X = 1\n")
            self.sys_path.append("proj/lib.zip")
        self.ignore = [rnd.choice(self.globs())] if rnd.random() < 0.25 else []
        self.rules = [self.rule() for _ in range(count)]

    def theirs(self, rnd) -> None:
        """What is in the project's folder and is none of the project's: what is installed there, what a version control keeps,
        and folders with no Python in them; each called as something the project may import."""
        for folder, inside in (("proj/.venv/lib", ".py"), ("proj/.venv/lib", "/__init__.py"), ("proj/node_modules/x", ".py"),
                               ("proj/.git/refs/heads", ".py"), ("proj/docs", "/index.md"), ("proj/.notes", "/index.json")):
            if rnd.random() < 0.25:
                self.add(f"{folder}/{rnd.choice((*TOPS, 'gone', 'util'))}{inside}", "")
        if any(path.startswith("proj/.venv/") for path in self.files):
            self.add("proj/.venv/pyvenv.cfg", "home = /usr/bin\n")

    def kept(self) -> list:
        """The Python files that may be the project's own."""
        not_theirs = lambda path: not path.startswith(("proj/.venv/", "proj/node_modules/", "proj/.git/"))  # noqa: E731
        return [path.removeprefix("proj/") for path in self.files if path.startswith("proj/") and path.endswith(".py") and not_theirs(path)]

    def add(self, path: str, text: str) -> None:
        self.files.setdefault(os.path.normpath(path), text)

    def package(self, at: str, depth: int) -> None:
        rnd = self.rnd
        # An extension or a compiled file is found and never read; a stub is neither.
        modules = rnd.sample(MODULES, rnd.choice((1, 2, 2)))
        # A package that binds a name by a module of its own that is not there, what a `*` takes of it, and what takes the name of that
        # (bug 0854). One in twenty: seldom met by chance.
        if at.startswith("proj/") and rnd.random() < 0.05:
            # By a name that nothing else gives a module: one that is there, and is imported only under a condition, is bug 0882's.
            name, full = "part", ".".join(at.split("/")[-(depth + 1):])
            path = rnd.choice(("from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)\n", ""))
            self.add(f"{at}/__init__.py", rnd.choice(ABSENT).format(t=full, m=name, path=path))
            self.add(f"{at}/stars.py", f"from {full} import *\n")
            self.add(f"{at}/through.py", f"from {full}.stars import {name}\n")
        for module in modules:
            # One in sixteen imports a name from itself, bound above on every way to it or only on some (bug 0851).
            says = rnd.choice(("X = 1\n",) * 8 + ANY) if rnd.random() > 0.06 else rnd.choice(ABOVE) + rnd.choice(OF_ITSELF).format(
                one=f"from .{module} import {rnd.choice(('X', 'X', 'Y as X'))}")
            says += self.statement() if rnd.random() < 0.25 else ""
            # Modules of one package import each other, and so come to cycles.
            for other in [m for m in modules if m != module and rnd.random() < 0.6] + [rnd.choice(MODULES)] * (rnd.random() < 0.2):
                says += self.held(rnd.choice(("from . import {m}", "from .{m} import X", "from .. import {m}", "from .{m} import *")).format(m=other))
            self.add(f"{at}/{module}{rnd.choice(('.py', '.py', '.py', '.py', '.so', '.pyi'))}", says)
            if rnd.random() < 0.08:
                self.add(f"{at}/{module}.so", "")
        if rnd.random() < 0.65:
            self.add(f"{at}/__init__.py", rnd.choice(INITS).format(m=rnd.choice(MODULES), t=rnd.choice(TOPS)))
        if depth < 1 and rnd.random() < 0.5:
            self.package(f"{at}/{rnd.choice(SUBS)}", depth + 1)

    def statement(self) -> str:
        rnd = self.rnd
        if rnd.random() < 0.06:
            return rnd.choice(("from os import path\n", "import os.path\n", "from os import *\n"))
        top, parts = rnd.choice((*TOPS, *TOPS, "tests", "src", "util", "gone")), [rnd.choice(MODULES) for _ in range(rnd.choice((0, 1, 1, 2)))]
        module = ".".join([top, *parts])
        name = rnd.choice((*MODULES, "X", "missing", "*"))
        written = rnd.choice((f"import {module}", f"from {module} import {name}", f"from {module} import {name}",
                              f"from {'.' * rnd.choice((1, 1, 2))}{rnd.choice(('', rnd.choice(MODULES)))} import {name}"))
        if rnd.random() < 0.06:
            return f"import importlib\nimportlib.import_module({rnd.choice((repr(module), repr(module), 'str(importlib)'))})\n"
        if rnd.random() < 0.12:
            return self.held(written)
        return f"try:\n    {written}\nexcept ImportError:\n    pass\n" if rnd.random() < 0.15 and name != "*" else written + "\n"

    def held(self, written: str) -> str:
        """An import where it runs as its module is loaded, or only later, or never."""
        if "*" in written or self.rnd.random() < 0.6:
            return written + "\n"
        return self.rnd.choice(("def later() -> None:\n    {}\n", "class Held:\n    {}\n", "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    {}\n",
                                "def outer() -> None:\n    class Held:\n        {}\n")).format(written)

    def link(self, folders: list) -> None:
        rnd = self.rnd
        held = sorted({os.path.dirname(path) for path in self.files})
        into = os.path.normpath(f"{rnd.choice([f'proj/{f}' for f in folders] + ['site'])}/{rnd.choice((*TOPS, 'linked', 'linked/db'))}")
        at, to = (into, rnd.choice(held)) if rnd.random() < 0.6 else (into + ".py", rnd.choice(sorted(p for p in self.files if p.endswith(".py"))))
        # Nothing is there, no folder on the way is a file or a link, and it leads to no folder around itself.
        around = [os.path.dirname(at)]
        while os.path.dirname(around[-1]):
            around.append(os.path.dirname(around[-1]))
        taken = any(path == at or path.startswith(at + "/") for path in (*self.files, *self.links))
        if not taken and to not in around and to != "proj" and not any(folder in self.files or folder in self.links for folder in around):
            self.links[at] = os.path.relpath(to, os.path.dirname(at))

    def write(self) -> None:
        for path, text in self.files.items():
            (self.base / path).parent.mkdir(parents=True, exist_ok=True)
            (self.base / path).write_text(text, encoding="utf-8")
        for path, to in self.links.items():
            (self.base / path).parent.mkdir(parents=True, exist_ok=True)
            (self.base / path).symlink_to(to)
        self.project = "proj"
        if self.root_link:
            (self.base / "rooted").symlink_to("proj")
            self.project = "rooted"

    def globs(self) -> list:
        """A glob for each folder of the project that holds Python, and for some of its files."""
        kept = self.kept()
        folders = {os.path.dirname(path) for path in kept} - {""}
        return sorted({f"{folder}/**" for folder in folders} | set(kept)) + ["**"]

    def target(self) -> dict:
        rnd = self.rnd
        kind = rnd.choice(("files", "files", "modulesNamed", "modulesNamed", "modulesNamed", "stdlib", "thirdParty"))
        if kind == "files":
            return wide_rules.made(kind, *rnd.sample(self.globs(), rnd.choice((1, 1, 2)) if len(self.globs()) > 1 else 1))
        if kind == "modulesNamed":
            names = [*TOPS, *(f"{t}.{m}" for t in TOPS for m in MODULES), "src.app", "libs.lib.db", "tests.a", "os", "os.path", "gone"]
            return wide_rules.made(kind, *rnd.sample(names, rnd.choice((1, 1, 2))))
        return wide_rules.made(kind)

    def rule(self) -> tuple:
        """The conditions of one rule, the names it declares missing, and the modules it selects: three times in
        four one module, so that rules pass as well as fail."""
        rnd = self.rnd
        conditions = [(rnd.choice(("notImport", "notImport", "onlyImport")), [self.target() for _ in range(rnd.choice((1, 1, 2)))])
                      if rnd.random() < 0.6 else ("beFreeOfCycles", rnd.choice(([], [{"ignoring": "deferred-imports"}])))
                      for _ in range(rnd.choice((1, 2)))]
        named = sorted(names_of(conditions))
        kept = sorted(self.kept())
        return conditions, [name for name in named if rnd.random() < 0.4], rnd.choice(("**", *[rnd.choice(kept) for _ in range(3)]))

    def plan(self, conditions: list, missing: list, reside: str, of: list | None = None) -> dict:
        """The plan of `conditions`, which declares missing what the rule of the conditions `of` does: its own, by default."""
        options = {"root": self.project, **({"ignore": self.ignore} if self.ignore else {})}
        named = names_of(of or conditions)
        missing = [name for name in missing if name in named]
        steps = [("that",), ("resideIn", reside), ("should",), *((name, *targets) for name, targets in conditions),
                 *([("expectMissing", *missing)] if missing else [])]
        return {"chain": [{"name": "modules", "args": [{"chain": [{"name": "project", "args": [options]}]}]},
                          *({"name": name, "args": list(args)} for name, *args in steps)]}

    def request(self, plan: dict, environment: dict, roots: list) -> dict:
        return {"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(self.base), "plan": plan,
                "environment": {**environment, "sys_path": self.sys_path}, "roots": [{"path": r, "reason": rules.ROOT_REASON} for r in roots]}


def names_of(conditions: list) -> set:
    """The names the `modulesNamed` targets of some conditions hold."""
    return {text for name, targets in conditions if name in IMPORTS for t in targets if t["chain"][0]["name"] == "modulesNamed" for text in t["chain"][0]["args"]}


def evaluated(made: Made, python: str, environment: dict, oracle: str, driver: str) -> tuple:
    """The evaluator's receipt of each rule of a project; how many of its imports Python ran; and the imports that
    reach one real file."""
    base = made.base
    every = sorted({*rules.python_paths(base), *(rules.python_paths(base / "rooted") if made.root_link else ())})
    reads = json.loads(rules.interpreter(python, rules.READER, json.dumps(every)))
    facts = rules.facts_of(python, oracle, driver, [path for path in every if reads[path] == "facts"])
    named = sorted({name for rule in made.rules for name in rules.named_modules(made.plan(*rule))})
    resolved = rules.resolutions(python, base, made.roots, {**environment, "sys_path": made.sys_path}, facts, named)
    refused: list = []
    ran = rules.ran_as_found(python, base, made.roots, resolved, facts, refused=refused)
    ran["refused"] = bool(refused)
    receipts, judged = [], set()
    for asked in made.rules:
        rule, refused = rules.read_rule(made.plan(*asked))
        receipts.append(refused or rules.judge(rule, base, made.roots, reads, facts, resolved))
        if not refused:
            root = base / made.project
            named, refused = rules.named_folders(root, base, rule["project"], made.roots)
            walked, refused = (None, refused) if refused else rules.walk(root, made.ignore, named, rule["project"])
            judged = set() if refused else {
                # `**` selects no module of a folder whose name starts with a dot.
                str(root / path) for path in walked[0] if not any(part.startswith(".") for part in path.split("/"))}
    return receipts, ran, of_one_file(made, resolved[0], {file: read for file, read in facts.items() if file in judged})


def of_one_file(made: Made, readings: list, facts: dict) -> list:
    """The imports that reach the same files by importlib's own answers, whatever order the roots are in: each
    group by the file and the line of each, with whether it is of submodules taken from their package."""
    def reached(answer: dict):
        at = [answer["path"]] if answer["found"] == "file" else answer.get("portions")
        return at and frozenset(map(os.path.realpath, at))

    groups = collections.defaultdict(list)
    for file, read in facts.items():
        lines = collections.Counter(row["line"] for row in read["imports"])
        for row in read["imports"]:
            key = row["line"], row["level"], row["module"], row["name"]
            # An import that shares its line, one that may fail, and what a package binds are other questions.
            if lines[row["line"]] > 1 or row["try_import_error"] or row["name"] == "*":
                continue
            answers = [reading.rows[file][key] for reading in readings]
            files = {(reached(a), reached(a["submodule"]) if a["submodule"] else None) for a in answers}
            (module, submodule), *other = files
            if not other and module and (submodule or row["name"] is None):
                groups[module, submodule].append((os.path.relpath(file, made.base), row["line"]))
    return [(submodule is not None, group) for (_, submodule), group in groups.items() if len(set(group)) > 1]


# What is said of one way to a file and not of another: the link it is behind, the order of the roots, the name
# another file bears, the package over that name, and the package that the importing module sets, or may set, for itself (bug 0846).
OF_THE_WAY = ("reached through a link", "which root comes first", "is a module of that name too", "its own `__path__`", "no order of the roots",
              "its own `__package__`, from which Python reads its relative imports")


def answered_alike(made: Made, groups: list, conditions: list, findings: list) -> tuple:
    """The groups of imports of one file that one condition answers otherwise; and how many were asked."""
    at = collections.defaultdict(list)
    for finding in findings:
        at[finding["file"], finding["line"]].append(finding)
    asked, out = 0, []
    for taken, group in groups:
        # What `onlyImport` asks of a `from` import turns on what its package binds by the name (`rule_laws.rs`).
        if taken and conditions[0][0] == "onlyImport":
            continue
        kinds = {}
        for place in group:
            here = at[place]
            if not any(word in f["message"] for f in here for word in OF_THE_WAY):
                kinds[place] = "passes" if not here else "a cause" if here[0].get("bypassFilters") else "a violation"
        asked += len(kinds) > 1
        if len(set(kinds.values())) > 1:
            out.append(f"one file, answered otherwise by {conditions[0][0]}: {kinds}")
    return asked, out


def places(findings: list) -> set:
    """Findings of modules by their place and kind."""
    return {(f["file"], f["line"], bool(f.get("bypassFilters"))) for f in findings if f["file"]}


def said(findings: list) -> set:
    return {(f["file"], f["line"], f["message"], bool(f.get("bypassFilters"))) for f in findings if f["file"]}


def laws(made: Made, environment: dict) -> list:
    """The requests of the laws on a project's rules, and, of their answers, what breaks one."""
    asked = []
    for conditions, missing, reside in made.rules:
        ask = lambda some, roots=None, of=None: made.request(made.plan(some, missing, reside, of), environment, roots or made.roots)  # noqa: E731
        # A declaration that a name is missing is the rule's and no condition's: an import of the name is settled by it under each
        # condition (plan 0686, task 92; spike 1048), so each stands alone with what the rule of them all declares.
        asked.append({
            "whole": ask(conditions), "reversed": ask(conditions[::-1]), "apart": [ask([one], of=conditions) for one in conditions],
            # Every module asked, for what one file imports is compared with what another does.
            "wide": [made.request(made.plan([one], missing, "**"), environment, made.roots) for one in conditions],
            # A cycle found with deferred imports left out is found with them too.
            "cycles": [made.request(made.plan([("beFreeOfCycles", options)], [], "**"), environment, made.roots)
                       for options in ([], [{"ignoring": "deferred-imports"}])],
            "targets": ask([(name, targets[::-1]) for name, targets in conditions]), "roots": ask(conditions, made.roots[::-1]),
            "conditions": conditions,
            # The rule asked of the project's runs of pytest in one request, and each run alone (task 97).
            "runs": runs_of(made, made.plan(conditions, missing, reside), environment),
        })
    return asked


def runs_of(made: Made, plan: dict, environment: dict) -> list:
    """The law of a project's runs (plan 0686, task 97): its rule asked once with a run of pytest for each test folder
    that is a root (its folder that root), the project's run holding the rest; then each run asked alone, with its own
    roots and restricted by path to its own files; then each asked whole, alone. None where no root is a test folder."""
    tests = [root for root in made.roots if root.split("/", 1)[-1] in ("tests/a", "tests/b")]
    if not tests:
        return []
    shared = [root for root in made.roots if root not in tests]
    runs = [{"folder": made.project, "reason": "random", "roots": []}] + [
        {"folder": root, "reason": "random", "roots": [{"path": root, "reason": rules.ROOT_REASON}]} for root in tests]
    whole = {**made.request(plan, environment, shared), "runs": runs}
    restricted, alone = [], []
    for at, run in enumerate(runs):
        steps = [{"name": "that", "args": []}]
        if at:
            steps.append({"name": "resideIn", "args": [run["folder"].split("/", 1)[1] + "/**"]})
        else:
            steps += [{"name": "doNotResideIn", "args": [root.split("/", 1)[1] + "/**"]} for root in tests]
        cut = json.loads(json.dumps(plan))
        cut["chain"][1:1] = steps
        roots = shared + [r["path"] for r in run["roots"]]
        restricted.append(made.request(cut, environment, roots))
        alone.append(made.request(plan, environment, roots))
    return [whole, *restricted, *alone]


def as_alone(message: str) -> str:
    """The words a cause has alone, in its run, where another run's roots answer it with the runs."""
    # On a file, and of a name of the rule's that is asked where the rule selects something (bug 0915).
    opening, closings = "only another run of pytest finds `", ("` here", "and this rule selects no file there")
    start = message.find(opening)
    if start < 0:
        return message
    name = message[start + len(opening):].split("`", 1)[0]
    end = min(at + len(closing) for closing in closings if (at := message.find(closing, start)) >= 0)
    return message[:start] + f"`{name}` is neither a module of the project nor installed in this environment" + message[end:]


# How a finding opens that no module is known to have a name of the rule's, up to the name.
OF_A_NAME = re.compile(r"(?:this rule's|whether the) target (modulesNamed\(.*?\)) names ")


def of_a_name(finding: dict) -> str | None:
    """The name of the rule's that a finding is about, which is said of the rule and not of a file: that no module has it, or that one is
    not known to, or that one has it where the rule declares it missing."""
    named = OF_A_NAME.match(finding["message"])
    expired = finding["message"].startswith("this rule's .expectMissing(") and " has expired: " in finding["message"]
    return None if finding["file"] else named[1] if named else finding["message"].partition(" has expired: ")[0] if expired else None


def names_broken(have_a_say: list, whole: list) -> tuple:
    """Where what the runs say of the rule's own names is not what each that has a say says alone, combined by hand; and how many names
    those runs do not agree about. The name is the rule's and no run's (bug 0915): declared missing, it has expired where any run
    has it, in that run's words; else it is right where any run says nothing of it; not known where one cannot say, in that run's words;
    and nothing for certain where all say so, which is said once."""
    def said(findings: list) -> dict:
        by_name = collections.defaultdict(set)
        for finding in findings:
            if (name := of_a_name(finding)) is not None:
                by_name[name].add(as_alone(finding["message"]))
        return by_name
    each, now, out, disputed = [said(findings) for findings in have_a_say], said(whole), [], 0
    for name in sorted({name for of_a_run in [*each, now] for name in of_a_run}):
        alone = [of_a_run.get(name, set()) for of_a_run in each]
        every = set().union(*alone)
        disputed += any(them != alone[0] for them in alone)
        opens = {message for message in every if " is not known: " in message}
        if name.startswith("this rule's"):
            right = now[name] == every
        elif not all(alone):
            right = not now[name]
        elif opens:
            right = now[name] == opens
        else:
            # One that only a run with no say finds is said to be that run's, and not what of the project's bears it.
            right = len(now[name]) == 1 and any(message.startswith(tuple(now[name])) for message in every)
        if not right:
            out.append(f"what the runs say of {name} is {sorted(now[name])}, and each alone {[sorted(them) for them in alone]}")
    return out, disputed


def runs_broken(answers: list) -> tuple:
    """Where one request of the runs is answered otherwise than its runs asked alone and combined by hand; how many
    findings name a module only another run holds; and how many names of the rule's its runs do not agree about."""
    if not answers:
        return [], 0, 0
    count = (len(answers) - 1) // 2
    whole, restricted, alone = answers[0], answers[1:1 + count], answers[1 + count:]
    refused = next((answer for answer in alone if not answer["judged"]), None)
    if refused is not None:
        return ([] if whole == refused else [f"a run refuses ({json.dumps(refused)[:300]}), the runs answer {json.dumps(whole)[:300]}"]), 0, 0
    if not whole["judged"] or not all(answer["judged"] for answer in restricted):
        return [f"no run refuses, and the runs answer {json.dumps(whole)[:300]}"], 0, 0
    # A finding about the rule itself names the rule by its sentence, which the restriction changes.
    own = lambda findings: {(f["file"], f["line"], f["element"] if f["file"] else "", as_alone(f["message"]), bool(f.get("bypassFilters")))  # noqa: E731
                            for f in wide_rules.not_the_kernels(findings) if of_a_name(f) is None}
    # Combined as the kernel combines causes (`undecided_violations`): one finding per cause by file, line and message, the
    # first run's, whatever module of the file the next run reads it as (a file two roots hold is two modules).
    by_hand, told = set(), set()
    for answer in restricted:
        # Each run alone says a cause once already, so only a later run's may repeat one.
        said_here = own(answer["findings"])
        by_hand |= {f for f in said_here if not (f[4] and (f[0], f[1], f[3]) in told)}
        told |= {(f[0], f[1], f[3]) for f in said_here if f[4]}
    # That the project bears a name the rule declares missing is said of the runs together only where each run says something of
    # the declaration and none that it has expired: a name whose first part another run holds is that run's, and is declared
    # for this one (plan 0686, task 92; spike 1048).
    BORNE = " declares a name that the project's "
    of_itself = [[f["message"] for f in answer["findings"] if not f["file"]] for answer in restricted]
    expired = {m.partition(" has expired: ")[0] for answer in alone for m in [f["message"] for f in answer["findings"] if not f["file"]] if " has expired: " in m}
    stands = lambda declared: declared not in expired and all(any(m.startswith(declared + " ") for m in said) for said in of_itself)  # noqa: E731
    by_hand = {f for f in by_hand if f[0] or BORNE not in f[3] or stands(f[3].partition(BORNE)[0])}
    out = []
    if own(whole["findings"]) != by_hand:
        out.append(f"the runs' findings are not the runs' own alone: {sorted(own(whole['findings']) ^ by_hand)[:3]}")
    examined, undecided = (sum(answer.get(key, 0) for answer in restricted) for key in ("examined", "undecided"))
    if (whole["examined"], whole.get("undecided", 0)) != (examined, undecided):
        out.append(f"examined {whole['examined']}, undecided {whole.get('undecided', 0)}; the runs alone {examined}, {undecided}")
    # The names are asked of the runs that judge a file the rule's globs select, the rule whole; of each where they select none. A rule
    # here is of modules, so a run examines what its files are, or leaves one that cannot be read undecided.
    have_a_say = [answer["findings"] for answer, of_its_own in zip(alone, restricted) if of_its_own["examined"] or of_its_own.get("undecided")]
    of_names, disputed = names_broken(have_a_say or [answer["findings"] for answer in alone], whole["findings"])
    elsewhere = sum("only another run of pytest finds" in f["message"] for f in whole["findings"] if f["file"])
    return out + of_names, elsewhere, disputed


def broken(asked: dict, answers: dict) -> list:
    """Which laws the engine's answers break."""
    whole, out = answers["whole"], []
    every, fewer = ({place for place in places(answer["findings"]) if not place[2]} if answer["judged"] else set() for answer in answers["cycles"])
    if not fewer <= every:
        out.append(f"a cycle is found only where deferred imports are left out: {fewer - every}")
    if not whole["judged"]:
        return []
    apart = set().union(*(said(answer["findings"]) for answer in answers["apart"]))
    if said(whole["findings"]) != apart:
        out.append(f"together is not apart: {said(whole['findings']) ^ apart}")
    if said(answers["reversed"]["findings"]) != said(whole["findings"]):
        out.append("the order of the conditions changes what is found")
    if places(answers["targets"]["findings"]) != places(whole["findings"]):
        out.append("the order of the targets changes what is found")
    if places(answers["roots"]["findings"]) != places(whole["findings"]):
        out.append(f"the order of the roots changes what is found: {places(answers['roots']['findings']) ^ places(whole['findings'])}")
    return out


def alone(request: dict, base: pathlib.Path, root: str, files: list) -> list:
    """A request of all the files, asked of each of `files` alone (`resideIn` the file): the requests, and the file their findings
    are of. One file asked alone answers as among all, whatever was asked before it: no answer an engine keeps turns on
    the order it was asked in. Of `beFreeOfCycles`, every other module is asked too (`doNotResideIn` the file), for a cycle's cause is
    said by the module that holds its link, for each module asked that it leaves open (bug 0792)."""
    out = []
    cycles = any(step["name"] == "beFreeOfCycles" for step in request["plan"]["chain"])
    for file in files:
        plan = json.loads(json.dumps(request["plan"]))
        plan["chain"][2]["args"] = [file]
        asked = [{**request, "plan": plan}]
        if cycles:
            rest = json.loads(json.dumps(request["plan"]))
            rest["chain"][2] = {"name": "doNotResideIn", "args": [file]}
            asked.append({**request, "plan": rest})
        out.append((asked, os.path.relpath(base / root / file, request["cwd"])))
    return out


def alike_alone(whole: dict, each: list, answers) -> tuple:
    """Where a file asked alone is answered otherwise than among all; and how many were asked and judged both ways. Of
    `beFreeOfCycles`, what all of them say of the file is what it says alone and what the others say of it: the crate's law of
    modules one at a time (`tests/rule_laws.rs`), in two requests rather than one for each module."""
    out, asked = [], 0
    for requests, file in each:
        answers_of = [next(answers) for _ in requests]
        if not whole["judged"] or not all(answer["judged"] for answer in answers_of):
            continue
        asked += 1
        # By their words too: a cause the others say and a second one beside it are at one place.
        among = {finding for finding in said(whole["findings"]) if finding[0] == file}
        by_parts = {finding for answer in answers_of for finding in said(answer["findings"]) if finding[0] == file}
        if by_parts != among:
            out.append(f"`{file}` asked alone{' and with every other module' if len(answers_of) > 1 else ''} is answered otherwise than among "
                       f"all: {sorted(by_parts ^ among)[:3]}")
    return out, asked


def named(base: pathlib.Path, seed: str, python: str, environment: dict, oracle: str, driver: str) -> tuple:
    """One project of `random_names.py`, run by Python, which the evaluator must read as it ran; the rules asked of it,
    and the evaluator's receipt of each."""
    runs = random_names.write(base, seed)
    every = sorted(rules.python_paths(base))
    reads = json.loads(rules.interpreter(python, rules.READER, json.dumps(every)))
    facts = rules.facts_of(python, oracle, driver, every)
    try:
        ran = rules.ran_as_named(python, base, runs, environment, facts)
    except subprocess.CalledProcessError as error:
        if rules.NAMED not in error.cmd:
            raise
        # The maker's fault, not the engine's: the projects of `random_names.py` are made to run (bugs 0762 and 0770).
        raised = (error.stderr or "").strip().splitlines()[-1:] or ["nothing"]
        raise SystemExit(f"random_names.py made a project that Python cannot run, which is the maker's fault and says nothing of the "
                         f"engine: Python raises {raised[0]} as it runs it. Make it again by `random_names.write(<folder>, {seed!r})`, "
                         "and run its `runs/start.py`'s `main()`") from None
    environment = {**environment, "sys_path": []}
    asked, receipts = [], []
    # Names `common` binds only by an import a package's own path may serve, or only under a condition, which Python's run of the
    # project does not hold (bugs 0844 and 0848).
    gone = ["common.gone", "common.cond"]
    resolved = rules.resolutions(python, base, ["runs"], environment, facts, runs["names"] + gone, tuple(runs["names"] + gone))
    should, own = ("should",), ("common.own", "sorted")
    # Those that nobody names, and those that have one within them: `not_read` compares what a name begins with.
    bodies = [name.removeprefix("bodies.") for name in runs["names"] if name.startswith("bodies.")]
    quiet, tops = ([f"bodies.{name}" for name in bodies if "." not in name and name.startswith(begins)] for begins in (random_names.QUIET, ""))
    for subject, *steps in (("calls", should, ("notCall", *runs["names"])), ("references", should, ("notRead", *runs["names"])),
                            ("calls", should, ("notCall", "os.getenv")), ("calls", should, ("notCall", *gone)),
                            ("calls", should, ("notCall", *own)), ("references", should, ("notRead", "os.environ")),
                            # What the filter keeps, by what is examined and by what is asked of it, and what it cannot judge.
                            ("calls", ("call", *runs["names"]), should, ("expectNonEmpty",)), ("calls", ("call", *own), should, ("notCall", *runs["names"])),
                            ("calls", ("call", *gone), should, ("expectEmpty",)),
                            ("references", should, ("notRead", *quiet)), ("references", should, ("notRead", *tops)), ("calls", should, ("notCall", *tops))):
        plan = wide_rules.chain(subject, ("that",), ("resideIn", "**"), *steps)
        plan["chain"][0]["args"] = [wide_rules.made("project", {"root": "runs"})]
        rule, _ = rules.read_rule(plan)
        receipts.append(rules.judge(rule, base, ["runs"], reads, facts, resolved))
        asked.append({"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(base), "plan": plan, "environment": environment,
                      "roots": [{"path": "runs", "reason": rules.ROOT_REASON}]})
    return asked, receipts, ran


# What the random classes are asked beside the project's own names: a class that a source of the standard library says, and builtins;
# and the names that an installed package has for some of these, one of them by a condition.
OF_PYTHON = ("enum.Enum", "ValueError", "Exception", "int", "hands.Kind", "hands.Fault", "hands.Perhaps")
HANDS = "import enum\n\nKind = enum.Enum\nFault = ValueError\nif __name__:\n    Perhaps = int\nelse:\n    class Perhaps:\n        pass\n"


def valued(seed: str) -> tuple:
    """A module of classes, some of them under what a call gives, and that under others: the text of it and of the module that has
    the call, and its classes. A name that a call has given may be given once more by another. A builtin's name is the builtin's,
    or by a `*` what the other module binds where a condition holds."""
    rnd = random.Random(f"{seed}-valued")
    making = f"def made(over):\n    return type('Made', (over,), {{}})\n\n\nif {rnd.choice(('__name__', 'not __name__'))}:\n    class ValueError:\n        pass\n"
    lines, names, given, own = [f"from making import {rnd.choice(('made', '*'))}"], ["object", "ValueError"], [], []
    for n in range(rnd.randint(5, 9)):
        over = rnd.choice(names[-4:])
        if rnd.random() < 0.4:
            name = rnd.choice(given) if given and rnd.random() < 0.3 else f"Given{n}"
            given.append(name)
            lines.append(f"{name} = made({over})")
        else:
            name = f"Own{n}"
            own.append(name)
            lines.append(f"class {name}({over}):\n    pass")
        names.append(name)
    return "\n".join(lines) + "\n", making, own


def elements(base: pathlib.Path, seed: str, python: str, environment: dict, oracle: str, driver: str) -> tuple:
    """One project of `random_elements.py`, run by Python, which the evaluator must read as it ran; the rules asked of it, and
    the evaluator's receipt of each."""
    runs = random_elements.write(base, seed)
    installed = base.with_name(f"{base.name}-installed")
    installed.mkdir()
    (installed / "hands.py").write_text(HANDS)
    text, making, under_a_call = valued(seed)
    (base / "runs" / "valued.py").write_text(text)
    (base / "runs" / "making.py").write_text(making)
    runs = {**runs, "modules": [*runs["modules"], "valued"]}
    every = sorted(rules.python_paths(base))
    reads = json.loads(rules.interpreter(python, rules.READER, json.dumps(every)))
    facts = rules.facts_of(python, oracle, driver, every)
    # `unknown` is of handlers to the one and of enumerations to the other: a recorded set gives each its own.
    ran = rules.ran_as_caught(python, base, runs, environment, facts) + rules.ran_as_hinted(python, base, {**runs, "unknown": runs["enumerations"]}, environment, facts)
    ran["enumerations not known"] = len(runs["enumerations"])
    # What the project's classes extend: some of them asked for, each by the name of its module, as Python has them.
    chosen, own = random.Random(f"{seed}-extend"), []
    for path, read in facts.items():
        module, _ = rules.module_name(pathlib.Path(path), [base / "runs"])
        own += sorted({f"{module}.{each['name']}" for each in read["defs"] if module and module != "making" and each["kind"] == "class" and each["qualname"] == each["name"]})
    named = chosen.sample(sorted(own), min(4, len(own))) + [f"valued.{name}" for name in chosen.sample(under_a_call, min(2, len(under_a_call)))]
    of = rules.ran_as_extended(python, base, {**runs, "names": [*named, *OF_PYTHON], "unknown": None, "sys_path": [str(installed), *environment["sys_path"]]}, environment, facts)
    ran += collections.Counter({"extend": of["yes"], "extend not": of["no"], "extend not known": of["not known"]})
    environment = {**environment, "sys_path": [str(installed)]}
    asks_for = (*named, *OF_PYTHON, "nowhere.Kind")
    resolved = rules.resolutions(python, base, runs["roots"], environment, facts, [*asks_for], asks_for)
    asked, receipts = [], []
    extends = [("classes", ("extend", *names), ("should",), ("notExist",)) for names in (*([name] for name in named), named, *([name] for name in OF_PYTHON), ["enum.Enum", "ValueError"]) if names]
    # The same two words as conditions, alone and of the classes that one of them selects.
    extends += [("classes", ("should",), ("extend", *names)) for names in ([OF_PYTHON[0]], named) if names]
    extends += [("classes", ("extend", *OF_PYTHON), ("should",), ("extend", *named), ("andShould",), ("haveNameMatching", {"regex": "[aeiou]", "flags": ""}))] if named else []
    for subject, *steps in (*extends, ("classes", ("extend", "nowhere.Kind"), ("should",), ("notExist",), ("expectMissing", "nowhere.Kind")),
                            ("exceptHandlers", ("catchBroadly",), ("should",), ("notBeSilent",)), ("exceptHandlers", ("should",), ("notBeSilent",)),
                            ("exceptHandlers", ("catchBroadly",), ("should",), ("notBeSilent",), ("expectEmpty",)), ("exceptHandlers", ("catchBroadly",), ("should",)),
                            ("variables", ("should",), ("haveTypeHints",)), ("variables", ("areClassFields",), ("should",), ("haveTypeHints", {"refuseAny": True})),
                            # Named enumerations: one of the project's own, some of Python's, and one that only an import says there is.
                            ("variables", ("areClassFields",), ("should",), ("haveTypeHints", {"enumerations": [*named[:1], *OF_PYTHON, "nowhere.Kind"]})),
                            # That none is selected (plan 0686, task 94): each that is, and what leaves one undecided.
                            ("exceptHandlers", ("catchBroadly",), ("should",), ("notExist",)), ("comments", ("areTypeIgnores",), ("should",), ("notExist",)),
                            ("classes", ("should",), ("notExist",)), ("classes", ("haveNameMatching", {"regex": "[aeiou].*[0-9]$", "flags": "i"}), ("should",), ("notExist",)),
                            ("comments", ("areTypeIgnores",), ("should",), ("haveAReason",))):
        plan = wide_rules.chain(subject, ("that",), ("resideIn", "**"), *steps)
        plan["chain"][0]["args"] = [wide_rules.made("project", {"root": "."})]
        rule, _ = rules.read_rule(plan)
        receipts.append(rules.judge(rule, base, runs["roots"], reads, facts, resolved))
        asked.append({"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(base), "plan": plan, "environment": environment,
                      "roots": [{"path": root, "reason": rules.ROOT_REASON} for root in runs["roots"]]})
    # A comment is made with a reason or without one.
    found = {(finding["file"], finding["element"]) for finding in receipts[-1]["findings"]}
    made = {(f"runs/{name.replace('.', '/')}.py", text) for name, comments in runs["comments"].items() for text, says in comments if not says}
    if found != made:
        raise SystemExit(f"comments are read otherwise than they were made: {sorted(found ^ made)}")
    return asked, receipts, ran


def kept_alike(requests: list[dict], fresh: list[dict], seed) -> tuple[list[str], int]:
    """Each request asked again on a handle that keeps its project's read and the runs its last rule judged, one handle
    for each project folder, as `eess check` and pytest ask a project's rules (plan 0795, spike 0800): all of them in an order
    shuffled by `seed`, each twice, so that rules of other names, conditions and roots meet what one made. Every answer must be
    the fresh handle's. What differs, and how many were asked."""
    order = list(range(len(requests))) * 2
    random.Random(f"{seed}-kept").shuffle(order)
    held = wide_resolve.native([requests[at] for at in order], kept=True)
    failures = [f"a kept handle answers otherwise than a fresh one: {json.dumps(requests[at]['plan']['chain'][3:])[:200]} in {requests[at].get('cwd')}"
                for at, answer in zip(order, held) if answer != fresh[at]]
    return failures, len(order)


def names_compared(base: pathlib.Path, seed: int, count: int, python: str, environment: dict, oracle: str, driver: str, project=named, what="names") -> tuple:
    """The rules of calls and reads, or of handlers, variables, comments and classes, over projects that run: what differs, and how much
    of what is asked for Python ran."""
    def make(number: int):
        try:
            return project(base / f"{what}-{number}", f"{seed}-{number}", python, environment, oracle, driver)
        except SystemExit as stopped:
            return stopped

    with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count()) as pool:
        made = list(pool.map(make, range(count)))
    failures = [f"{what} {number}: {each}" for number, each in enumerate(made) if isinstance(each, SystemExit)]
    good = [(number, each) for number, each in enumerate(made) if not isinstance(each, SystemExit)]
    # Each file of a project asked alone, for the rules of every name asked for.
    def files_of(number: int) -> list:
        root = base / f"{what}-{number}"
        return sorted(str(path.relative_to(root / "runs")) for path in (root / "runs").rglob("*.py")) if (root / "runs").is_dir() else []
    each = {number: [alone(request, base / f"{what}-{number}", "runs" if what == "names" else ".", files_of(number) if what == "names" else [])
                     for request in made[0][:2]] for number, made in good}
    flat = [request for _, made in good for request in made[0]] + [one for number, _ in good for of in each[number] for ones, _ in of for one in ones]
    fresh = wide_resolve.native(flat)
    answers, counted = iter(fresh), collections.Counter()
    otherwise, counted["kept"] = kept_alike(flat, fresh, f"{seed}-{what}")
    failures += otherwise
    wholes = {}
    for number, (asked, receipts, ran) in good:
        counted += ran
        for index, (request, receipt) in enumerate(zip(asked, receipts)):
            said = next(answers)
            wholes[number, index] = said
            counted["rules"] += 1
            if "refusedFor" in receipt:
                counted["refused"] += 1
                if said["judged"] or receipt["refusedFor"] not in str(said):
                    failures.append(f"{what} {number}: {json.dumps(request['plan']['chain'][3:])}: the evaluator refuses it ({receipt['refusedFor']}), and the engine says {str(said)[:300]}")
                continue
            mine, theirs = wide_rules.view(wide_rules.not_the_kernels(said.get("findings", []))), wide_rules.view(receipt["findings"])
            if not said["judged"] or mine != theirs or said["examined"] != receipt["examined"]:
                failures.append(f"{what} {number}: {json.dumps(request['plan']['chain'][-1])}:\n    the engine's alone: {list(mine - theirs)[:3]}"
                                f"\n    the evaluator's alone: {list(theirs - mine)[:3]}")
            # A law that asks no evaluator: a definition that nobody names is one that nobody reads (bug 1277).
            last = request["plan"]["chain"][-1]
            if last["name"] == "notRead" and all(name.startswith(f"bodies.{random_names.QUIET}") for name in last["args"]):
                counted["unread"] += 1
                failures += [f"{what} {number}: nobody names {', '.join(last['args'])}, and the engine says {finding}" for finding in list(mine)[:3]]
    for number, _ in good:
        for index, of in enumerate(each[number]):
            otherwise, asked = alike_alone(wholes[number, index], of, answers)
            counted["alone"] += asked
            failures += [f"{what} {number}: {law}" for law in otherwise]
    return failures, counted


# What the comparison lets pass beside what it is asked, each as a project Python runs: silent as the evaluator reads it, and red where the
# evaluator is broken in that very shape. For each, what a break puts in place of which of its methods.
LETS_PASS = {
    # `lib` has no `db` yet in what `lib.db` loads: what is half run is `lib.db`, and it is on a cycle by the read of it (bugs 0884 and
    # 0979). Nothing here changes itself as it runs. Broken: the cycle not told.
    "a submodule its package has not got yet": (
        {"lib/__init__.py": "from . import db\n", "lib/db/__init__.py": "from . import late\n", "lib/db/late.py": "import lib.db\nHELD = lib.db\n"},
        {}, ("Cycles", "one", lambda *_: ([set()], False, None))),
    # A name that a `*` import gives when all has run, and not while what it takes from runs: only the `__getattr__` may give it then, and
    # it raises (bug 0935). Broken: said to be so of a module that has no `__getattr__`, where nothing gives it.
    "what only a `__getattr__` may give, beside a `*`": (
        {"pkg/__init__.py": "", "pkg/util.py": "def __getattr__(name: str) -> object:\n    raise AttributeError(name)\nfrom .db import *\n",
         "pkg/db.py": "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from .util import X\n"},
        {"pkg/util.py": "from .db import *\n"}, ("Project", "bound_taken", lambda *_: "served")),
}


def refused_too_many(refused: int, projects: int, written: bool, recorded: int):
    """Why the projects that Python refuses to load where no cycle is written are too many, if they are. Code that Python cannot import
    is not judged (ADR-026), so such a project is not compared with Python's run; but a missed cycle looks the same. A written seed makes
    the same projects every time, so their number is the one recorded beside the seed and any other is a change in what is read; a drawn
    seed may meet a few, one project in `REFUSED_SHARE` at most."""
    if written and refused != recorded:
        return (f"{refused} projects of the written seed are ones Python refuses to load where no cycle is written, and {recorded} is recorded "
                "beside the seed (--refused): a cycle is missed, or the number is to be recorded again with why")
    if not written and refused * REFUSED_SHARE > projects:
        return f"more than one project in {REFUSED_SHARE} is one Python refuses to load where no cycle is written: the evaluator misses cycles"
    return None


def refused_is_told() -> list:
    """Where the limit on refused projects does not fail as it is to: said before anything is compared, so that it is never a line that
    cannot go red."""
    wanted = [((0, 80, True, 0), False), ((1, 80, True, 0), True), ((0, 80, True, 1), True), ((4, 80, False, 0), False), ((5, 80, False, 0), True)]
    return [f"the limit on refused projects answers {not fails} for {asked}" for asked, fails in wanted if bool(refused_too_many(*asked)) != fails]


def lets_pass(base: pathlib.Path, python: str, environment: dict, oracle: str, driver: str) -> list:
    """Where the comparison is red on a shape it is to let pass, or silent on it with the evaluator broken there."""
    def compared(at: pathlib.Path, files: dict) -> str:
        for path, text in files.items():
            (at / path).parent.mkdir(parents=True, exist_ok=True)
            (at / path).write_text(text, encoding="utf-8")
        facts = rules.facts_of(python, oracle, driver, rules.python_paths(at))
        try:
            rules.ran_as_found(python, at, ["."], rules.resolutions(python, at, ["."], {**environment, "sys_path": []}, facts, []), facts)
        except SystemExit as stopped:
            return str(stopped)
        return ""

    failures = []
    for number, (shape, (files, broken, (owner, method, instead))) in enumerate(LETS_PASS.items()):
        told = compared(base / f"lets-{number}", files)
        if told:
            failures.append(f"{shape}: Python runs it as it is read, and the comparison says {told}")
        read = getattr(getattr(rules, owner), method)
        setattr(getattr(rules, owner), method, instead)
        try:
            if not compared(base / f"lets-{number}-broken", {**files, **broken}):
                failures.append(f"{shape}: the comparison is silent with the evaluator broken there")
        finally:
            setattr(getattr(rules, owner), method, read)
    return failures


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("python")
    parser.add_argument("--projects", type=int, default=80)
    parser.add_argument("--rules", type=int, default=6)
    parser.add_argument("--seed", type=int, default=None)
    parser.add_argument("--refused", type=int, default=0, help="with --seed: how many of its projects Python refuses to load where no cycle is written")
    parser.add_argument("--only-names", action="store_true", help="while iterating: the projects of calls and reads alone")
    parser.add_argument("--only-elements", action="store_true", help="while iterating: those of handlers, variables, comments and classes alone")
    parser.add_argument("--number", type=int, action="append", default=[], help="while iterating: this project of the seed alone (repeatable)")
    parser.add_argument("--keep", type=pathlib.Path, default=None, help="make the projects here and leave them")
    args = parser.parse_args()
    seed = args.seed if args.seed is not None else random.SystemRandom().randrange(10**9)
    started = time.time()
    print(f"random rules: seed {seed}", flush=True)
    environment = rules.environment_for(args.python, random_names.NAMES, classes=True)
    oracle, driver = load("facts").ORACLE, load("wide").DRIVER
    failures, counted = [], collections.Counter()
    with tempfile.TemporaryDirectory(prefix="eess-py-random-") as tmp:
        base = (args.keep or pathlib.Path(tmp)).resolve()
        failures += refused_is_told()
        failures += lets_pass(pathlib.Path(tmp).resolve(), args.python, environment, oracle, driver)
        projects = [] if args.only_names or args.only_elements else [Made(base / str(n), f"{seed}-{n}", args.rules) for n in args.number or range(args.projects)]

        def evaluate(made: Made):
            try:
                return evaluated(made, args.python, environment, oracle, driver)
            except SystemExit as stopped:
                return stopped

        with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count()) as pool:
            theirs = list(pool.map(evaluate, projects))
        asked = [laws(made, environment) for made in projects]
        # Each condition asked of each of some files alone, against all of them.
        def some_files(made: Made) -> list:
            root = made.base / made.project
            # Of the files the walk of the whole keeps: none in a hidden folder, a venv or a package store, or that `ignore` leaves out.
            def kept(path: pathlib.Path) -> bool:
                over = path.relative_to(root).parents
                hidden = any(part.startswith(".") or part in ("node_modules", "__pycache__") for part in path.relative_to(root).parts)
                return not hidden and not any((root / folder / "pyvenv.cfg").is_file() for folder in over) and not any(
                    fnmatch.fnmatch(str(path.relative_to(root)), glob) for glob in made.ignore or [])
            files = sorted(str(path.relative_to(root)) for path in root.rglob("*.py") if kept(path)) if root.is_dir() else []
            return random.Random(made.seed).sample(files, min(4, len(files)))
        each = [[alone(request, made.base, made.project, some_files(made)) for rule in of for request in rule["wide"]] for made, of in zip(projects, asked)]
        flat = [request for of in asked for rule in of for request in (rule["whole"], rule["reversed"], rule["targets"], rule["roots"], *rule["apart"], *rule["wide"], *rule["cycles"], *rule["runs"])]
        flat += [request for of in each for one in of for requests, _ in one for request in requests]
        fresh = wide_resolve.native(flat)
        # Each request asked twice more, shuffled, on a handle that keeps its project's read and runs (`kept_alike`).
        otherwise, counted["kept"] = kept_alike(flat, fresh, seed)
        failures += otherwise
        answers = iter(fresh)
        seen_wide = []
        for number, made, want, of in zip(args.number or range(args.projects), projects, theirs, asked):
            widened = []
            seen_wide.append(widened)
            at = f"project {number} (roots {made.roots}, path {made.sys_path}, ignore {made.ignore})"
            if isinstance(want, SystemExit):
                failures.append(f"{at}: {want}")
            else:
                counted += want[1]
            for index, rule in enumerate(of):
                mine = {key: next(answers) for key in ("whole", "reversed", "targets", "roots")}
                mine["apart"] = [next(answers) for _ in rule["apart"]]
                mine["wide"] = [next(answers) for _ in rule["wide"]]
                widened.extend(mine["wide"])
                mine["cycles"] = [next(answers) for _ in rule["cycles"]]
                runs, elsewhere, disputed = runs_broken([next(answers) for _ in rule["runs"]])
                counted["runs"] += bool(rule["runs"])
                counted["elsewhere"] += elsewhere
                counted["disputed"] += disputed
                failures += [f"project {number} (roots {made.roots}): runs: {law}" for law in runs]
                counted["rules"] += 1
                counted["cycles"] += any(not place[2] for answer in mine["cycles"] if answer["judged"] for place in places(answer["findings"]))
                name = f"{at}: {json.dumps(made.plan(*made.rules[index])['chain'][3:])}"
                failures += [f"{name}: {law}" for law in broken(rule, mine)]
                if isinstance(want, SystemExit):
                    continue
                for one, answer in zip(rule["conditions"], mine["wide"]):
                    if answer["judged"] and one[0] in IMPORTS:
                        alike, otherwise = answered_alike(made, want[2], [one], answer["findings"])
                        counted["alike"] += alike
                        failures += [f"{name}: {law}" for law in otherwise]
                receipt, whole = want[0][index], mine["whole"]
                if "refusedFor" in receipt or not whole["judged"]:
                    if ("refusedFor" in receipt) == whole["judged"]:
                        failures.append(f"{name}: the evaluator {json.dumps(receipt)[:200]}, the engine {json.dumps(whole)[:200]}")
                    continue
                counted["red"] += receipt["red"]
                engine = wide_rules.view(wide_rules.not_the_kernels(whole["findings"]))
                evaluator = wide_rules.view(receipt["findings"])
                if engine != evaluator or whole["examined"] != receipt["examined"]:
                    failures.append(f"{name}:\n    the engine's alone: {list((engine - evaluator))[:3]}\n    the evaluator's alone: {list((evaluator - engine))[:3]}")
        for number, made, of, wide in zip(args.number or range(args.projects), projects, asked, each):
            wholes = [answer for answer in seen_wide.pop(0)] if seen_wide else []
            for whole, one in zip(wholes, wide):
                otherwise, asked = alike_alone(whole, one, answers)
                counted["alone"] += asked
                failures += [f"project {number}: {law}" for law in otherwise]
        if args.number:
            print("\n".join(failures) or f"0 of {counted['rules']} rules differ")
            return 1 if failures else 0
        names, ran = names_compared(base, seed, 0 if args.only_elements else args.projects, args.python, environment, oracle, driver)
        others, held = names_compared(base, seed, 0 if args.only_names else args.projects, args.python, environment, oracle, driver, elements, "elements")
    print(f"{'✗' if names else '✓'} random names — {ran['rules']} rules of calls and reads over {args.projects} projects that run; "
          f"{ran['calls']} calls and {ran['references']} reads of what is asked for, as Python ran them; {ran['unread']} rules of definitions that nobody names; {ran['alone']} files asked alone; {ran['kept']} requests asked on a kept handle · {len(names)} differ")
    print(f"{'✗' if others else '✓'} random elements — {held['rules']} rules of handlers, variables, comments and classes over {args.projects} projects that run; "
          f"{held['broad']} handlers broad and {held['narrow']} not, {held['silent']} silent, {held['not known']} not known; {held['hinted']} names hinted and {held['bare']} not, "
          f"{held['enumerations']} enumerations, {held['enumerations not known']} of them not known, {held['declared']} types declared by a call, {held['extend']} classes that extend one asked for, {held['extend not']} that do not and {held['extend not known']} not known, as Python ran them; {held['kept']} requests asked on a kept handle · {len(others)} differ")
    failures += names + others
    if args.only_names or args.only_elements:
        print("\n".join((names + others)[:8]))
        return 1 if names or others else 0
    too_little = None
    if any(held[what] < args.projects for what in ("broad", "narrow", "silent", "not known", "hinted", "bare", "enumerations", "enumerations not known", "extend", "extend not", "extend not known")):
        too_little = "Python ran too few handlers of some kind, or has too few names of one: the projects say too little"
    elif any(ran[what] < args.projects for what in ("calls", "references", "unread")):
        too_little = "Python ran too few calls or reads of what is asked for: the projects say too little"
    if too_little:
        # A project that stopped ran nothing, so what stopped it is said first.
        print("\n".join(["  " + failure for failure in (names + others)[:2]] + ["  " + too_little]))
        return 1
    print(f"{'✗' if failures else '✓'} random rules — {counted['rules']} rules over {args.projects} projects, {counted['red']} of them red, {counted['cycles']} over a project with a cycle; "
          f"imports run by Python: {counted['bound']} bound a module, {counted['raised']} raised, {counted['skipped']} skipped; "
          f"let pass: {counted['served']} names that only a `__getattr__` may give, which gave none; asked for a cycle: {counted['half']} modules half run, {counted['submodule']} of them a submodule its package had not got yet; "
          f"{counted['alike']} groups of one file asked; {counted['alone']} files asked alone; {counted['runs']} rules asked of their runs of pytest in one request, "
          f"{counted['elsewhere']} findings of a module only another run holds and {counted['disputed']} names that some of them has and some has not; {counted['kept']} requests asked on a kept handle · {len(failures)} differ ({time.time() - started:.0f} s)")
    for failure in failures[:8]:
        print("  " + failure)
    if failures:
        print(f"  again: random_rules.py {args.python} --projects {args.projects} --rules {args.rules} --seed {seed} --keep <folder>")
    # Code that Python cannot import is not judged (ADR-026): a project where Python itself refuses to load a module for one only partly
    # run, and the source as written holds no cycle through it, is not compared with Python's run of it. By Python's own answer alone,
    # and seldom: more than one project in twenty would be the evaluator missing cycles, not the projects.
    print(f"  {counted['refused']} of {args.projects} projects hold a module that Python refuses to load half run where no cycle is written: not compared with Python there")
    too_many = refused_too_many(counted["refused"], args.projects, args.seed is not None, args.refused)
    if too_many:
        print("  " + too_many)
        return 1
    if counted["red"] * 4 < counted["rules"]:
        print("  fewer than one rule in four is red: the projects say too little")
        return 1
    if counted["runs"] * 10 < counted["rules"]:
        print("  fewer than one rule in ten is asked of its runs: the projects say too little")
        return 1
    # Of 14 seeds the one that draws fewest draws 5 of them, so no higher floor would stand.
    if not counted["disputed"]:
        print("  no name of a rule is had by some of its runs and not by others: the projects say too little")
        return 1
    if counted["cycles"] * 50 < counted["rules"]:
        print("  fewer than one rule in fifty is over a project with a cycle: the projects say too little")
        return 1
    # Far below what any run gives, so that only a run that asks next to nothing is red, never an unlucky seed.
    if counted["bound"] < args.projects or counted["raised"] < args.projects or counted["alike"] * 100 < counted["rules"]:
        print("  too few imports were run by Python, or too few reach one file: the projects say too little")
        return 1
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
