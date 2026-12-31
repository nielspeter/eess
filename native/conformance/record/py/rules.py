"""The reference evaluator of eess-py's rules (plan 0686, task 31; spike 0695 point 12): each rule of a
case set judged in Python over what CPython reads of the project, never by eess-py-native, and written
as the receipt the engine must give. Never shipped.

    python3 -I rules.py <case set> <python> [<python> ...]

`<case set>` holds `fixture/` (the project the rules read, the working directory of each request) and
`rules.json` (`{"rules": [{"name", "plan", "roots"?, "environment"?, "select"?, "verdict"?, "pending"?}]}`, each plan
as the host's builder writes one, its roots relative to `fixture/` (`.` when absent), what its environment
holds otherwise than the interpreter's own (a `sys_path`, relative to `fixture/` too, a finder); a hand-written verdict, red or
green and the kind of what reds it, with the task that judges it while the engine refuses it
(`pending`), spike 0695 point 12).
The answers are written to its `cases.json`, keyed by each interpreter's `major.minor`: the environment
the request carries, and for each rule what the engine must answer (`eess-py-rules/1`,
`native/conformance/SCHEMA.md`).

What is CPython's answer: whether each file reads (`compile` of its bytes by each interpreter, so its
byte-order mark and coding cookie are CPython's to read; not UTF-8, and a cookie of another codec, are
eess-py's declines, decision 3), and each file's facts (`facts.py`'s oracle, run by each interpreter: its
definitions, their annotations and decorators, and what each decorator's name resolves to), and which
module each import and each module a rule names is found as (`resolve.py`'s oracle: importlib's finders,
running nothing). What is
eess-py's rule semantics, written here from spike 0695 and the kernel's rules for a rule's shape, apart
from the engine's code: the walk (a folder left out only by a marker), the globs (picomatch's rules,
implemented here), the filters, the conditions and what each finding says, `examined`, and the kernel's
outcome for the rule's shape. A rule this evaluator does not judge yet is written as such, naming the
step, and the engine must refuse it by name.
"""

import ast
import collections
import concurrent.futures
import copy
import functools
import hashlib
import importlib.util
import itertools
import json
import keyword
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import types
import warnings

# `facts.py` and `wide.py` are loaded from here, for CPython's facts: no bytecode written beside them.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


own_path, meant = load("own_path"), load("names")

# eess-py's own steps judged so far, on the subjects they are judged on (plan 0686, tasks 30 and 33 to 41).
JUDGED = {
    "functions": {"resideIn", "doNotResideIn", "arePublic", "areMethods", "areAsync", "haveDecorator",
                  "haveTypeHints", "notHaveTypeHints", "expectMissing", "notExist"},
    "calls": {"resideIn", "doNotResideIn", "call", "notCall", "expectMissing", "notExist"},
    "references": {"resideIn", "doNotResideIn", "notRead", "expectMissing", "notExist"},
    "modules": {"resideIn", "doNotResideIn", "notImport", "onlyImport", "beFreeOfCycles", "expectMissing", "notExist"},
    "variables": {"resideIn", "doNotResideIn", "arePublic", "areClassFields", "haveTypeHints", "notHaveTypeHints", "notExist"},
    "exceptHandlers": {"resideIn", "doNotResideIn", "catchBroadly", "notBeSilent", "notExist"},
    "comments": {"resideIn", "doNotResideIn", "areTypeIgnores", "haveAReason", "notExist"},
    "classes": {"resideIn", "doNotResideIn", "haveNameMatching", "extend", "expectMissing", "notExist"},
}
# The steps that ask for what a module defines, by its name.
DEFINED = ("call", "haveDecorator", "extend", "extend!", "notCall", "notRead")
SUBJECTS = ("functions", "modules", "calls", "references", "exceptHandlers", "variables", "comments", "classes")
SHARED = {"that", "and", "should", "andShould", "because", "rule", "excluding", "expectEmpty",
          "expectNonEmpty", "expectAllExcluded"}
FILTERS = {"resideIn", "doNotResideIn", "arePublic", "areMethods", "areAsync", "haveDecorator", "call",
           "areClassFields", "catchBroadly", "areTypeIgnores", "haveNameMatching", "extend"}
# The words that ask of a class after `.should()` what they select it by before it: a step that asks has `!` after its name here.
ASKED_TOO = {"haveNameMatching", "extend"}

# Runs in the interpreter being recorded: for each file of a list (read from standard input), whether
# it reads, as one line of JSON. Nothing is run. The bytes are CPython's to read (`compile` of the
# bytes: its byte-order mark and its coding cookie), and eess-py's decision 3 is applied on top: a
# file whose bytes are not UTF-8, with no cookie, is declined `not-utf-8`; a cookie naming a codec
# other than UTF-8 and ASCII declines the file, with the name (`{"encoding": <name>}`). CPython
# refuses a file with a NUL byte, and one whose cookie contradicts its byte-order mark, whatever the
# codec, so there its answer stands.
READER = load("parse").COOKIE + r"""
import json, sys
out = {}
for path in json.load(sys.stdin):
    try:
        data = open(path, "rb").read()
    except OSError:
        out[path] = "not-read"
        continue
    written, codec = cookie(data) or (None, "utf-8")
    if b"\0" not in data:
        if codec in ("utf-8", "utf-8-sig"):
            try:
                data.decode("utf-8")
            except UnicodeDecodeError:
                out[path] = "not-utf-8"
                continue
        elif codec != "ascii" and not data.startswith(codecs.BOM_UTF8):
            out[path] = {"encoding": written}
            continue
    try:
        compile(data, "<source>", "exec", dont_inherit=True)
        out[path] = "facts"
    except SyntaxError as error:
        out[path] = {"syntax": error.lineno or 1, "python": "%d.%d" % sys.version_info[:2]}
    except (RecursionError, MemoryError):
        out[path] = "nested-too-deeply"
print(json.dumps(out))
"""

ENVIRONMENT = r"""
import sys
import _imp, builtins, importlib.machinery as machinery, json
print(json.dumps({
    "version_info": list(sys.version_info[:3]),
    "sys_path": [],
    "builtin_module_names": sorted(sys.builtin_module_names),
    "frozen_module_names": sorted(_imp._frozen_module_names()),
    "frozen_package_names": sorted(n for n in _imp._frozen_module_names() if _imp.is_frozen_package(n)),
    "stdlib_module_names": sorted(sys.stdlib_module_names),
    "extension_suffixes": machinery.EXTENSION_SUFFIXES,
    "meta_path_finders": [],
    "pth_import_lines": [],
    "builtin_names": sorted(dir(builtins)),
}))
"""

# What a host sends of the standard library for the names a rule asks for (ADR-026 clause 1): each module of it that one of
# them lies in, with what `dir()` says as it is imported, and the first part past it where the module serves that; `null`
# for one that cannot be imported here, another platform's. Never a module of anybody else's, whose code would run.
NAMED_STDLIB_MODULES = r"""
import contextlib, importlib, io, json, sys, warnings
warnings.simplefilter("ignore")
out = {}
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
                out[module] = None
            # Else no module of that name is there: what is past the one before it is a name in it.
            break
        except Exception:
            out[module] = None
            break
        out[module] = sorted({*(out.get(module) or ()), *dir(held), *more})
print(json.dumps(out))
"""


# What a host sends for a rule that asks what a class extends (ADR-026 clause 1): of `builtins`, and of each module of the
# standard library that is built in or an extension file in Python's own folder, each class with what it is and extends, by the
# names that these modules have for them; or why the module cannot be imported.
COMPILED_CLASSES = r"""
import builtins, importlib.machinery, json, pathlib, sys, sysconfig
own = [pathlib.Path(sysconfig.get_path(key)) for key in ("stdlib", "platstdlib")]
own = {*own, *(folder / "lib-dynload" for folder in own)}
def is_compiled(name):
    if name in sys.builtin_module_names:
        return True
    return any((folder / (name + suffix)).is_file() for folder in own for suffix in importlib.machinery.EXTENSION_SUFFIXES)
held, out = {"builtins": builtins}, {}
for name in sorted(sys.stdlib_module_names):
    if is_compiled(name):
        try:
            held[name] = importlib.import_module(name)
        except Exception as error:
            out[name] = f"{type(error).__name__}: {error}"
classes = {module: {name: each for name, each in vars(of).items() if isinstance(each, type) and name[:2] != "__"} for module, of in held.items()}
def its_name(each):
    names = [(name != each.__name__, list(held).index(module), name, module) for module, of in classes.items() for name, other in of.items() if other is each]
    _, _, name, module = min(names, default=(None, None, each.__qualname__, each.__module__))
    return name if module == "builtins" else module + "." + name
for module, of in classes.items():
    out[module] = {name: [its_name(above) for above in each.__mro__] for name, each in of.items()}
print(json.dumps(out, sort_keys=True))
"""


def environment_for(python: str, names, classes: bool = False) -> dict:
    """The environment a host sends with a rule that asks for these names of what modules define, and, with `classes`, one that asks
    what a class extends."""
    environment = json.loads(interpreter(python, ENVIRONMENT))
    environment["named_stdlib_modules"] = json.loads(interpreter(python, NAMED_STDLIB_MODULES, json.dumps(sorted(names))))
    return {**environment, "compiled_classes": json.loads(interpreter(python, COMPILED_CLASSES))} if classes else environment


def glob_regex(glob: str, dot: bool = False) -> re.Pattern:
    """A glob as picomatch reads one: a leading `./` stripped; `**` any number of whole folders, `*` and `?` within one
    name, neither matching a name that starts with a dot but with `dot`; `{a,b}` alternatives, each a glob; a backslash
    before a character, that character; `[…]` one character of a class, `[^…]` one that is none of it (`[!…]` is a class that holds `!`); `!(a|b)` a name that is none of
    the alternatives, and `@(…)`, `+(…)`, `*(…)`, `?(…)` one, some, any number or at most one of them; a `|` that no group holds, this glob or that one."""
    glob = glob.removeprefix("./")
    crossing = STARS_AND_EXTENSIONS.match(glob)
    if crossing:
        # picomatch's fast path, which the engine's reader follows: a glob that is `**` and extensions (`**.gen.py`) is a run
        # of any characters, `/` among them, with no name that starts with a dot, and then the extensions. Any other `**`
        # joined to more of a name is read star by star, within the name (the review of task 107's second pull request).
        no_dot = r"(?!\.{1,2}(?:/|\Z))" if dot else r"(?!\.)"
        run = r"(?:(?!(?:\A|/)\.{1,2}(?:/|\Z)).)*?" if dot else r"(?:(?!(?:\A|/)\.).)*?"
        return re.compile(no_dot + run + re.escape(crossing[1]) + r"\Z")
    # A `|` that no group holds: the engine's reader hands such a glob to picomatch's own reading, which writes the `|` into
    # its regular expression, so the glob is this or that. What follows one begins no name: a `*` there may match a dot,
    # and a `**` is two stars.
    halves = alternatives(glob, "|")
    return re.compile("(?:" + "|".join(glob_body(half, dot, n == 0, n + 1 == len(halves)) for n, half in enumerate(halves)) + r")\Z")


#: A glob that is `**` and one or more extensions of letters, digits and `_`, and nothing else.
STARS_AND_EXTENSIONS = re.compile(r"\*\*((?:\.[A-Za-z0-9_]+)+)\Z")

#: A backslash before a character's code, which the engine's reader takes for that character.
ESCAPED_CODE = re.compile(r"x([0-9A-Fa-f]{2})|u([0-9A-Fa-f]{4})|c([A-Za-z])|([1-3][0-7]{0,2}|[4-7][0-7]?)")

#: What a backslash before a letter or a digit is, where the engine's reader gives it a meaning: it writes the two into a
#: regular expression as JavaScript reads one. Before any other character, that character.
ESCAPES = {"v": r"\v", "n": r"\n", "t": r"\t", "f": r"\f", "r": r"\r", "0": r"\x00", "b": r"\b", "B": r"\B", "s": r"\s", "S": r"\S",
           "d": "[0-9]", "D": "[^0-9]", "w": "[A-Za-z0-9_]", "W": "[^A-Za-z0-9_]"}


def closing(glob: str, at: int, opens: str, closes: str) -> int:
    """Where the bracket that opens at `at` closes, those inside it counted; -1 where it does not."""
    depth, i = 0, at
    while i < len(glob):
        if glob[i] == "\\":
            i += 1
        elif glob[i] == opens:
            depth += 1
        elif glob[i] == closes:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


def alternatives(text: str, between: str) -> list:
    """`text` split at each `between` that no bracket holds."""
    out, depth, last, i = [], 0, 0, 0
    while i < len(text):
        if text[i] == "\\":
            i += 1
        elif text[i] in "({":
            depth += 1
        elif text[i] in ")}":
            depth -= 1
        elif text[i] == between and depth == 0:
            out.append(text[last:i])
            last = i + 1
        i += 1
    return [*out, text[last:]]


def glob_body(glob: str, dot: bool, start: bool, whole: bool) -> str:
    """The regular expression of a glob, or of a part of one: `start`, where the part begins a name; `whole`, where nothing
    follows it."""
    out, i = "", 0
    name = r"(?!\.{1,2}(?:/|\Z))" if dot else r"(?!\.)"
    while i < len(glob):
        c = glob[i]
        begins = (start and i == 0) or (i > 0 and glob[i - 1] == "/")
        group = closing(glob, i + 1, "(", ")") if c in "!@+*?" and glob.startswith("(", i + 1) else -1
        if c == "\\" and i + 1 < len(glob):
            code = ESCAPED_CODE.match(glob, i + 1)
            if code:
                # A character by its code, as JavaScript's regular expression reads one: two hexadecimal digits after `x`,
                # four after `u`, a control character after `c` and a letter, up to three octal digits.
                digits, control, octal = code[1] or code[2], code[3], code[4]
                out += re.escape(chr(int(digits, 16) if digits else ord(control) % 32 if control else int(octal, 8)))
                i = code.end()
            else:
                out += ESCAPES.get(glob[i + 1], re.escape(glob[i + 1]))
                i += 2
        elif group != -1:
            any_of = "(?:" + "|".join(glob_body(each, dot, begins, False) for each in alternatives(glob[i + 2:group], "|")) + ")"
            if c == "!":
                # A name that is none of them, with what follows it: what follows is read again after it.
                after = glob_body(glob[group + 1:], dot, False, whole) + r"\Z" if whole else r"(?=/|\Z)"
                out += f"(?:(?!{any_of}{after}){name if begins else ''}[^/]*?)"
            else:
                out += any_of + {"@": "", "+": "+", "*": "*", "?": "?"}[c]
            i = group + 1
        elif glob.startswith("**/", i) and begins:
            out += rf"(?:{name}[^/]*/)*"
            i += 3
        elif glob.startswith("/**", i) and i + 3 == len(glob) and whole:
            out += rf"(?:/{name}[^/]*)*"
            i += 3
        elif glob.startswith("**", i) and begins and i + 2 == len(glob):
            # A name that is `**` alone. One joined to more of a name is two stars, each within the name, below.
            out += rf"(?:{name}[^/]*(?:/{name}[^/]*)*)?"
            i += 2
        elif c == "*":
            # A `*` that begins a name never matches one that starts with a dot.
            out += rf"{name}[^/]*" if begins else r"[^/]*"
            i += 1
        elif c == "?":
            out += r"[^/]"
            i += 1
        elif c == "[" and glob.find("]", i + 2) != -1:
            end = glob.find("]", i + 2)
            held = glob[i + 1:end]
            # `^` negates. `!` does not: picomatch negates by it only under `posix`, which eess never passes, so it is one of the
            # class's characters, otherwise than `fnmatch` reads it (bug 1047).
            none_of, held = held[0] == "^", held[1:] if held[0] == "^" else held
            # The engine's reader writes a class into its regular expression as it stands, so one may hold or reach a `/`
            # (`app[/]b`); and a class of plain characters is also the text itself, brackets and all (a folder named `[slug]`).
            one_of = "[" + ("^" if none_of else "") + re.sub(r"([\\\[\]^])", r"\\\1", held) + "]"
            written = glob[i:end + 1]
            plain = not re.search(r"[-*+?.^${}(|)\[\]\\]", written[1:-1])
            out += f"(?:{re.escape(written)}|{one_of})" if plain else one_of
            i = end + 1
        elif c == "{" and closing(glob, i, "{", "}") != -1 and len(alternatives(glob[i + 1:closing(glob, i, "{", "}")], ",")) > 1:
            end = closing(glob, i, "{", "}")
            out += "(?:" + "|".join(glob_body(each, dot, begins, False) for each in alternatives(glob[i + 1:end], ",")) + ")"
            i = end + 1
        else:
            out += re.escape(c)
            i += 1
    return out


def brace_halves(glob: str, start: int, end: int) -> list:
    """The braces with a comma in `glob[start:end]`, but for one inside another or inside a group: of each, for each of its halves,
    the glob that has the half in the brace's place, and where in it the half stands."""
    braces, i = [], start
    while i < end:
        shut = closing(glob, i, "{", "}") if glob[i] == "{" else -1
        halves = alternatives(glob[i + 1:shut], ",") if shut != -1 else []
        if glob[i] == "\\":
            i += 2
        elif glob[i] == "[" and glob.find("]", i + 2) != -1:
            i = glob.find("]", i + 2) + 1
        elif glob[i] == "(" and closing(glob, i, "(", ")") != -1:
            i = closing(glob, i, "(", ")") + 1
        elif len(halves) > 1:
            braces.append([(glob[:i] + half + glob[shut + 1:], i, i + len(half)) for half in halves])
            i = shut + 1
        else:
            i += 1
    return braces


def dead_halves(glob: str, paths: list, start: int = 0, end: int | None = None) -> list:
    """The globs that the halves of a glob's braces make and that match none of `paths`, of a glob that matches one (bug 1241).
    Each half is asked with the other braces as they are, so one of `{a,b}/{x,y}` is dead where nothing is under it at all, and
    of a half that lives the braces in it are asked. A half that is a live one but for the file's ending (`*.{py,pyi}`) is not
    said: such braces mean whichever there is."""
    def but_for_ending(text: str) -> str:
        stem, dot, ending = text.rpartition(".")
        return stem + dot if dot and "/" not in ending else text

    dead = []
    for halves in brace_halves(glob, start, len(glob) if end is None else end):
        lives = {half: any(glob_regex(half).match(path) for path in paths) for half, _, _ in halves}
        for half, first, last in halves:
            if lives[half]:
                dead += dead_halves(half, paths, first, last)
            elif not any(lives[other] and but_for_ending(other) == but_for_ending(half) for other in lives):
                dead.append(half)
    return list(dict.fromkeys(dead))


def letters_apart(one: str, other: str) -> int:
    """How many letters are dropped, added or changed between two names."""
    row = list(range(len(other) + 1))
    for n, letter in enumerate(one, 1):
        row, over = [n], row
        for m, its in enumerate(other, 1):
            row.append(min(over[m] + 1, row[m - 1] + 1, over[m - 1] + (letter != its)))
    return row[-1]


def near_to(glob: str, files: list) -> str:
    """The folders and files whose name is near the first name of the glob that nothing there has, in the folders that the names
    before it match: at most a third of its letters apart, an ending not counted. Nothing where a brace or a group stands before
    that name or in it."""
    names = glob.removeprefix("./").split("/")
    for n, name in enumerate(names):
        if "{" in name or "(" in name:
            break
        before = glob_regex("/".join(names[:n]))
        beside = set()
        for path in files:
            parts = path.split("/")
            for at in range(len(parts)):
                over = "/".join(parts[:at])
                if before.match(over) if over and n else not over and set(names[:n]) <= {"**"}:
                    beside.add("/".join(parts[:at + 1]))
        if any(glob_regex(name).match(path.rpartition("/")[2]) for path in beside):
            continue
        apart = {path: letters_apart(name, path.rpartition("/")[2]) for path in beside}
        near = sorted((path for path in beside if apart[path] * 3 <= len(name.rpartition(".")[0] or name) + 2), key=lambda path: (apart[path], path))
        listed = [f"`{path}`" for path in near[:5]]
        named = " and ".join([", ".join(listed[:-1]), listed[-1]] if len(listed) > 1 else listed)
        return f"; near it {'is' if len(listed) == 1 else 'are'} {named}" if listed else ""
    return ""


def negation(written: str) -> tuple:
    """A glob without the `!`s that negate it, and whether an odd number does: `!(` opens a group, and negates nothing."""
    negated = False
    while written.startswith("!") and not written.startswith("!("):
        written, negated = written[1:], not negated
    return written, negated


def matches(glob: str, path: str) -> bool:
    glob, negated = negation(glob)
    return bool(glob_regex(glob).match(path)) != negated


def leave_out(folder: pathlib.Path, name: str):
    """Spike 0695 point 3: a folder is left out only by a marker; a package is always walked."""
    if (folder / "__init__.py").is_file() or (folder / "__init__.pyi").is_file():
        return None
    if (folder / "pyvenv.cfg").is_file():
        return "a venv: it holds pyvenv.cfg"
    if (folder / "conda-meta").is_dir():
        return "a conda environment: it holds conda-meta"
    if name.startswith("."):
        return "a hidden folder"
    if name in ("node_modules", "__pycache__"):
        return f"{name}, which is not the project's source"
    return None


def is_somebody_elses(folder: pathlib.Path) -> bool:
    """Whether what a folder holds is none of the project's: what is installed (a venv, a package store), and the files a
    version control keeps. No name beside `node_modules` can be a package's, and a package is always the project's."""
    if (folder / "__init__.py").is_file() or (folder / "__init__.pyi").is_file():
        return False
    return (folder / "pyvenv.cfg").is_file() or (folder / "conda-meta").is_dir() or folder.name in ("node_modules", ".git", ".hg", ".jj", ".svn")


def python_files(folder: pathlib.Path) -> int:
    """The `.py` files under a folder not walked, as the walk would keep them were nothing left out:
    files and links to files; a link to a folder not entered."""
    count = 0
    for entry in os.scandir(folder):
        if entry.is_symlink():
            count += entry.name.endswith(".py") and pathlib.Path(entry.path).is_file()
        elif entry.is_dir():
            count += python_files(pathlib.Path(entry.path))
        elif entry.is_file():
            count += entry.name.endswith(".py")
    return count


#: How much of a folder the walk leaves out is read (plan 0686, task 107; ADR-016), in entries of its folders, as the
#: engine's `project::Bounds` holds them: to count its Python files for the note, and to say what a dead glob matches there.
COUNTED, WALKED = 100_000, 500_000


def holds_more_than(folder: pathlib.Path, entries: int) -> bool:
    """Whether a folder not walked holds more than `entries` entries, its folders' own among them; a link to a folder is
    one entry and is not entered."""
    left, inside = entries, [folder]
    while inside:
        listed = list(os.scandir(inside.pop()))
        left -= len(listed)
        if left < 0:
            return True
        inside += [pathlib.Path(entry.path) for entry in listed if entry.is_dir(follow_symlinks=False)]
    return False


def counted(folder: pathlib.Path) -> dict:
    """What a left-out folder's entry says of its Python files: how many, or, of a folder that holds more entries than are
    read for the count, that bound."""
    return {"moreThan": COUNTED} if holds_more_than(folder, COUNTED) else {"files": python_files(folder)}


def from_cwd(project: dict, path: str) -> str:
    """A path from the project's root written from the working directory, as a refusal names it."""
    root = project.get("root", ".").rstrip("/")
    return path if root in (".", "") else f"{root}/{path}"


def python_said(count: int) -> str:
    return f"{count} Python file{'' if count == 1 else 's'}"


#: What holds Python and is no `.py` file (bug 0931): one of each kind and several of it, in the order a run says them.
UNREAD = {"a notebook": "notebooks", "a Cython source": "Cython sources", "a `.pyw` file": "`.pyw` files",
          "a script whose first line names Python": "scripts whose first line names Python",
          "a file with no suffix that cannot be read": "files with no suffix that cannot be read"}
ONLY_PY = "eess-py reads only `.py` files"


def unread_kind(file: pathlib.Path):
    """Which of `UNREAD` a file is that is no `.py` file: by its suffix, or, of a name with none, by a `#!` line that names Python."""
    if "." in file.name:
        return {"ipynb": "a notebook", "pyx": "a Cython source", "pyw": "a `.pyw` file"}.get(file.name.rpartition(".")[2])
    try:
        with file.open("rb") as opened:
            line = opened.read(256).partition(b"\n")[0]
    except OSError:
        return "a file with no suffix that cannot be read"
    return "a script whose first line names Python" if re.match(rb"#!.*python", line, re.DOTALL) else None


def is_unread(left: dict) -> bool:
    return left["reason"].endswith(ONLY_PY)


def not_read(project: dict, left_out: list) -> str:
    """What a run says of the files that hold Python and are no `.py` file: each kind with its count and its first three."""
    kinds = []
    for one, many in UNREAD.items():
        names = [f"`{from_cwd(project, left['path'])}`" for left in left_out if left["reason"] == f"{one}: {ONLY_PY}"]
        if names:
            named = ", ".join(names[:3] + [f"and {len(names) - 3} more"] * (len(names) > 3))
            kinds.append(f"{f'{len(names)} {many}' if len(names) > 1 else '1' + one[1:]} ({named})")
    return f"; not read, for {ONLY_PY}: {', '.join(kinds)}" if kinds else ""


def no_python(project: dict, left_out: list) -> str:
    """Why a project whose walk kept no Python file is one: what the walk left out that holds a Python file or may, the first
    eight, then how many more, and what holds Python and is no `.py` file."""
    ignored = "the project's ignore"
    held = [left for left in left_out if left.get("files") != 0 and not is_unread(left)]
    at = lambda left: left["path"] if left["reason"] == ignored else from_cwd(project, left["path"])  # noqa: E731
    said = lambda left: (', ' + python_said(left['files']) if 'files' in left  # noqa: E731
                         else f", more than {left['moreThan']} entries, not counted" if 'moreThan' in left else '')
    items = [f"`{at(left)}` ({left['reason']}{said(left)})" for left in held]
    items = items[:8] + [f"and {len(items) - 8} more"] * (len(items) > 8)
    nothing = f"No Python file lies under the project's root `{project.get('root', '.')}`"
    left = f" but in what the walk leaves out: {', '.join(items)}" if items else ""
    return f"{nothing}{left}{not_read(project, left_out)}."


def named_folders(root: pathlib.Path, fixture: pathlib.Path, project: dict, roots: list):
    """The folders the rule names under the project's root (its `scriptDirs`, the request's roots),
    each from the root with `/`, or why the rule is refused: a `scriptDirs` entry must be a folder
    under the project's root, and a root under the project's must be a folder."""
    named = []
    base = pathlib.Path(os.path.normpath(root))
    for folder in project.get("scriptDirs", []):
        path = pathlib.Path(os.path.normpath(root / folder))
        if not path.is_relative_to(base):
            return None, {"refusedFor": "outside the project's root", "path": f"`{folder}`"}
        if not path.is_dir():
            return None, {"refusedFor": "which is no folder", "path": f"`{folder}`"}
        named.append(path)
    for folder in roots:
        path = pathlib.Path(os.path.normpath(fixture / folder))
        if path.is_relative_to(base) and not path.is_dir():
            return None, {"refusedFor": "is no folder: the host derives", "path": f"`{os.path.normpath(folder)}`"}
        named.append(path)
    relative = sorted({p.relative_to(base).as_posix() for p in named if p.is_relative_to(base)} - {"."})
    return relative, None


def under(root: pathlib.Path, folders: list) -> list:
    """The folders that lie under the project's root, each by its path from it, in the order given."""
    return list(dict.fromkeys(folder.relative_to(root).as_posix() for folder in folders if folder != root and folder.is_relative_to(root)))


def walk(root: pathlib.Path, ignore: list, named: list, project: dict):
    """The `.py` files under `root` (paths from it, in the order the engine lists them: names by their
    bytes), and what is not walked, each with why. A folder the rule names, and each on the way to one,
    is walked whatever marks it; what lies beside the way in a folder passed through is left out."""
    files, left_out, unreadable, links = [], [], [], []

    def on_the_way(relative):
        return any(n.startswith(relative + "/") for n in named)

    def beside_the_way(relative):
        """The nearest marked ancestor the walk enters only toward a named folder, and its marker,
        read from the nearest up and stopping at a named one."""
        at = relative
        while "/" in at:
            ancestor = at.rsplit("/", 1)[0]
            if ancestor in named:
                return None
            if on_the_way(ancestor):
                marker = leave_out(root / ancestor, ancestor.rsplit("/", 1)[-1])
                if marker is not None:
                    return ancestor, marker
            at = ancestor
        return None

    def decide(folder, relative):
        if relative in named or on_the_way(relative):
            return None
        own = leave_out(folder, relative.rsplit("/", 1)[-1])
        if own is not None:
            return own
        beside = beside_the_way(relative)
        if beside is None:
            return None
        return f"in `{beside[0]}`, {beside[1]}, which the walk enters only toward a folder the rule names"

    def into(folder: pathlib.Path, relative: str):
        try:
            entries = sorted(os.scandir(folder), key=lambda e: os.fsencode(e.name))
        except OSError as error:
            unreadable.append(relative)
            return
        for entry in entries:
            path = f"{relative}/{entry.name}" if relative else entry.name
            if entry.is_symlink():
                target = pathlib.Path(entry.path)
                if target.is_dir():
                    entry_out = {"path": path}
                    links.append((entry_out, target))
                    left_out.append(entry_out)
                elif target.is_file():
                    files.append(path)
                else:
                    left_out.append({"path": path, "reason": "a symbolic link to nothing"})
            elif entry.is_dir():
                reason = decide(pathlib.Path(entry.path), path)
                if reason is None:
                    into(pathlib.Path(entry.path), path)
                else:
                    left_out.append({"path": path, "reason": reason, **counted(pathlib.Path(entry.path))})
            elif entry.is_file():
                files.append(path)

    into(root, "")
    # A link to a folder is disclosed by where its target lies, once the walk is done: walked under
    # its own path (no count), left out (counted), or outside the project (uncounted).
    base = root.resolve()
    for entry_out, target in links:
        what = "a package" if (target / "__init__.py").is_file() or (target / "__init__.pyi").is_file() else "a folder"
        real = target.resolve()
        if not real.is_relative_to(base):
            entry_out["reason"] = f"a symbolic link to {what} outside the project, not followed"
            continue
        rel = real.relative_to(base).as_posix()
        rel = "" if rel == "." else rel
        gone = any(rel == g["path"] or rel.startswith(g["path"] + "/") for g in left_out if g is not entry_out) \
            or any(rel == u or rel.startswith(u + "/") for u in unreadable)
        if gone:
            entry_out["reason"] = f"a symbolic link to {what}, not followed"
            entry_out.update(counted(target))
        else:
            entry_out["reason"] = f"a symbolic link to `{rel or '.'}`, which the walk enters there"
    for name in named:
        for gone in left_out:
            if name == gone["path"] or name.startswith(gone["path"] + "/"):
                return None, {"refusedFor": "the walk cannot enter it", "path": f"`{from_cwd(project, name)}`"}
    kept, passed, ignored, unread = [], {}, {}, []
    seen = {"ignored": [], "others": [], "beside": {}}
    for path in files:
        kind = None if path.endswith(".py") else unread_kind(root / path)
        if not path.endswith(".py") and kind is None:
            seen["others"].append(path)
            continue
        parent = path.rsplit("/", 1)[0] if "/" in path else ""
        beside = beside_the_way(path)
        if beside is not None and kind is not None:
            seen["others"].append(path)
            continue
        if beside is not None:
            ancestor, marker = beside
            reason = (f"{marker}; the walk enters it only toward a folder the rule names" if ancestor == parent
                      else f"in `{ancestor}`, {marker}, which the walk enters only toward a folder the rule names")
            entry = passed.setdefault(parent, {"path": parent, "reason": reason, "files": 0})
            entry["files"] += 1
            seen["beside"].setdefault(parent, []).append(path)
            continue
        glob = next((g for g in ignore if matches(g, path)), None)
        if glob is None and kind is None:
            kept.append(path)
        elif glob is None:
            unread.append((path, kind))
        else:
            ignored[glob] = ignored.get(glob, 0) + 1
            seen["ignored"].append(path)
    left_out += list(passed.values())
    left_out += [{"path": g, "reason": "the project's ignore", "files": n} for g, n in ignored.items()]
    left_out += [{"path": path, "reason": f"{kind}: {ONLY_PY}"} for path, kind in unread]
    return (kept, left_out, unreadable, seen), None


def read_rule(plan):
    """The rule's subject, `project()` and steps, or why this evaluator does not judge it, or why the
    rule is refused."""
    head, *steps = plan["chain"]
    subject = head["name"]
    if subject not in SUBJECTS or subject not in JUDGED:
        return None, {"notJudged": f"{subject}()"}
    project = head["args"][0]["chain"][0]["args"][0]
    rule = {"subject": subject, "project": project, "steps": [], "expect": None, "id": None, "select": False,
            "because": None, "suggestion": None, "docs": None}
    asserting = False
    for step in steps:
        name = step["name"]
        if name in ("expectEmpty", "expectNonEmpty"):
            rule["expect"] = name
        elif name in SHARED:
            if name in ("that", "should"):
                asserting = name == "should"
                rule["steps"].append((name, []))
            elif name == "rule":
                for key in ("id", "because", "suggestion", "docs"):
                    rule[key] = step["args"][0].get(key, rule[key])
            elif name == "because":
                rule["because"] = step["args"][0]
        elif name in JUDGED[subject]:
            refused = (misread_targets(name, step["args"]) if name in ("notImport", "onlyImport")
                       else None if name == "expectMissing" and declares_one_with_not(step["args"]) else misread_options(name, step["args"], subject))
            if refused:
                return None, refused
            if name in (*DEFINED, "expectMissing") and not step["args"]:
                return None, {"refusedFor": "takes at least one name", "path": f"{name}()"}
            # A name is compared with the project's own, so it is one.
            misnamed = [arg for arg in step["args"] if name in DEFINED and not dotted(arg)
                        or name == "expectMissing" and not (isinstance(arg, dict) or dotted(arg) or may_be_a_glob(arg))]
            if misnamed:
                return None, {"refusedFor": "takes dotted names", "path": f'"{misnamed[0]}"'}
            if name == "haveNameMatching" and [type(arg) for arg in step["args"]] != [dict]:
                return None, {"refusedFor": "takes one pattern", "path": f"{name}()"}
            # A condition asserts, so it is written after `.should()`: before it, it is refused.
            if name not in FILTERS and name != "expectMissing" and not asserting:
                return None, {"refusedFor": "written before .should()", "path": f"`{name}()`"}
            rule["steps"].append((f"{name}!" if asserting and name in ASKED_TOO else name, step["args"]))
        else:
            return None, {"notJudged": f"{name}()"}
    if subject == "comments" and not any(name == "areTypeIgnores" for name, _ in rule["steps"]):
        return None, {"refusedFor": "does not say which comments", "path": ".areTypeIgnores()"}
    return rule, None


def stale_of(rule) -> list:
    """The names `.expectMissing()` declares that declare nothing, in the order written: one that no condition of the rule has in
    `modulesNamed()` and no step of it asks for. Each is a finding of the rule itself where it is judged, which nothing lowers,
    and no refusal at the reading of the plan (plan 0686, task 92, its first step: spike 1048)."""
    named = asked_for(rule)
    return [missing for missing in names_missing(rule) if missing not in named]


def asked_for(rule) -> set:
    """The names that a condition of the rule has in `modulesNamed()`, or that a step of it asks for."""
    named = {text for kind, texts in targets_of(rule) for text in texts if kind == "modulesNamed"}
    return named | {text for name, args in rule["steps"] if name in DEFINED for text in args}


def declarations(rule) -> list:
    """Each text that `.expectMissing()` declares, in the order written, with the names its `not` says are something else."""
    declared = []
    for name, args in rule["steps"]:
        if name == "expectMissing":
            answers = [arg["not"] for arg in args if isinstance(arg, dict)]
            others = [answers[0]] if answers and isinstance(answers[0], str) else answers[0] if answers else []
            declared += [(text, others) for text in args if isinstance(text, str)]
    return declared


def globs_of(rule) -> list:
    """The globs of the rule's `files()`, as written."""
    return [text for kind, texts in targets_of(rule) for text in texts if kind == "files"]


def names_missing(rule) -> list:
    """The declared texts that are dotted names, but for one that the rule has as a glob of `files()` alone (`legacy.py`)."""
    named, globs = asked_for(rule), globs_of(rule)
    return [text for text, _ in declarations(rule) if dotted(text) and (text in named or text not in globs)]


def globs_missing(rule) -> list:
    """The declared texts that are globs of the rule's `files()`, or no names, each with what its `not` says (plan 1248)."""
    globs = globs_of(rule)
    return [(text, others) for text, others in declarations(rule) if not dotted(text) or text in globs]


def declares_one_with_not(args: list) -> bool:
    """Whether a declaration is one text and `not`: a name, or a list of them."""
    if len(args) != 2 or not isinstance(args[1], dict) or list(args[1]) != ["not"]:
        return False
    others = args[1]["not"] if isinstance(args[1]["not"], list) else [args[1]["not"]]
    return bool(others) and all(isinstance(text, str) and text for text in [args[0], *others])


def may_be_a_glob(text) -> bool:
    """Whether a declared text that is no name may be a glob: a path, a pattern or a Python file's name."""
    return isinstance(text, str) and (any(sign in text for sign in "/*?[{") or text.endswith(".py"))


def slip_beside(text: str, others: list, files: list):
    """The nearest name one slip from the first name of a declared glob that nothing there has, in the folders that the names
    before it match, but for those that `others` answers: the name as far as it, the whole glob with it, where it is, and which
    slip it is. None where that name is a pattern or one letter."""
    names = in_the_project(text).split("/")
    for n, name in enumerate(names):
        over = glob_regex("/".join(names[:n]), dot=True)
        beside = {}
        for path in files:
            parts = path.split("/")
            for at in range(len(parts)):
                folder = "/".join(parts[:at])
                if set(names[:n]) <= {"**"} if not folder else n and over.match(folder):
                    beside.setdefault("/".join(parts[:at + 1]), parts[at])
        if any(glob_regex(name, dot=True).match(own) for own in beside.values()):
            continue
        if len(name) < 2 or any(sign in name for sign in "*?[({\\"):
            return None
        turned = {name[:at] + name[at + 1] + name[at] + name[at + 2:] for at in range(len(name) - 1)}
        slips = sorted((letters_apart(name, own), at) for at, own in beside.items() if letters_apart(name, own) == 1 or own in turned)
        for apart, at in slips:
            written = "/".join([*names[:n], beside[at]])
            if written not in others:
                # A glob that ends with a folder's name reaches nothing in it.
                rest = names[n + 1:] or ["**"] * (at not in files)
                return written, "/".join([written, *rest]), at, "one letter off" if apart == 1 else "with two letters the other way round"
        return None
    return None


def in_the_project(glob: str) -> str:
    """A glob without the leading `./` and the trailing `/` that no name of a file has."""
    return glob.removeprefix("./").rstrip("/")


def further_in(text: str, others: list, files: list):
    """Where the files that a glob names lie behind some folder, for its author reckoned from there: the first such file, the glob
    from the project's folder that names it, what `not` answers it by, and how many more folders have one. None where `others`,
    each a glob or a folder, answers for every such file."""
    glob, there = in_the_project(text), {}
    folder = None if glob.endswith("**") else glob_regex(glob, dot=True)
    answers = [glob_regex(in_the_project(other), dot=True) for other in others]
    for path in files:
        parts = path.split("/")
        if any(answer.match("/".join(parts[:n])) for answer in answers for n in range(1, len(parts) + 1)):
            continue
        for at in range(1, len(parts)):
            over, inside = "/".join(parts[:at]), parts[at:]
            if matches(glob, "/".join(inside)):
                there.setdefault(f"{over}/{glob}", (path, ""))
                break
            if folder and any(folder.match("/".join(inside[:n])) for n in range(1, len(inside))):
                there.setdefault(f"{over}/{glob}/**", (path, "/**"))
                break
    if not there:
        return None
    written = min(there)
    path, ending = there[written]
    return path, written, written if len(there) == 1 else f"**/{glob}{ending}", len(there) - 1


def folder_met(text: str, files: list):
    """The first folder of the files that a glob matches as it is written, reaching nothing in it (`**/infra`, `src/inf*`)."""
    glob = in_the_project(text)
    read = glob_regex(glob, dot=True)
    folders = ("/".join(path.split("/")[:n]) for path in files for n in range(1, path.count("/") + 1))
    return None if glob.endswith("**") else next((folder for folder in folders if read.match(folder)), None)


# What is said of a file that is there now, where it may be one that a build makes (ADR-018).
MADE_BY_A_BUILD = ("Where a build makes that file, run the build before the rules in a fresh clone too: no text of the rule is right both "
                   "with it and without it.")


def declared_glob_faults(rule, files: list, at_fault):
    """What is wrong with the globs a rule declares missing (ADR-018 rule 3, plan 1248), with what to do: one that no `files()` of
    the rule has is stale, one that a file meets has expired, one that is met further in is written from there, and one that is one
    slip from what is there says which is meant. Of one that is at fault itself (`at_fault`) the target is told."""
    globs = globs_of(rule)
    for text, others in globs_missing(rule):
        said = f"this rule's .expectMissing('{text}')"
        met = next((path for path in files if matches(text, path)), None)
        if text not in globs:
            has = "names " + ", ".join(f"'{glob}'" for glob in globs) if globs else "names nothing that can be declared missing"
            yield f"{said} is stale: the rule {has}, and not '{text}'", "Write the text as the rule has it, or remove the declaration."
        elif met:
            yield f"{said} has expired: {met} is there", f"Remove the declaration. {MADE_BY_A_BUILD}"
        elif folder_met(text, files):
            alone = " If files alone are meant, write their ending in the glob." if "*" in text.rpartition("/")[2] else ""
            yield (f"{said} has expired: the folder {folder_met(text, files)} is there, and the glob matches it and nothing in it",
                   f"Remove the declaration, and write '{text.rstrip('/')}/**' in the rule to reach what is in it.{alone}")
        elif at_fault(text):
            continue
        elif further_in(text, others, files):
            path, written, answer, more = further_in(text, others, files)
            one, are = ("one of them is", "they are") if more else ("that is", "it is")
            folders = f", with what is in {more} more folder{'s' * (more > 1)}" if more else ""
            answers = ", ".join(f"'{other}'" for other in [*others, answer])
            answers = answers if not others else f"[{answers}]"
            yield (f"{said} hides {path}, which is there{folders}: a glob is read from the project's folder, and '{text}' is written from another",
                   f"If {one} meant, write '{written}' in the rule and remove the declaration. If '{text}' is "
                   f"right as it is, say that {are} something else: .expectMissing('{text}', {{ not: {answers} }}).")
        else:
            near = slip_beside(text, others, files)
            if near:
                written, whole, at, slip = near
                then = ("write it in the rule and remove the declaration" if any(matches(whole, path) for path in files)
                        else "write it in the rule and declare that missing, for nothing meets it either")
                answers = ", ".join(f"'{other}'" for other in [*others, written])
                answers = answers if not others else f"[{answers}]"
                yield (f"{said} has a near name: '{written}' is there ({at}), {slip}",
                       f"If '{whole}' is meant, {then}. If '{text}' is right as it is, say that "
                       f"'{written}' is something else: .expectMissing('{text}', {{ not: {answers} }}).")


# Whether the set being recorded excuses files from Python's own run of their imports (`rewritten_at_run_time`).
EXCUSED = False


def declaration_fault(rule, name: str, project, cwd: pathlib.Path):
    """What is wrong with a declaration that a name is missing which no target and no step of the rule names, so that it rests on
    the imports of the modules judged (plan 0686, task 92; spike 1048), with what to do: it has expired where the name has a
    module; it is stale where no import that nothing holds is of it; it is contradicted where the project's own folder bears
    the name; and it declares nothing where the name's first part is there. None where it holds, or where what it rests on is not
    known. A project with no Python asks only whether it is stale."""
    remove = "Remove the declaration."
    if project is None:
        return stale_said(name, rule), remove
    found = project.found(name)
    if found or project.known_to_python(name):
        at = [path for a in found[:1] for path in ([a["path"]] if a["found"] == "file" else a.get("portions", []))]
        shown = [pathlib.Path(p).relative_to(cwd).as_posix() if pathlib.Path(p).is_relative_to(cwd) else p for p in at]
        is_ = " and ".join(f"`{p}`" for p in shown) or "the standard library's"
        return f"this rule's .expectMissing('{name}') has expired: `{name}` is {is_}.", remove
    if name not in project.met:
        return stale_said(name, rule), remove
    may = project.declarable(name)
    if may[0] == "borne":
        _, path, folder = may
        fix = f"{remove} If the import is of that file, {on_its_path(folder)}." if folder else remove
        return (f"this rule's .expectMissing('{name}') declares a name that the project's `{project.from_cwd(path)}` bears: what the project "
                "holds is not missing"), fix
    if may[0] == "held":
        return (f"this rule's .expectMissing('{name}') declares what cannot be missing: `{may[1]}` is there, and what it gives as `{name}` "
                "is not read"), remove
    return None


def stale_said(name: str, rule) -> str:
    """What is said of a stale declaration: of a rule whose conditions judge imports, that no import of what it selects is of
    the name either."""
    imports = (f", no step of it asks for it, and no import of the modules it selects is of a module `{name}` that nothing holds"
               if targets_of(rule) else ", and no step of it asks for it")
    return f"this rule's .expectMissing('{name}') is stale: no condition of the rule has `{name}` in modulesNamed(){imports}"


def dotted(text) -> bool:
    return isinstance(text, str) and all(part.isidentifier() for part in text.split("."))


def misread_targets(name: str, args: list):
    """Why an import condition's made values are refused, if they are."""
    if not args:
        return {"refusedFor": f"{name}() takes one or more of", "path": "files()"}
    for arg in args:
        if isinstance(arg, str):
            # A text is told the value it is meant as: a name where it is one, else a glob.
            meant = "modulesNamed" if dotted(arg) and not arg.endswith(".py") else "files"
            return {"refusedFor": f"{name}() takes {meant}('{arg}')", "path": f", not '{arg}'"}
        calls = arg.get("chain", []) if isinstance(arg, dict) else []
        if len(calls) != 1 or calls[0]["name"] not in ("files", "modulesNamed", "stdlib", "thirdParty"):
            return {"refusedFor": f"{name}() takes one or more of", "path": "is none of files()"}
        kind, texts = calls[0]["name"], calls[0]["args"]
        if kind in ("stdlib", "thirdParty"):
            if texts:
                return {"refusedFor": f"{kind}() takes nothing", "path": f"{name}()"}
            continue
        if not texts:
            return {"refusedFor": f"{kind}() takes one or more texts", "path": f"{name}()"}
        for text in texts:
            if kind == "files" and text.startswith("!"):
                return {"refusedFor": "files() names the files its globs match", "path": f"'{text}'"}
            if kind == "modulesNamed" and not dotted(text):
                return {"refusedFor": "modulesNamed() takes module names", "path": f"'{text}'"}
    return None


def targets_judged(rule) -> list:
    """The made values of the rule's import conditions, each its factory, its texts, and whether the condition forbids it."""
    return [(arg["chain"][0]["name"], arg["chain"][0]["args"], name == "notImport")
            for name, args in rule["steps"] if name in ("notImport", "onlyImport") for arg in args]


def targets_of(rule) -> list:
    """The made values of the rule's import conditions, each its factory and its texts."""
    return [(kind, texts) for kind, texts, _ in targets_judged(rule)]


def target_said(kind: str, texts: list) -> str:
    quoted = ", ".join(f"'{text}'" for text in texts)
    return {"files": f"files {quoted}", "modulesNamed": f"modules named {quoted}", "stdlib": "the standard library",
            "thirdParty": "third-party modules"}[kind]


# The options each step reads (plan 0686, task 34), in the order a rule's sentence lists them; each is
# true or false, false being the same as leaving it out.
OPTIONS = {"haveTypeHints": ["ignoreStarArgs", "ignoreInitReturn", "refuseAny", "enumerations"], "beFreeOfCycles": ["ignoring"]}
# An option that takes one of some texts, and no flag; and one that takes a list of dotted names.
TEXTS = {"ignoring": ["deferred-imports"]}
NAMES_IN = ("enumerations",)


# The options that read on one subject alone, of a step that reads on others too.
ONLY_ON = {"ignoreStarArgs": "functions", "ignoreInitReturn": "functions", "enumerations": "variables"}


def pattern_said(pattern: dict) -> str:
    """A pattern as TypeScript writes it: its text between slashes, and its flags."""
    return f"/{pattern['regex']}/{pattern['flags']}"


def name_matches(name: str, pattern: dict) -> bool:
    """Whether the pattern is found anywhere in the name, by Python's `re`: the sets hold only patterns that ECMAScript reads the same."""
    return re.search(pattern["regex"], name, re.I if pattern["flags"] == "i" else 0) is not None


def misread_options(name: str, args: list, subject: str):
    """Why a step given an options object is refused, if it is: an option it does not read, there or on this subject, or a
    value the option does not take."""
    for options in args if name != "haveNameMatching" else []:
        if not isinstance(options, dict):
            continue
        for option, value in options.items():
            if option not in OPTIONS.get(name, []):
                return {"refusedFor": f"{name}()", "path": f"`{option}`"}
            if option in TEXTS:
                if value not in TEXTS[option]:
                    return {"refusedFor": "not one of", "path": f"`{option}`"}
            elif option in NAMES_IN:
                if not isinstance(value, list) or not value:
                    return {"refusedFor": "not a list of dotted names", "path": f"`{option}`"}
                if misnamed := [text for text in value if not dotted(text)]:
                    return {"refusedFor": "takes dotted names", "path": json.dumps(misnamed[0])}
            elif not isinstance(value, bool):
                return {"refusedFor": "not true or false", "path": f"`{option}`"}
    for option in OPTIONS.get(name, []):
        if ONLY_ON.get(option, subject) != subject and option in given(name, args):
            return {"refusedFor": f"reads on {ONLY_ON[option]}(), not on {subject}()", "path": f"`{option}`"}
    return None


def given(name: str, args: list) -> set:
    """The options a step was given."""
    return {option for options in args if isinstance(options, dict) for option, value in options.items() if value}


def names_in_options(steps) -> list:
    """Each name that an option of a step takes, with the step and the option."""
    each = [(name, option, value) for name, args in steps for options in args if isinstance(options, dict) for option, value in options.items() if option in NAMES_IN]
    return [(name, option, text) for name, option, value in each if isinstance(value, list) for text in value if dotted(text)]


def words(name: str) -> str:
    """A step's name as a rule's sentence reads it: `doNotResideIn` is `do not reside in`."""
    return re.sub("[A-Z]", lambda m: " " + m.group(0).lower(), name)


def sentence(rule) -> str:
    """The rule as one sentence: the subject, its filters after "that", its conditions after "should"."""
    said, asserting = {False: [], True: []}, False
    for name, args in rule["steps"]:
        if name in ("that", "should"):
            asserting = name == "should"
            continue
        name = name.removesuffix("!")
        if name in ("notImport", "onlyImport"):
            said[asserting].append(f"{words(name)} " + " or ".join(
                target_said(arg["chain"][0]["name"], arg["chain"][0]["args"]) for arg in args))
        elif name == "haveNameMatching":
            said[asserting].append(f"{words(name)} {pattern_said(args[0])}")
        elif name != "expectMissing":
            values = {option: value for arg in args if isinstance(arg, dict) for option, value in arg.items()}
            texts_of = lambda o: [values[o]] if o in TEXTS else values[o] if o in NAMES_IN else []  # noqa: E731
            options = [" ".join([words(o), *([", ".join(f"'{text}'" for text in texts_of(o))] if texts_of(o) else [])])
                       for o in OPTIONS.get(name, []) if o in given(name, args)]
            texts = [f"'{arg}'" for arg in args if isinstance(arg, str)]
            said[asserting].append(" ".join([words(name), *([", ".join(texts)] if texts else []), *([f"({', '.join(options)})"] if options else [])]))
    out = words(rule["subject"])
    if said[False]:
        out += " that " + " and ".join(said[False])
    if said[True]:
        out += " should " + " and ".join(said[True])
    return out


def is_static(function, facts) -> bool:
    """Whether a decorator of `function` is the builtin `staticmethod`, as the scopes resolve its name; one
    a `*` import may rebind is read as it is written, so its first parameter is asked for its hint."""
    for name in function["decorator_names"]:
        for read in facts["references"] if name else []:
            if (read["line"], read["col"], read["parts"]) == (name["line"], name["col"], name["parts"]):
                if read["qualified"] in ("staticmethod", "builtins.staticmethod"):
                    return True
                if read["declined"] and name["parts"][-1] == "staticmethod":
                    return True
    return False


def hints(function, facts):
    """Each place of `function` a type hint can be, in order, with its annotation: its parameters, as a
    reader writes them (`*args`), and its return; and the receiver, which needs none: the first
    positional parameter of a method that is not static."""
    places = [({"vararg": "*", "kwarg": "**"}.get(p["kind"], "") + p["name"], p["annotation"]) for p in function["params"]]
    receiver = (function["in_class"] and not is_static(function, facts)
                and bool(function["params"]) and function["params"][0]["kind"] in ("posonly", "arg"))
    return places, ("its return", function["returns"]), receiver


def listed(places) -> str:
    return ", ".join(p if p == "its return" else f"`{p}`" for p in places)


def is_public(qualname: str) -> bool:
    """No name on the way to the function starts with an underscore, but a dunder's, and it is defined in
    no function."""
    return all(part != "<locals>" and (re.fullmatch(r"__.+__", part) or not part.startswith("_"))
               for part in qualname.split("."))


def is_any(annotation: str, facts) -> bool:
    """Whether an annotation is `Any` and nothing else, whatever the module calls it: by the tree of the
    annotation (a string's, of what it holds) and the names the module's imports bind; an `Any` the
    module defines is its own."""
    # In parentheses, as one written over several lines is read where it stands.
    tree = ast.parse(f"({annotation}\n)", mode="eval").body
    if isinstance(tree, ast.Constant) and isinstance(tree.value, str):
        try:
            tree = ast.parse(f"({tree.value}\n)", mode="eval").body
        except SyntaxError:
            return False
    if isinstance(tree, ast.Attribute):
        while isinstance(tree.value, ast.Attribute):
            tree = ast.Attribute(tree.value.value, tree.attr)
        return isinstance(tree.value, ast.Name) and tree.attr == "Any"
    if not isinstance(tree, ast.Name):
        return False
    for row in facts["imports"]:
        if row["kind"] == "from" and (row["asname"] or row["name"]) == tree.id:
            return row["name"] == "Any"
    own = {d["qualname"] for d in facts["defs"]} | {v["qualname"] for v in facts["variables"]} | {a["name"] for a in facts["type_aliases"]}
    return tree.id == "Any" and "Any" not in own


def have_type_hints(function, facts, options):
    """What the function lacks."""
    places, returns, receiver = hints(function, facts)
    asked = places[receiver:]
    if "ignoreStarArgs" in options:
        asked = [place for place in asked if not place[0].startswith("*")]
    if not ("ignoreInitReturn" in options and function["in_class"] and function["name"] == "__init__"):
        asked.append(returns)
    lacking = [place for place, annotation in asked if annotation is None]
    vague = [place for place, annotation in asked if "refuseAny" in options and annotation is not None and is_any(annotation, facts)]
    said = ([f"no type hint for {listed(lacking)}"] if lacking else []) + ([f"only `Any` for {listed(vague)}"] if vague else [])
    return [f"`{function['qualname']}` has {', and '.join(said)}"] if said else []


def not_have_type_hints(function, facts, _options):
    places, returns, _ = hints(function, facts)
    hinted = [place for place, annotation in [*places, returns] if annotation is not None]
    return [f"`{function['qualname']}` has a type hint for {listed(hinted)}"] if hinted else []


# The enumerations of the standard library, and what else declares a type by a call.
ENUMERATIONS = [f"enum.{name}" for name in ("Enum", "Flag", "IntEnum", "IntFlag", "ReprEnum", "StrEnum")]
# The calls of the standard library's that give a member of one.
MEMBERS = ["enum.auto", "enum.member"]
# The packages that give `enum.StrEnum` to a Python that has none, which no newer one holds.
BACKPORTS = ["backports.strenum.StrEnum", "strenum.StrEnum"]
BY_A_CALL = ("NamedTuple", "NewType", "ParamSpec", "TypeAliasType", "TypeVar", "TypeVarTuple", "TypedDict")
DECLARES = ["collections.namedtuple", *ENUMERATIONS, *(f"{module}.{name}" for module in ("typing", "typing_extensions") for name in BY_A_CALL)]


def variable_hints(variable, facts, options, named, project, file: str, own):
    """What a variable lacks to be hinted: it is said once for a name of one scope, where that is bound first."""
    name, called = variable["name"], variable["qualname"]
    if name == "_" or re.fullmatch(r"__.+__", name):
        return []
    if variable["annotation"] is not None:
        return [f"`{called}` has only `Any` for its type hint"] if "refuseAny" in options and is_any(variable["annotation"], facts) else []
    if variable["annotated"] or not variable["first"]:
        return []
    if variable["made_by"] and project.asks(read_at(facts, variable["made_by"]), file, own, DECLARES, False)[0] is True:
        return []
    is_one = lambda named: variable["class"] is not None and project.enumerations(named)[os.path.realpath(file), variable["class"]] == YES  # noqa: E731
    if is_one([]):
        return []
    # At the rule's word, what can be nothing but a member of an enumeration: what a call gives may be anything.
    may_be_any = variable["made_by"] and project.asks(read_at(facts, variable["made_by"]), file, own, MEMBERS, False)[0] is not True
    return [] if is_one(named) and not may_be_any else [f"`{called}` has no type hint"]


def read_at(facts, name: dict) -> dict:
    """The read of a name, by the place and the parts of it."""
    return next(read for read in facts["references"] if (read["line"], read["col"], read["parts"]) == (name["line"], name["col"], name["parts"]))


def written_handler(handler) -> str:
    """A handler as it is written, its first line."""
    if handler["type"] is None:
        return "except:"
    first, *more = re.split(r"[\r\n]", handler["type"], maxsplit=1)
    return f"except{'*' if handler['star'] else ''} {first.rstrip() + '…' if more else first}"


def is_silent(handler) -> bool:
    """Whether nothing a handler runs raises, calls, or reads what it caught."""
    return not any(handler[does] for does in ("raises", "calls", "uses"))


# The words that each tool knows after its name; any other is said to a reader. What follows `ignore` for a spelling checker are
# the words it passes over.
WORDS = {"codespell": "ignore", "cspell": "ignore|disable|enable|disable-line|disable-next-line|words", "fmt": "off|on|skip", "isort": "off|on|skip|skip_file|split",
         "mypy": "ignore-errors|ignore_errors|disable-error-code|enable-error-code", "pragma": "(?i:no[ -]?cover|no[ -]?branch)", "pylint": "disable|disable-next|enable|skip-file",
         "pyrefly": "ignore-errors", "ruff": "disable|enable|file-ignore|ignore", "yapf": "disable|enable"}
CODES, NAMES = r"(?:[ \t]*\[[^\]]*\])?", r"(?:=[ \t]*[A-Za-z0-9_\"-]*(?:[ \t]*,[ \t]*[A-Za-z0-9_\"-]*)*)?"
# An instruction to a tool, where a part of a comment begins with it: to a type checker, to a linter, with the codes it names,
# to another, with the list it is given; and a waiver of eess's, which is another rule's.
INSTRUCTION = re.compile("|".join([
    r"type:[ \t]*ignore(?![A-Za-z0-9]|[^\x00-\x7f])" + CODES, r"(?:pyright|ty|pyrefly):[ \t]*ignore(?![A-Za-z0-9-]|[^\x00-\x7f])" + CODES,
    r"(?:(?:flake8|ruff):[ \t]*)?(?i:noqa|nosec)(?![\w-])(?:[ \t,:]*[A-Za-z]+[0-9]+(?![A-Za-z0-9]))*", "eess-exclude.*",
    *(rf"{tool}:[ \t]*(?i:{words})(?![\w-])" + (".*" if tool in ("codespell", "cspell") else NAMES + CODES) for tool, words in WORDS.items())]))


def says_why(text: str) -> bool:
    """Whether a type ignore gives a reason: a word or a number in it that is no instruction's, before it or after."""
    for part in text.split("#")[1:]:
        while part := re.sub(r"^[\W_]+", "", part):
            instruction = INSTRUCTION.match(part)
            if not instruction:
                return True
            part = part[instruction.end():]
    return False


# What each condition's finding says to do, where the rule gives no suggestion of its own.
FIXES = {
    "haveTypeHints": "Annotate each place named with its type; a function that returns nothing returns `None`.",
    "notHaveTypeHints": "Remove the annotations named.",
    "haveTypeHints, variables": "Annotate the name where it is bound (`name: str = …`), or on a line of its own above a statement that binds several (`name: str`). In a dataclass an annotated name becomes a field: write `ClassVar[…]` for one that is not. An alias of a type is `Name: TypeAlias = …`.",
    "notHaveTypeHints, variables": "Remove the annotation.",
    "haveAReason": "Say why in the comment itself, after a second `#` (`# type: ignore[code]  # why`), or correct what it silences and remove it.",
    "notImport": "Remove the import, or move what needs it to a module the rule does not select.",
    "onlyImport": "Remove the import, or allow what it names.",
    "notCall": "Remove the call, or move what needs it to a module the rule does not select.",
    "notRead": "Remove the use, or move what needs it to a module the rule does not select.",
    "beFreeOfCycles": "Break the cycle: move what its modules share to a module that imports none of them. An import moved into a function still counts, but for a rule that asks `beFreeOfCycles({ ignoring: 'deferred-imports' })`.",
    "beFreeOfCycles, deferred": "Break the cycle: move what its modules share to a module that imports none of them, or import it inside the function that uses it.",
    "notExist": "Remove it, or change it so that the rule's filters no longer select it.",
    "haveNameMatching!": "Rename the class, or change the pattern where the name is right.",
}
# A silent handler's: a waiver is offered by the rule's id, for one of a rule that has none waives nothing.
RAISE, NARROW = "Log the exception or raise it again", "catch only the exceptions the code has an answer to"
# What to do about a name that nothing holds; and about a module that a namespace package has not.
INSTALL_OR_CORRECT = ("install the package that provides it in this environment", "correct the name")
GENERATE_OR_CORRECT = ("generate or install the package that holds it in this environment", "correct the name")
MOST_NAMED = 5
FIX_THE_CAUSE = "Fix the cause the message names, so the rule can judge this subject."


def parted(said: str) -> tuple:
    """A cause's words as why it is one and what to do about it, where they say that: they part at the first `; ` that is
    in no name they quote between backticks."""
    quoted = False
    for at, letter in enumerate(said):
        quoted ^= letter == "`"
        if not quoted and said.startswith("; ", at):
            return said[:at], said[at + 2:]
    return said, None


def or_listed(names) -> str:
    """Names as a sentence lists them: `a`, `b` or `c`."""
    each = [f"`{name}`" for name in names]
    return " or ".join(filter(None, [", ".join(each[:-1]), each[-1]]))


def or_else(said: str, other: str) -> str:
    """A cause's words with another thing to do."""
    return f"{said}, or {other}" if parted(said)[1] else f"{said}; {other}"


def or_declared(said: str, name: str) -> str:
    """Why a name the rule asks for may be nobody's, with that the rule may declare it so."""
    declare = f"declare it with .expectMissing('{name}')"
    return or_else(said, declare if parted(said)[1] else f"correct the name, or {declare}")


def fix_of(name: str, rule: dict, deferred: bool) -> str:
    """What a condition's finding says to do, where the rule gives no suggestion of its own."""
    if name == "notBeSilent":
        waived = rule["id"] and f"{RAISE}, {NARROW}, or waive it and say why: `# eess-exclude {rule['id']}: <why>` on the line above the `except`."
        return waived or f"{RAISE}, or {NARROW}."
    return FIXES[name + ", deferred"] if deferred else FIXES.get(f"{name}, {rule['subject']}") or FIXES[name]


def advised(said: str) -> str:
    """What to do, as a finding's `Fix:` says it."""
    return f"{said[0].upper()}{said[1:]}."


def scripts_in(folder: str) -> str:
    """The option that makes a folder one that modules are imported from."""
    return f"project({{ scriptDirs: ['{folder}'] }})"


def on_its_path(folder: str) -> str:
    return f"if the program runs with `{folder}` on its path, add {scripts_in(folder)}"


def or_its_folder(actions: tuple, folder) -> str:
    """One of two things to do, or, where a folder of the project's would hold what is missing, to give that."""
    one, other = actions
    return f"{one}, {other}, or, {on_its_path(folder)}" if folder else f"{one}, or {other}"


def folder_over(path: str, name: str):
    """The folder of the project's that what lies at a path would be imported from to be a module of this name."""
    parts = path.split("/")
    parts = parts[:-1] if parts[-1].split(".")[0] == "__init__" else parts
    at = len(parts) - len(name.split("."))
    return ("/".join(parts[:at]) or ".") if at >= 0 and [part.split(".")[0] for part in parts[at:]] == name.split(".") else None


def in_a_row(names: list) -> str:
    each = [f"`{name}`" for name in names]
    return f"{', '.join(each[:-1])} and {each[-1]}" if len(each) > 1 else each[0]


def distance(one: str, other: str) -> int:
    """How many letters are added, dropped or changed between two names."""
    rows = [list(range(len(other) + 1))]
    for at, letter in enumerate(one):
        row = [at + 1]
        for to, its in enumerate(other):
            row.append(min(rows[-1][to] + (letter != its), rows[-1][to + 1] + 1, row[-1] + 1))
        rows.append(row)
    return rows[-1][-1]


def meant_for_nothing(name: str) -> str:
    """What to do about a name that nothing here could hold, installed or not."""
    return f"Correct the name. Where it is meant to name nothing here, declare it with .expectMissing('{name}')."


def as_called(read: dict) -> str:
    """What is read or called, as a finding writes it: as written, but a dotted name written over several lines on one."""
    written = read.get("callee") or read["name"]
    return ".".join(read["parts"]) if read.get("parts") and ("\n" in written or "\r" in written) else written


def told_as(said: str) -> dict:
    """A cause's message, and what its finding says to do: that first, and then what does not suppress it."""
    why, advice = parted(said)
    fix = advised(advice) if advice else FIX_THE_CAUSE
    return {"message": why, "suggestion": f"{fix} {UNSUPPRESSABLE}"}


# The family's words on a finding nothing suppresses (the kernel's `UNSUPPRESSABLE`).
UNSUPPRESSABLE = (
    "This finding cannot be suppressed: not by .warn(), .asSeverity('warn'), .excluding(), a `# eess-exclude` comment, a baseline, or "
    "diff-aware mode. A preset's overrides: { id: 'off' } does remove it, by deleting the rule entirely — that is not a suppression, it "
    "is a permanent decision that never expires.")

CONDITIONS = {"haveTypeHints": have_type_hints, "notHaveTypeHints": not_have_type_hints}

YES, NO, UNKNOWN = "yes", "no", "unknown"
# A name that is there, and that an object has: a rule that asks for it finds it on none (bug 0898).
OF_AN_OBJECT = "of an object"
# What a module's `__getattr__` gives where there is no module of the name: one of its names where its `__all__` lists it.
SERVED = {"listed": YES, "served": UNKNOWN}
OWNERS = {"stdlib": "stdlib", "thirdParty": "third-party"}
# The functions that import the module of a name given alone, as `import` does.
# Why a call that writes a module's name out imports what is not known.
UNWRITTEN = ("it is given a module's name that is written out, and what Python reads that name from, or takes of it, is not: the package of a "
             "relative name, a level, or a `fromlist` that is no list of names")
IMPORTS_BY_NAME = {"importlib.import_module", "importlib.__import__", "__import__", "builtins.__import__", "__builtins__.__import__"}
# The plugins that pytest imports from its own package by a short name: `builtin_plugins` of `_pytest/config/__init__.py`, of pytest
# 7.0, 7.4, 8.4, 9.0 and 9.2 together (bug 0775).
PYTEST_OWN = set("""assertion cacheprovider capture debugging doctest faulthandler fixtures freeze_support helpconfig junitxml legacypath logging
main mark monkeypatch nose pastebin pytester pytester_assertions python python_path pythonpath recwarn reports runner setuponly setupplan
skipping stepwise subtests terminal terminalprogress threadexception tmpdir unittest unraisableexception warnings""".split())
# What Python gives every module, whatever its source binds (`dir(types.ModuleType)` and what the import
# system sets; a package's `__path__` among it).
OF_EVERY_MODULE = set(dir(types.ModuleType)) | {
    "__name__", "__doc__", "__package__", "__loader__", "__spec__", "__path__", "__file__", "__cached__",
    "__builtins__", "__dict__", "__annotations__", "__annotate__"}
# What the import system may load a module's file by, beside the interpreter's extension suffixes.
SOURCES = (".pyi", ".pyc", ".py")
#: Why a root is one, as whoever asks the engine of what this evaluates says it of each, for an import that turns on two roots
#: names them with it: the cases' runner (`crates/eess-py-native/tests/rule_cases.rs`), and the random and the wide comparison.
ROOT_REASON = "the case's"
#: The page that says what undoes a root, and when that is wrong, which the finding of an import that turns on two roots names.
ROOTS_PAGE = "https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in"


# Runs in the interpreter being recorded: whether a source serves names by a module-level `__getattr__` (`null`), and else each
# module it takes all of.
SAYS = r"""
import ast, json, sys

try:
    tree = ast.parse(open(sys.stdin.read(), "rb").read())
except SyntaxError:
    # Nothing is read of it.
    sys.exit(print("null"))
nodes = list(ast.walk(tree))
serves = any(isinstance(node, ast.FunctionDef) and node.name == "__getattr__" for node in tree.body)
stars = [[node.level, node.module] for node in nodes if isinstance(node, ast.ImportFrom) and any(alias.name == "*" for alias in node.names)]
print(json.dumps(None if serves else stars))
"""
# What it said of each source, by its path.
SAID = {}


class Reading:
    """What importlib finds each import and each name asked of it as, under one order of the roots."""

    def __init__(self, found: dict, finds: dict, ask, zipped=None, ask_with=None):
        # `zipped`: which entry of the path is the first that is a file, a zip archive that `zipimporter` searches. `ask_with`: asks
        # with one folder more, after the roots.
        self.ask, self.zipped, self.ask_with, self.held_with = ask, zipped, ask_with, {}
        self.finds = self.unzipped(finds)
        self.rows = {file: {(row["line"], row["level"], row["import"], row["name"]): self.unzipped_row(row, finds) for row in rows}
                     for file, rows in found.items()}

    def unzipped(self, finds: dict) -> dict:
        """What each module is found as, as the engine reads it: a top-level module no folder before a zip archive on the path holds,
        and each module under it, is declined (`Decline::ZipPathEntry`, bug 0844), as one no finder finds, for `why_declined` to say."""
        return {name: self.unzipped_row(answer, finds) for name, answer in finds.items()}

    def unzipped_row(self, answer: dict, finds: dict) -> dict:
        module = answer.get("module")
        top = finds.get(module.partition(".")[0]) if module and self.zipped is not None else None
        if top is None or top["found"] in ("builtin", "frozen", "error"):
            return answer
        entry = top.get("entry")
        if top["found"] == "file" and not (entry and entry[0] == "path" and entry[1] >= self.zipped):
            return answer
        kept = {key: value for key, value in answer.items() if key not in ("path", "package", "entry", "index", "portions")}
        return {**kept, "found": "not-found", "origin": None, "submodule": None}

    def answer(self, row: dict, file: str) -> dict:
        """What an import of a file is found as; one a call makes, or one read by the name the file has by the
        interpreter's path, is asked of by its name."""
        if "call" in row or "located" in row:
            answer = self.find(row["module"])
            holds = row["name"] not in (None, "*") and (answer["found"] == "namespace" or answer["found"] == "file" and answer["package"])
            found = self.find(f"{row['module']}.{row['name']}") if holds else None
            return {**answer, "submodule": found if found and found["found"] in ("file", "namespace", "frozen") else None}
        return self.rows[file][row["line"], row["level"], row["module"], row["name"]]

    def find(self, name: str) -> dict:
        """What a module is found as; one no import statement can name (a keyword in it) is no module."""
        if name not in self.finds and not any(keyword.iskeyword(part) or not part.isidentifier() for part in name.split(".")):
            # One that only a file of no root brings up: asked now.
            asked = self.ask({name})
            self.finds |= {each: self.unzipped_row(answer, asked) for each, answer in asked.items()}
        return self.finds.get(name, {"module": name, "found": "not-found"})

    def known(self, name: str) -> dict:
        """What a module that the project's files name is found as."""
        return self.finds.get(name, {})

    def places_with(self, folder: str, name: str) -> list:
        """Where Python finds a module with one folder more, put after the roots, as a host puts one its caller names."""
        if (folder, name) not in self.held_with:
            answer = self.ask_with(folder, {name}).get(name, {"found": "not-found"})
            self.held_with[folder, name] = {"file": [answer.get("path")], "namespace": answer.get("portions")}.get(answer["found"], [])
        return self.held_with[folder, name]


class WiderReading(Reading):
    """The same, asked of modules that no file of the project names, which a package's own source does: each as it is met. Where
    Python's own sources are read, a module it holds frozen is its file there."""

    def __init__(self, reading: Reading, sources: frozenset):
        self.__dict__ |= vars(reading)
        self.finds, self.held_with, self.sources = dict(reading.finds), {}, sources

    def find(self, name: str) -> dict:
        found = super().find(name)
        file = next((path for path in (os.path.join(entry, *name.split(".")) + ".py" for entry in self.path) if os.path.isfile(path)), None)
        is_held = found["found"] == "frozen" and "stdlib" in self.sources and file
        return {**found, "found": "file", "path": file, "package": False} if is_held else found

    def known(self, name: str) -> dict:
        return self.find(name)

    def answer(self, row: dict, file: str) -> dict:
        # What a package's file imports was asked of nobody: by its name.
        return super().answer(row if file in self.rows else {**row, "located": True}, file)


class Project:
    """What the imports of a project name, by importlib's answers under each order of its roots, CPython's
    facts and the files the walk saw. A file is one file by whatever path it is reached: its real path."""

    def __init__(self, cwd: pathlib.Path, root: pathlib.Path, project: dict, kept: list, left_out: list, seen: dict, roots: list, resolved, named=()):
        readings, self.environment, self.stdlib, facts = resolved
        self.root, self.real, self.at = root, root.resolve(), project.get("root", ".")
        self.cwd, self.named_folders = cwd, set(named)
        self.roots, self.readings = roots, readings
        self.paths = [pathlib.Path(p) for p in self.environment["sys_path"]]
        self.facts_by_file = {os.path.realpath(path): read for path, read in facts.items()}
        self.kept, self.seen = {}, set(seen["ignored"]) | set(seen["others"])
        self.kept_files, self.path_uses = set(kept), {}
        # Each file by every name it would have under a folder over it: `a/b/c.py` by `c`, `b/c` and `a/b/c`.
        self.by_tail = {}
        for path in sorted(self.kept_files - {"__init__.py"}):
            parts = path.removesuffix(".py").removesuffix("/__init__").split("/")
            for n in range(1, len(parts) + 1):
                self.by_tail.setdefault("/".join(parts[-n:]), []).append(path)
        for path in kept:
            self.kept.setdefault(os.path.realpath(root / path), []).append(path)
        for folder in sorted({"/".join(path.split("/")[:n]) for path in kept for n in range(1, path.count("/") + 1)}):
            self.kept.setdefault(os.path.realpath(root / folder), []).append(folder)
        self.seen |= {"/".join(path.split("/")[:n]) for path in self.seen for n in range(1, path.count("/") + 1)}
        # The Python files the walk did not keep: what `ignore` leaves out, and what a folder holds, but for a venv's.
        self.not_kept = [path for path in seen["ignored"] if path.endswith(".py")]
        for left in left_out:
            at = root / left["path"]
            if at.is_dir() and not at.is_symlink() and not self.is_not_ours(left["path"]):
                for folder, inner, files in os.walk(at):
                    # What is installed there, or a version control's, is none of them, however deep.
                    inner[:] = sorted(each for each in inner if not is_somebody_elses(pathlib.Path(folder) / each))
                    self.not_kept += [(pathlib.Path(folder) / file).relative_to(root).as_posix() for file in sorted(files) if file.endswith(".py")]
        # Each link to a folder: where it lies, and the folder it leads to.
        self.links = []
        for left in left_out:
            at = root / left["path"]
            if at.is_symlink() and at.is_dir():
                self.links.append((self.real / left["path"], at.resolve()))
        self.placed, self.named, self.bearers, self.spellings, self.climbed = {}, {}, None, {}, {}
        # Whether each first name of an import is the project's, and the names the rule declares missing.
        self.tops, self.declared, self.met, self.settled, self.holding = {}, set(), set(), set(), set()
        # Whose sources are read: the project's, and for a class that others may extend, a package's and Python's own.
        self.sources, self.wider, self.read_too = frozenset({"project"}), {}, {}
        # Each name the project's code sets on what a reference gives, and on which modules.
        # Not where the names walk asks, whoever asks the walk: what sets a name on which module is what the walk says.
        self.walks = threading.local()

    def with_sources_of(self, *owners: str) -> "Project":
        """The project with the sources of others read for what a name of theirs is, and nothing that was answered without them."""
        if not owners:
            return self
        if owners not in self.wider:
            wider = self.wider[owners] = copy.copy(self)
            wider.sources = self.sources | set(owners)
            wider.readings = [WiderReading(reading, wider.sources) for reading in self.readings]
            for reading in wider.readings:
                reading.path = self.environment["sys_path"]
            wider.placed, wider.named, wider.bearers, wider.spellings, wider.climbed = {}, {}, None, {}, {}
            wider.tops, wider.met, wider.settled, wider.holding = {}, set(), set(), set()
            wider.walks = threading.local()
        return self.wider[owners]

    def read_more(self, path: str):
        """The facts of a source that is not the project's, by the Python that runs the rules; none for one it cannot read."""
        if path not in self.read_too:
            python = self.stdlib["python"]
            read = path.endswith(".py") and os.path.isfile(path) and json.loads(interpreter(python, READER, json.dumps([path])))[path] == "facts"
            self.read_too[path] = facts_of(python, load("facts").ORACLE, load("wide").DRIVER, [path])[path] if read else None
        return self.read_too[path]

    def is_not_ours(self, path: str) -> bool:
        """Whether a folder at a path from the project's root is somebody else's, or lies beside the way through one that the
        walk enters only toward a folder the rule names."""
        on_the_way = lambda at: any(name.startswith(at + "/") for name in self.named_folders)  # noqa: E731
        if path in self.named_folders or on_the_way(path):
            return False
        if is_somebody_elses(self.root / path):
            return True
        while "/" in path:
            path = path.rpartition("/")[0]
            if path in self.named_folders:
                return False
            if on_the_way(path) and is_somebody_elses(self.root / path):
                return True
        return False

    def names_in_the_tree(self) -> tuple:
        """Every name a file of the project's, read or not, could be imported by, with what bears it, and whether each folder
        could be read."""
        if self.bearers is not None:
            return self.bearers
        theirs = {}

        def skipped(folder: str) -> bool:
            path = pathlib.Path(folder).relative_to(self.root).as_posix()
            if path not in theirs:
                theirs[path] = path != "." and self.is_not_ours(path)
            return theirs[path]

        self.bearers = importable_stems(self.root, self.environment["extension_suffixes"], skipped)
        return self.bearers

    @staticmethod
    def inside(path: pathlib.Path, root: pathlib.Path):
        if not path.is_relative_to(root):
            return None
        rel = path.relative_to(root).as_posix()
        return "" if rel == "." else rel

    def from_cwd(self, path: str) -> str:
        return path if self.at in (".", "") else f"{self.at.rstrip('/')}/{path}"

    def holder(self, path: pathlib.Path, real: bool):
        """Whose a path is by the longest root or `sys.path` entry that holds it, a root's where both are as
        long; none where none does."""
        best = None
        for own, entries in ((True, self.roots), (False, self.paths)):
            for entry in entries:
                entry = pathlib.Path(os.path.realpath(entry)) if real else entry
                if path.is_relative_to(entry) and (best is None or len(entry.parts) > len(best[1].parts)):
                    best = (own, entry)
        if best is None:
            return None
        if best[0]:
            return "project"
        inside = path.relative_to(best[1]).parts
        return "stdlib" if inside and inside[0].split(".")[0] in self.environment["stdlib_module_names"] else "third-party"

    def in_a_venv(self, *paths) -> bool:
        return any((self.real / folder / "pyvenv.cfg").is_file() or (self.real / folder / "conda-meta").is_dir() for path in paths if path is not None
                   for n in range(1, path.count("/") + 1) for folder in ["/".join(path.split("/")[:n])])

    def linked(self, real: pathlib.Path) -> list:
        """Each path in the project a file has through the links to folders the walk saw, each link at most
        once on the way."""
        out, queue = [], [(real, frozenset())]
        while queue:
            at, used = queue.pop(0)
            for index, (link, leads) in enumerate(self.links):
                if index in used or not at.is_relative_to(leads):
                    continue
                through = link / at.relative_to(leads)
                if through not in out:
                    out.append(through)
                    queue.append((through, used | {index}))
        return out

    def module_names(self, path: pathlib.Path, folder: bool, real=False) -> set:
        """The names a path has under each root and each entry of the interpreter's path."""
        names = set()
        for entry in [*self.roots, *self.paths]:
            entry = pathlib.Path(os.path.realpath(entry)) if real else entry
            if not path.is_relative_to(entry):
                continue
            parts = list(path.relative_to(entry).parts)
            if not folder and parts:
                suffix = next((s for s in [*self.environment["extension_suffixes"], *SOURCES] if parts[-1].endswith(s)), None)
                if suffix is None:
                    continue
                parts[-1] = parts[-1].removesuffix(suffix)
                if parts[-1] == "__init__":
                    parts.pop()
            if parts and all(part.isidentifier() for part in parts):
                names.add(".".join(parts))
        return names

    def place(self, path: str, folder: bool) -> dict:
        """One found file, or one folder of a namespace package: its paths in the project, whose it is, the
        names it has, and what of it is not known."""
        if (path, folder) in self.placed:
            return self.placed[path, folder]
        written = pathlib.Path(os.path.normpath(path))
        real = pathlib.Path(os.path.realpath(path))
        at, is_at = self.inside(written, self.root), self.inside(real, self.real)
        kept = self.kept.get(str(real), [])
        first = [p for p in dict.fromkeys((at, is_at)) if p in kept]
        paths = first + sorted(set(kept) - set(first))
        owner = self.holder(real, True) or self.holder(written, False)
        unread = behind = None
        if paths:
            # The project's, but for a link of its own to a file that lies in what is installed.
            owner = "project" if is_at is not None or owner is None else owner
        elif is_at is not None and is_at in self.seen:
            paths, owner = [is_at], "project"
        elif is_at is not None and at == is_at:
            if owner == "project":
                paths = [is_at]
            elif not self.in_a_venv(is_at):
                unread = is_at
        elif is_at is not None or at is not None and self.holder(written, False) == "project":
            # Reached through a link: what the walk did not read, inside the project or outside it.
            if not (owner != "project" and self.in_a_venv(is_at, at)):
                behind, owner = at if at is not None else is_at, None
        elif at is not None and not self.in_a_venv(at):
            unread = at
        # An extension built beside its source hides it, and both are the module.
        source = beside(real, self.environment["extension_suffixes"])
        if source:
            paths = paths + [p for p in self.kept.get(str(source), []) if p not in paths]
            also = self.inside(source, self.real)
            paths += [also] if also in self.seen and also not in paths else []
        spelled = {written, *(self.root / p for p in paths)}
        spelled |= {self.root / is_at} if is_at is not None else set()
        spelled |= {self.root / through.relative_to(self.real) for through in self.linked(real)}
        names = self.module_names(real, folder, True).union(*(self.module_names(p, folder) for p in spelled))
        out = {"paths": paths, "unread": unread, "behind": behind, "owner": owner, "names": names, "file": str(real)}
        self.placed[path, folder] = out
        return out

    def module(self, answer: dict) -> dict:
        """A module importlib finds: the files it is, and every name they have."""
        at = [answer["path"]] if answer["found"] == "file" else answer.get("portions", [])
        places = [self.place(path, answer["found"] == "namespace") for path in at]
        return {"module": answer["module"], "places": places, "namespace": answer["found"] == "namespace",
                "package": answer["found"] == "file" and answer["package"], "names": {answer["module"]}.union(*(place["names"] for place in places)), "rivals": [], "replaced": None}

    def imported(self, answer: dict, reading: "Reading", file: str) -> dict:
        """A module an import names, and what may be found in its place: a file of the project that bears its
        name where it is found outside the project, and any other where a package over it sets its own path."""
        module = self.module(answer)
        if module["places"] and all(place["owner"] == "third-party" and not place["paths"] for place in module["places"]):
            module["rivals"] = [rival for rival in self.bearing(answer["module"], file, entries_of(answer))
                                if rival["file"] != os.path.realpath(file) and answer["module"] not in rival["names"]]
        # A package that extends its path by a namespace form has its own module found first, but a folder that is no package
        # gives way to another's that is.
        parent, folder = answer["module"].rpartition(".")[0], answer["found"] == "namespace"
        while parent and not module["replaced"]:
            over = reading.find(parent)
            folder = folder or over["found"] == "namespace"
            if folder and over["found"] == "file" and self.place(over["path"], False)["owner"] == "project" and self.path_use(over, reading.finds) == own_path.ADDS:
                module["replaced"] = parent
            parent = parent.rpartition(".")[0]
        return module

    def bearing(self, name: str, file: str, entries: list) -> list:
        """The project's files that would be the module `name`, imported in `file`, under a root nobody gave:
        a folder that is no package itself, or, where it is one, whose package of that first name holds `file` and
        is installed as a copy in one of `entries`, the folders the name was found under, with `file` in its place.
        Python 3 imports a package's own module by its full name, so `proj/celery.py` is not what `import celery`
        means in `proj/`. A folder with no `__init__` holds no code that an import of its name could mean."""
        out, tail, within = [], name.replace(".", "/"), self.inside(pathlib.Path(os.path.realpath(file)), self.real) or ""
        for path in self.by_tail.get(tail, ()):
            as_module = path.removesuffix(".py").removesuffix("/__init__")
            root = as_module[:len(as_module) - len(tail)].rstrip("/")
            at = within[len(root) + 1:] if root and within.startswith(root + "/") else within if not root else ""
            copied = at.startswith(name.partition(".")[0] + "/") and any((entry / at).is_file() for entry in entries)
            if copied or not (self.root / root / "__init__.py").is_file():
                out.append(self.place(str(self.root / path), False))
        return out

    def path_use(self, package: dict, finds: dict) -> str:
        """What a package does with its own `__path__` (`own_path.py`): whether its `__init__` holds one of the two namespace forms,
        holds none, or is not read. The source as written: nothing else it does with its path is followed (ADR-026)."""
        path = package["path"]
        if path not in self.path_uses:
            source = beside(pathlib.Path(path), self.environment["extension_suffixes"]) or path
            real = os.path.realpath(source)
            facts = self.facts_by_file.get(real)
            # A file of the project with no facts is one the interpreter asked refuses, or eess-py declines.
            unread = facts is None and real in self.kept
            self.path_uses[path] = own_path.Reading(None if unread else str(source), facts).use
        return self.path_uses[path]

    def why_declined(self, module: str, finds: dict):
        """Why a module importlib's finders do not find is not known to be missing (ADR-026 clause 3)."""
        if module.partition(".")[0] == "__main__":
            return "`__main__` is whichever script runs; import the module by its name, not as `__main__`"
        parent = module.rpartition(".")[0]
        while parent:
            package = finds.get(parent)
            # Any package over it: what lies between them may be another's too.
            use = self.path_use(package, finds) if package and package["found"] == "file" and package["package"] else own_path.READS
            if use == own_path.ADDS:
                return (f"no folder holds `{module}`, and the package `{parent}` extends its own `__path__`; make the package a "
                        "namespace package (no `__init__.py`), and name the folder the module is imported from in project({ scriptDirs })")
            if use == own_path.NOT_READ:
                return (f"no folder holds `{module}`, and the `__init__` of the package `{parent}` is not read, so whether it extends its own "
                        "`__path__` is not known; correct the package's `__init__`, or save it as UTF-8, so that it is read")
            parent = parent.rpartition(".")[0]
        # A top-level module no folder before a file on the path holds, which `zipimporter` would search (bug 0844).
        zipped = self.readings[0].zipped
        if zipped is not None and not self.found(module.partition(".")[0]):
            entry = os.path.normpath(self.cwd / self.environment["sys_path"][zipped])
            return f"`{entry}` on the path is a file, whose modules eess-py does not read; unpack the archive onto a folder of the path, or leave it off the path"
        finders, lines = self.environment["meta_path_finders"], self.environment["pth_import_lines"]
        # What provides it first: most often it is not installed, and what is there serves something else (bug 0940).
        if finders:
            return (f"no folder holds `{module}`, and the environment's own import finder (`{', '.join(finders)}`) may; {INSTALL_OR_CORRECT[0]}, or, "
                    "where the finder serves it, install the project as a plain package or name the folder the finder serves in project({ scriptDirs })")
        if lines:
            return (f"no folder holds `{module}`, and what a `.pth` line runs (`{'; '.join(lines)}`) may; {INSTALL_OR_CORRECT[0]}, or, "
                    "where that line serves it, name the folder it serves in project({ scriptDirs })")
        return None

    def nowhere(self, names: list, finds: dict, absolute: bool) -> dict:
        """A module no folder holds: the names it would have, and why it is not known."""
        declined = self.why_declined(names[0], finds)
        return {"unplaced": names, "missing": absolute and not declined,
                "why": declined or f"{self.held_by_nothing(names[0])}; {or_its_folder(INSTALL_OR_CORRECT, None)}",
                "where_borne": None if declined else INSTALL_OR_CORRECT}

    @staticmethod
    def held_by_nothing(name: str) -> str:
        return f"`{name}` is neither a module of the project nor installed in this environment"

    def lacks(self, found: dict, name: str, finds: dict) -> dict:
        """What `from m import name` takes of a module that is found and has no such name: nothing. Of one that is no package
        Python asks no finder for a module of it."""
        full = f"{found['module']}.{name}"
        declined = self.why_declined(full, finds)
        if declined and (found["found"] == "namespace" or found["package"]):
            return self.nowhere([full], finds, True)
        paths = sorted(self.from_cwd(place["paths"][0]) for place in self.module(found)["places"] if place["paths"])
        spread = found["found"] == "namespace"
        if not paths and not spread:
            # A root beside the project's folder holds it: no path of the project's.
            at = pathlib.Path(os.path.normpath(found["path"]))
            paths = [at.relative_to(self.cwd).as_posix() if at.is_relative_to(self.cwd) else str(at)]
        is_ = " and ".join(f"`{path}`" for path in paths) or "found"
        read, define = f"which binds no `{name}` that can be read", "or import it from the module that defines it"
        lacks, to_do = ((f"with no module `{name}` in it", or_its_folder(GENERATE_OR_CORRECT, None)) if spread else
                        (f"{read} and holds no module of that name", f"correct the name, generate or install the module, {define}") if found["package"] else
                        (read, f"correct the name, {define}"))
        return {"unplaced": [full], "missing": not declined, "why": f"`{found['module']}` is {is_}, {lacks}; {to_do}",
                "where_borne": GENERATE_OR_CORRECT if spread else None}

    def source_of(self, package: dict):
        """The facts of a package's or module's source; none for one that is not the project's, whose source no
        rule reads, or that has none."""
        place = self.place(package["path"], False)
        ours = place["owner"] == "project" or place["paths"]
        source = beside(pathlib.Path(place["file"]), self.environment["extension_suffixes"])
        path = str(source) if source else place["file"]
        return self.facts_by_file.get(path) if ours else self.read_more(path) if place["owner"] in self.sources else None

    def source_is_unread(self, module: dict) -> bool:
        """Whether a module that is found is a source of the project's own that nobody could read (it does not parse, or is not
        UTF-8). What has no source is passed over, as a library's is."""
        place = self.place(module["path"], False)
        source = beside(pathlib.Path(place["file"]), self.environment["extension_suffixes"])
        path = str(source) if source else place["file"]
        return self.place(path, False)["owner"] == "project" and path.endswith(".py") and self.facts_by_file.get(path) is None

    def source_path(self, module: dict) -> str:
        """The file a module's source is read from: the one beside it for an extension."""
        path = pathlib.Path(self.place(module["path"], False)["file"])
        return str(beside(path, self.environment["extension_suffixes"]) or path)

    def sets_own_package(self, read: dict, found_as) -> bool:
        """Whether a module sets its own `__package__`, from which Python reads its relative imports: by its own statements, or by a `*`
        import of a module whose `__all__`, as it is written, lists the name, which the `*` then takes as any other name (bug 0962).
        `found_as`: what an import of the module is found as."""
        if writes_own_package(read["scopes"]):
            return True
        for star in read["imports"]:
            answer = found_as(star) if star["name"] == "*" else None
            given = self.source_of(answer) if answer and answer["found"] == "file" else None
            if given and any("__package__" in (change["names"] or []) for change in given["all"]):
                return True
        return False

    def written_in(self, package: dict, row: dict, reading: "Reading") -> dict:
        """What an import written in a module is found as, the module the one it was itself found as."""
        module, *submodule = inside_names(package["module"], package["path"], row) or [None]
        if module is None:
            return {"module": None, "found": "not-found", "submodule": None}
        answer = reading.find(module)
        held = answer["found"] == "namespace" or answer["found"] == "file" and answer["package"]
        found = reading.find(submodule[0]) if submodule and held else None
        return {**answer, "submodule": found if found and found["found"] in ("file", "namespace", "frozen") else None}

    def bound(self, package: dict, name: str, reading: "Reading", running: tuple, seen=(), taking: bool = False) -> str:
        """Whether a package's own `__init__` binds a name, by CPython's symbol table of it: yes, no, `itself`
        where all that binds it is an import of the submodule of that name, or unknown: a `*` import that is
        not read, or a module's `__getattr__`, may give any. `running`: the file that runs the import asked of
        and its line, above which alone that file has bound anything."""
        if name in OF_EVERY_MODULE:
            return YES
        read = self.source_of(package)
        if read is None:
            return UNKNOWN
        seen = seen or (package["path"],)
        before = running[1] if os.path.realpath(package["path"]) == running[0] else None
        submodule = f"{package['module']}.{name}"
        top, inner = read["scopes"], list(read["scopes"]["children"])
        above = lambda rows: [row for row in rows if before is None or row["line"] < before]  # noqa: E731
        is_bound = before is None and any(s["name"] == name and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"])
        others = any(d["qualname"] == name for d in above(read["defs"])) or any(a["name"] == name for a in above(read["type_aliases"]))
        own = [v for v in above(read["variables"]) if v["qualname"] == name]
        others = others or any(v["has_value"] for v in own)
        elsewhere = before is None and set_elsewhere(top, name)
        others = others or elsewhere
        itself = annotated = may = False
        sets_package = self.sets_own_package(read, lambda star: self.written_in(package, star, reading))
        for row in above(read["imports"]):
            if row["function"] or row["name"] == "*" or (row["asname"] or row["name"] or row["module"].partition(".")[0]) != name:
                continue
            if sets_package and row["level"]:
                # A module that sets its own `__package__` has Python read its relative imports from that (bug 0843).
                may = True
                continue
            answer = self.written_in(package, row, reading)
            named = answer["submodule"] if row["name"] else answer if row["asname"] else None
            if self.takes_a_declined(row, answer, reading) == submodule:
                # Its own module of the name, which no folder holds and its path may: bound or raising, as the module is there or not.
                itself = True
            elif named and named["module"] == submodule and not (taking and named["found"] == "not-found"):
                itself = True
            elif row["name"] == name and answer["module"] == package["module"]:
                # `from . import x`, where there is no `x`: it binds nothing.
                annotated = True
            elif answer["found"] == "not-found" and (answer["module"] is None or not self.why_declined(answer["module"], reading.finds)):
                # An import of what no finder finds raises as well, and binds nothing (bug 0791): so does one past the top-level package,
                # which names no module.
                annotated = True
            elif answer["found"] == "not-found":
                # One of what a finder may or may not find binds the name, or raises: which is not known.
                may = True
            else:
                # What `from m import x` takes of a found `m` (bug 0842).
                # Asked only for what an import takes (`taking`), as the engine's `binds_taken`: the names walk does not ask it.
                taken = self.what_from_takes(answer, row["name"], reading.finds) if taking and row["kind"] == "from" and row["name"] else YES
                annotated, may, others = annotated or taken == NO, may or taken == UNKNOWN, others or taken == YES
        # An annotation alone (`x: int`) binds nothing.
        annotated = annotated or bool(own) and not others and not itself
        if others or is_bound and not itself and not annotated and not may:
            return YES
        if may:
            return UNKNOWN
        stars = [row for row in above(read["imports"]) if row["name"] == "*" and not row["function"]]
        for row in stars:
            answer = self.written_in(package, row, reading)
            if answer["found"] == "file" and answer["path"] not in seen:
                held = self.star_binds(answer, name, reading, running, (*seen, answer["path"]), taking)
                if held != NO:
                    return held
            elif answer["found"] == "namespace" and self.loaded(answer, name, reading) == UNKNOWN:
                return UNKNOWN
            elif answer["found"] not in ("file", "namespace"):
                return UNKNOWN
        if itself:
            return "itself"
        # It serves what runs in the module itself only once it is defined.
        if any(row["qualname"] == "__getattr__" for row in above([*read["defs"], *read["variables"]])) if before is not None else \
                any(s["name"] == "__getattr__" and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"]):
            return "listed" if any(name in (change["names"] or []) for change in read["all"]) else "served"
        return NO

    def what_from_takes(self, answer: dict, name: str, finds: dict) -> str:
        """What `from m import x` takes, `answer` what it found `m` as: bound where `m`'s module `x` is found, or `m` binds `x` by
        its own statements, or `m`'s source is not read; not known where `m.x` is declined, and where a found `m` lacks it: any
        module that imports `m` holds `m`'s object and may set the name on it, so no reading of `m` makes a lack certain (bug 0842);
        and of the standard library's by its name, nothing where Python does not put it there itself and its package's folder is
        read, else not known. It looks one step: what `m` binds by its own imports is not followed further."""
        sub = answer.get("submodule")
        if sub and sub["found"] in ("file", "namespace", "frozen"):
            return YES
        # A package's module of the name that no finder finds, where the package or one over it sets its own path, may be found.
        sets = answer["found"] == "file" and answer["package"] and (
            self.path_use(answer, finds) != own_path.READS or self.path_declines(answer["module"], finds))
        if sub and sub["found"] == "declined" or sets:
            return UNKNOWN
        if answer["found"] == "file":
            read = self.source_of(answer)
            if read is None:
                return YES
            top = read["scopes"]
            own = any(s["name"] == name and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"])
            return YES if name in OF_EVERY_MODULE or own or set_elsewhere(top, name) else UNKNOWN
        if answer["found"] == "namespace":
            return UNKNOWN
        module = answer["module"] or ""
        if answer["found"] == "stdlib" and "." in module and self.stdlib.get(module) != "provided":
            return NO if self.found(module.rpartition(".")[0]) else UNKNOWN
        return YES

    def path_declines(self, module: str, finds: dict) -> bool:
        """Whether a package over `module` extends its own `__path__`, or is not read, so that another file may be found as it."""
        parent = module.rpartition(".")[0]
        while parent:
            package = finds.get(parent)
            if package and package["found"] == "file" and package["package"] and self.path_use(package, finds) != own_path.READS:
                return True
            parent = parent.rpartition(".")[0]
        return False

    def bound_taken(self, package: dict, name: str, reading: "Reading", running: tuple) -> str:
        """What `from package import name` takes of what the package binds by `name`: what `bound` says, but not known where the
        module binds it by its own statements only on some ways through it, under a condition or taken away again, so that the
        import takes it or raises (bug 0840), or, of the module running the import, only on some ways to it (bug 0851). What a `*`
        import gives, and what a function's `global` or a `:=` binds, is read as `bound` reads it."""
        held = self.bound(package, name, reading, running, taking=True)
        read = self.source_of(package)
        if held == YES and read is not None and self.on_some_ways(package, read, name, reading, running):
            return UNKNOWN
        return held

    def on_some_ways(self, module: dict, read: dict, name: str, reading: "Reading", running: tuple) -> bool:
        """Whether a module binds a name by its own statements only on some ways through it (bug 0840), or, where it runs the import
        asked of, only on some ways to that import's line (bug 0851). An import of the name from the module itself gives what is
        bound by then or raises: it binds nothing more, and where nothing else of its own does, what gives the name is another's."""
        line = running[1] if os.path.realpath(module["path"]) == running[0] else None
        if line is not None and name in OF_EVERY_MODULE:
            return False
        itself = self.from_itself(module, read, name, reading)
        itself |= {each for _, _, taken in itself if taken != name for each in self.from_itself(module, read, taken, reading)}
        if line is not None or itself:
            rows = [row for row in read["imports"] if not row["function"] and row["name"] != "*"
                    and (row["asname"] or row["name"] or row["module"].partition(".")[0]) == name]
            others = [row for row in rows if (row["line"], name, name) not in itself]
            others += [d for d in read["defs"] if d["qualname"] == name] + [a for a in read["type_aliases"] if a["name"] == name]
            others += [v for v in read["variables"] if v["qualname"] == name and v["has_value"]]
            if not any(line is None or each["line"] < line for each in others):
                # A `*` import gives it, and a statement may take it away again.
                return not binds_on_every_way(self.source_path(module), name, line, frozenset(itself), True)
        if line is None and set_elsewhere(read["scopes"], name):
            return False
        own = any(s["name"] == name and {"assigned", "imported"} & set(s["flags"]) for s in read["scopes"]["symbols"])
        return own and not binds_on_every_way(self.source_path(module), name, line, frozenset(itself))

    def takes_a_declined(self, row: dict, answer: dict, reading: "Reading") -> str | None:
        """The module `from m import x` or `import m.x as x` takes where no folder holds it, and `m`, which is found, or a package over
        it sets, or may set, its own path, so that it may be there (bug 0854); `answer`: what `m`, or `m.x`, is found as."""
        module = answer["module"] and (f"{answer['module']}.{row['name']}" if row["name"] else answer["module"])
        is_open = answer["found"] == "file" and answer["package"] and not answer["submodule"] if row["name"] else answer["found"] == "not-found"
        return module if module and is_open and self.path_declines(module, reading.finds) else None

    def from_itself(self, module: dict, read: dict, name: str, reading: "Reading") -> set:
        """The imports by which a module binds a name to what it takes from itself: each its line, the name, and the one it takes.
        One of a submodule of its own is none."""
        found = set()
        for row in read["imports"]:
            if row["kind"] != "from" or row["function"] or row["name"] == "*" or (row["asname"] or row["name"]) != name:
                continue
            answer = self.written_in(module, row, reading)
            its = answer["found"] == "file" and not answer["submodule"] and os.path.realpath(answer["path"]) == os.path.realpath(module["path"])
            if its and not self.takes_a_declined(row, answer, reading):
                found.add((row["line"], name, row["name"]))
        return found

    def star_binds(self, module: dict, name: str, reading: "Reading", running: tuple, seen, taking: bool = False) -> str:
        """Whether `from module import *` binds a name."""
        held = self.bound(module, name, reading, running, seen, taking)
        held = SERVED.get(held, held)
        read = self.source_of(module)
        if read is None:
            return UNKNOWN
        if binds_all_unread(read):
            return UNKNOWN
        # What a `*` import takes of a module that binds the name by its own statements only on some ways, as `bound_taken` reads
        # the module asked (bug 0840): where `__all__` lists it as well, the `*` raises where it is not bound.

        def unsure() -> bool:
            return taking and self.on_some_ways(module, read, name, reading, running)

        if read["all"]:
            if any(name in (change["names"] or []) for change in read["all"]):
                return UNKNOWN if unsure() else YES
            return UNKNOWN if any(change["names"] is None for change in read["all"]) else NO
        if name.startswith("_"):
            return NO
        if held == YES and unsure():
            return UNKNOWN
        if held == "itself":
            # Its import of its own module of the name binds it where that is there, and raises where it is not: not known of one no
            # folder holds and its path may (bug 0854). The names walk asks what the name means where the import has run.
            return YES if not taking or reading.find(f"{module['module']}.{name}")["found"] != "not-found" else UNKNOWN
        return self.loaded(module, name, reading) if held == NO else held

    def loaded(self, package: dict, name: str, reading: "Reading") -> str:
        """Whether a package's scope holds a module of it of this name: Python binds each there once anything
        loads it, so it is not known of one there is."""
        folders = package["portions"] if package["found"] == "namespace" else [os.path.dirname(package["path"])] if package["package"] else []
        if name not in child_names(folders, self.environment["extension_suffixes"]):
            return NO
        return UNKNOWN if reading.find(f"{package['module']}.{name}")["found"] in ("file", "namespace") else NO

    def children(self, package: dict) -> list:
        """Every module a package's folders hold, by importlib's answer for each."""
        return child_names([os.path.dirname(package["path"])], self.environment["extension_suffixes"])

    def starred(self, package: dict, reading: Reading) -> tuple:
        """The names `from package import *` may import a submodule by, and whether any other of its
        submodules may be one: by its `__all__`, or, where it has none, by the submodules its `__init__`
        imports, and what else a module of the project it imports may load."""
        read = self.source_of(package)
        if read is None:
            return [], True
        if binds_all_unread(read):
            return [], True
        if read["all"]:
            names = [name for change in read["all"] for name in change["names"] or []]
            return list(dict.fromkeys(names)), any(change["names"] is None for change in read["all"])
        names, more = [], False
        for row in read["imports"]:
            if row["function"] or row["type_checking"]:
                continue
            if row["level"] and self.sets_own_package(read, lambda star: self.written_in(package, star, reading)):
                # Read from the package the `__init__` sets for itself: any module of it may be imported (bug 0843).
                more = True
                continue
            answer = self.written_in(package, row, reading)
            for each in (answer, answer["submodule"]):
                under = each and each["module"] and each["found"] in ("file", "namespace") and each["module"].startswith(package["module"] + ".")
                if under:
                    names.append(each["module"][len(package["module"]) + 1:].partition(".")[0])
                # A module of the project that it runs may load any other.
                if each and each["found"] in ("file", "namespace") and each["module"] != package["module"]:
                    more = more or any(place["owner"] in ("project", None) for place in self.module(each)["places"])
        return [name for name in dict.fromkeys(names) if not name.startswith("_")], more

    def things(self, row: dict, reading: Reading, file: str) -> dict:
        """What an import names under one order of the roots: its module, what else it names, whether that is all it
        names (`alone`), and each package it runs on its way (`runs`)."""
        return {**self.named_things(row, reading, file), "runs": self.run_on_the_way(row, reading, file)}

    def run_on_the_way(self, row: dict, reading: Reading, file: str) -> list:
        """The packages over what an import names, itself among them: Python runs the `__init__` of each before it goes on,
        but of one that is the importing module or over it, which is running already. Of a module that is not found, what is
        over it is run too where it is no package, and then Python says so."""
        answer = reading.answer(row, file)
        module, (own, _) = answer["module"], module_name(pathlib.Path(file), self.roots)
        missing = answer["found"] == "not-found"
        if module is None or module.partition(".")[0] == "__main__":
            return []
        own = own or self.by_the_path(file)[0]
        over = [".".join(module.split(".")[:n]) for n in range(1, module.count(".") + 2)]
        found = [reading.find(name) for name in over if not f"{own or ''}.".startswith(name + ".")]
        return [self.imported(answer, reading, file) for answer in found if answer["found"] == "file" and (answer["package"] or missing)]

    def named_things(self, row: dict, reading: Reading, file: str) -> dict:
        own = self.facts_by_file.get(os.path.realpath(file))
        if row["level"] and own is not None and self.sets_own_package(own, lambda star: reading.answer(star, file)):
            return {"module": {"unplaced": [], "missing": False,
                               "why": "this module sets its own `__package__`, from which Python reads its relative imports; import by the module's full name"},
                    "others": [], "alone": False}
        answer = reading.answer(row, file)
        module, finds = answer["module"], reading.finds
        name = row["name"] if row["kind"] == "from" else None
        if module is None:
            return {"module": {"unplaced": [], "missing": False,
                               "why": "it goes past the top-level package, or its file is no module of a root; write the module's full name"},
                    "others": [], "alone": False}
        if answer["found"] == "not-found" or module.partition(".")[0] == "__main__":
            names = [module] + ([f"{module}.{name}"] if name and name != "*" else [])
            return {"module": self.nowhere(names, finds, not row["level"]), "others": [], "alone": False}
        top = finds.get(module.partition(".")[0])
        if not row["level"] and top and top["found"] == "namespace" and not any(map(self.holds_python, top["portions"])):
            # Python imports such a folder as a package, and what the code means by the name is elsewhere.
            folder = pathlib.Path(top["portions"][0])
            shown = folder.relative_to(self.cwd).as_posix() if folder.is_relative_to(self.cwd) else str(folder)
            return {"module": {"unplaced": [module], "missing": False, "empty": True,
                               "why": f"`{top['module']}` is only the folder `{shown}`, which holds no Python, so a package of that name is not "
                                      "installed; install it where the rules run, or leave the folder out of the roots"},
                    "others": [], "alone": False}
        out = {"module": self.imported(answer, reading, file), "others": [], "alone": False}
        package = answer["found"] == "file" and answer["package"]
        provided = self.put_there(module, name) if name and out["module"]["places"] == [] or name and self.owner_is_stdlib(answer) else []
        if provided:
            modules = [{"module": each, "places": [], "namespace": False, "package": False, "names": {each}, "rivals": [], "replaced": None} for each in provided]
            out["others"] = modules if name != "*" else [
                {"may": modules, "why": f"a `*` import of `{module}` takes the modules it holds; import each by name"}]
        elif name == "*":
            if package:
                names, any_other = self.starred(answer, reading)
                for each in names:
                    out["others"] += self.named_from(answer, each, reading.find(f"{module}.{each}"), reading, row, file)
                if any_other:
                    read = self.source_of(answer)
                    private = read is None or read["all"]
                    out["others"].append({"may": [self.imported(found, reading, file) for child in self.children(answer)
                                                  if child not in names and (private or not child.startswith("_"))
                                                  for found in [reading.find(f"{module}.{child}")] if found["found"] in ("file", "namespace")],
                                          "why": f"which modules of `{module}` a `*` import takes is not read from its `__init__`; import each by name"})
        elif name and (package or answer["found"] == "namespace"):
            out["others"] = self.named_from(answer, name, answer["submodule"], reading, row, file)
            out["alone"] = out["others"][0].get("takes") == "submodule" if out["others"] else False
        elif name and answer["found"] == "file":
            # A module that is no package holds no other, so a name it does not bind is nothing's.
            running = (None if row["function"] else os.path.realpath(file), row["line"])
            said, full = self.bound_taken(answer, name, reading, running), f"{module}.{name}"
            held = SERVED.get(said, said)
            rivals = self.bearing(full, file, entries_of(answer))
            # Of a module whose source is read, not known whether the import takes a binding or raises: not bound, it would be a cause,
            # so this is one, whether another file bears the name or not (bug 0841). What only a `__getattr__` may give, and what a
            # module whose source is not read binds, are what another file bears.
            read_unknown = said == UNKNOWN and self.source_of(answer) is not None
            if held == NO:
                out["others"] = [self.lacks(answer, name, finds)]
            elif held == UNKNOWN and (rivals or read_unknown):
                out["others"] = [{"perhaps": full, "owner": self.owner(answer), "spans": False, "in": (file, entries_of(answer)),
                                  "why": f"no folder holds `{full}`, and whether `{module}` binds `{name}` is not read; import it from the module "
                                         "that defines it"}]
        return out

    def owner_is_stdlib(self, answer: dict) -> bool:
        return answer["found"] == "file" and self.place(answer["path"], False)["owner"] == "stdlib"

    def put_there(self, module: str, name: str) -> list:
        """The modules Python itself puts under a module of its own standard library, as it was asked: the one
        of a name, or all of them for `*`."""
        there = [each for each, how in self.stdlib.items() if how == "provided" and each.rpartition(".")[0] == module]
        return sorted(each for each in there if name in ("*", each.rpartition(".")[2]))

    def holds_python(self, folder: str) -> bool:
        """Whether a module is loaded from some file under a folder, links followed."""
        suffixes = (*self.environment["extension_suffixes"], ".py", ".pyc")
        return any(file.endswith(suffixes) for at, _, files in os.walk(folder, followlinks=True) for file in files
                   if "__pycache__" not in pathlib.Path(at).relative_to(folder).parts)

    def only_folders(self, answer: dict) -> bool:
        """Whether a name is found as nothing but folders with no Python in them, which are no module."""
        return answer["found"] == "namespace" and not any(map(self.holds_python, answer["portions"]))

    def named_from(self, package: dict, name: str, submodule, reading: Reading, row: dict, file: str) -> list:
        """What `from package import name` names beside the package; and, of a module of the package, which of the two
        it `takes`: the `submodule`, where the package binds nothing else by that name; the same, `served`, where only its
        `__getattr__` may give another; what the package `bound`,
        where that runs whenever it does; or `either`."""
        full, finds = f"{package['module']}.{name}", reading.finds
        # What a module imports from itself is there only where it bound it before, but in a function's body.
        running = (None if row["function"] else os.path.realpath(file), row["line"])
        placed = bool(submodule) and submodule["found"] not in ("not-found", "stdlib")
        held = NO if package["found"] == "namespace" else self.bound_taken(package, name, reading, running)
        if placed:
            takes = ("submodule" if held in (NO, "itself") else "served" if held in SERVED else
                     "bound" if held == YES and always_binds(package["path"], name, package["module"]) and not
                     # Python gives a package the name of each module of it that is loaded, and what is in one is loaded with it.
                     any(own.startswith(full + ".") for own in self.module_names_of(file)) else "either")
            return [{**self.imported(submodule, reading, file), "takes": takes}]
        if package["found"] == "namespace":
            return [self.lacks(package, name, finds)]
        held = SERVED.get(held, held)
        if self.path_use(package, finds) != own_path.READS:
            return [] if held == YES and always_binds(package["path"], name, package["module"]) else [
                {"perhaps": full, "owner": self.owner(package), "why": self.why_declined(full, finds), "in": (file, entries_of(package)),
                 "spans": self.owner(package) != "stdlib", "sets": True}]
        if held in (NO, "itself"):
            return [self.lacks(package, name, finds)]
        if held == UNKNOWN:
            return [{"perhaps": full, "owner": self.owner(package), "spans": False, "in": (file, entries_of(package)),
                     "why": f"no folder holds `{full}`, and whether `{package['module']}` binds `{name}` is not read; import it from the module that defines it"}]
        return []

    def owner(self, package: dict):
        return self.place(package["path"], False)["owner"]

    # The targets.

    def found(self, name: str) -> list:
        """Every module a rule's name is found as, whichever root comes first."""
        answers = [reading.find(name) for reading in self.readings]
        return [a for a in answers if a["found"] not in ("not-found", "stdlib") and name.partition(".")[0] != "__main__"]

    def asked(self, texts: tuple) -> tuple:
        """The names the modules of a `modulesNamed` have, and those what lies under one starts with: a
        package's folder's, which a link to its `__init__` alone is not."""
        if texts not in self.named:
            modules, under = set(texts), set(texts)
            for answer in (answer for name in texts for answer in self.found(name)):
                modules |= self.module(answer)["names"]
                folders = [os.path.dirname(answer["path"])] if answer["found"] == "file" and answer["package"] else answer.get("portions", [])
                under = under.union(*(self.place(folder, True)["names"] for folder in folders))
            self.named[texts] = modules, tuple(name + "." for name in under)
        return self.named[texts]

    def answer(self, kind: str, texts: list, module: dict, place) -> str:
        """Whether a target names one file of a module (none for one no file holds: the interpreter's)."""
        if kind == "modulesNamed":
            if any(self.under(name, texts) for name in module["names"]):
                return YES
            return UNKNOWN if place and place["behind"] else NO
        if kind == "files":
            if place is None:
                return NO
            if any(matches(glob, path) for glob in texts for path in place["paths"]):
                return YES
            return UNKNOWN if place["behind"] or place["unread"] and any(matches(glob, place["unread"]) for glob in texts) else NO
        if place is None:
            return YES if kind == "stdlib" else NO
        return UNKNOWN if place["owner"] is None else YES if place["owner"] == OWNERS[kind] else NO

    def forbids(self, kind: str, texts: list, thing: dict, missing: set) -> str:
        """`notImport`'s question: whether a target names any of what a thing is."""
        if "may" in thing:
            return UNKNOWN if any(self.forbids(kind, texts, each, missing) != NO for each in thing["may"]) else NO
        if "perhaps" in thing:
            if kind == "modulesNamed":
                return UNKNOWN if self.under(thing["perhaps"], texts) else NO
            if kind == "files":
                return UNKNOWN if thing["owner"] in ("project", None) or self.rivalled(kind, texts, self.bearing(thing["perhaps"], *thing["in"])) else NO
            # Whose it is, the module it is imported from says, which is asked beside it, but where that one
            # spans folders of others.
            return UNKNOWN if thing["spans"] else NO
        if "unplaced" in thing:
            declared = self.settled_by(thing, missing)
            if kind != "modulesNamed":
                # Declared missing, it is none of the standard library's, which is known by name, and it is somebody else's: the
                # direction that finds. Whether a file of the project is it stays not known (spike 1048, D3).
                return UNKNOWN if kind == "files" or not declared else YES if kind == "thirdParty" else NO
            names = thing["unplaced"]
            if names and self.under(names[0], texts):
                return YES
            if declared:
                # It is what its names say, `m.x` of `from m import x` too (D2).
                return YES if any(self.under(name, texts) for name in names) else NO
            if any(self.under(name, texts) for name in names) or not thing["missing"]:
                return UNKNOWN
            return NO if self.settles(texts, names[0].partition(".")[0], missing) else UNKNOWN
        answers = {self.answer(kind, texts, thing, place) for place in thing["places"] or [None]}
        if kind in OWNERS:
            named = answers.pop() if len(answers) == 1 else UNKNOWN
        else:
            named = YES if YES in answers else UNKNOWN if UNKNOWN in answers else NO
        if named == NO and (self.rivalled(kind, texts, thing["rivals"]) or thing["replaced"]):
            return UNKNOWN
        return named

    def matched(self, kind: str, texts: list, thing: dict, missing: set) -> str:
        """The target that a thing is of, as a finding says it: of more than three names, the first that names it."""
        if len(texts) <= 3:
            return target_said(kind, texts)
        one = next((text for text in texts if self.forbids(kind, [text], thing, missing) == YES), None)
        return f"{target_said(kind, [one])}, one of {len(texts)}" if one else target_said(kind, texts)

    def rivalled(self, kind: str, texts: list, rivals: list) -> bool:
        """Whether a target names a file of the project that bears a module's name."""
        if kind == "files":
            return any(matches(glob, path) for rival in rivals for glob in texts for path in rival["paths"])
        return kind == "modulesNamed" and any(self.under(name, texts) for rival in rivals for name in rival["names"])

    def allows(self, targets: list, thing: dict, optional: bool) -> str:
        """`onlyImport`'s question: whether some target names each file a thing is."""
        if "may" in thing:
            return YES if all(self.allows(targets, each, optional) == YES for each in thing["may"]) else UNKNOWN
        if "perhaps" in thing:
            answers = [UNKNOWN if kind in OWNERS and thing["spans"] else YES if kind == "modulesNamed" and self.under(thing["perhaps"], texts) or kind in OWNERS and thing["owner"] == OWNERS[kind]
                       else UNKNOWN if thing["owner"] is None and kind != "modulesNamed" or thing["owner"] == "project" and kind == "files" else NO
                       for kind, texts in targets]
        elif "unplaced" in thing and self.settled_by(thing, self.declared):
            # Declared missing, it is what its name says: allowed where the rule allows the name, and none of the project's files
            # nor of the standard library. Whether it is third-party stays not known: that would pass on elimination.
            names = thing["unplaced"]
            answers = [YES if kind == "modulesNamed" and self.under(names[0], texts) else
                       UNKNOWN if kind == "thirdParty" or kind == "modulesNamed" and any(self.under(n, texts) for n in names) else NO
                       for kind, texts in targets]
        elif "unplaced" in thing:
            if not optional:
                return UNKNOWN
            names = thing["unplaced"]
            answers = []
            for kind, texts in targets:
                if kind == "modulesNamed" and names:
                    answers.append(YES if self.under(names[0], texts) else UNKNOWN if any(self.under(n, texts) for n in names) else NO)
                else:
                    answers.append(NO if kind == "stdlib" and names else UNKNOWN)
        else:
            each = [[self.answer(kind, texts, thing, place) for kind, texts in targets] for place in thing["places"] or [None]]
            whole = [YES if YES in a else UNKNOWN if UNKNOWN in a else NO for a in each]
            if NO in whole or UNKNOWN in whole:
                return NO if NO in whole else UNKNOWN
            return UNKNOWN if thing["replaced"] or not self.allowed_too(targets, thing["rivals"]) else YES
        if YES in answers and "perhaps" in thing:
            return YES if self.allowed_too(targets, self.bearing(thing["perhaps"], *thing["in"])) else UNKNOWN
        return YES if YES in answers else UNKNOWN if UNKNOWN in answers else NO

    def allowed_too(self, targets: list, rivals: list) -> bool:
        """Whether some target names each file of the project that bears a module's name."""
        return all(any(OWNERS.get(kind) == "project" or self.rivalled(kind, texts, [rival]) for kind, texts in targets) for rival in rivals)

    def under(self, name: str, texts: list) -> bool:
        modules, under = self.asked(tuple(texts))
        return name in modules or name.startswith(under)

    def declarable(self, name: str) -> tuple:
        """Whether a declaration that a name is missing may settle an import of it (spike 1048, D1 and its contradiction check):
        `borne`, with the path and the folder, where something in the project's folder could be imported by its first part,
        asked whether or not something holds that part; `held`, with the part, where the first part is found; `open` where a
        folder was not read or a finder may serve the name; else `yes`."""
        first = name.partition(".")[0]
        stems, whole = self.names_in_the_tree()
        if first in stems:
            return "borne", stems[first], self.root_for(stems[first], first, name)
        # A folder with no Python in it is there too: Python imports it, as a package that holds nothing.
        if self.found(first) or self.known_to_python(first):
            return "held", first
        if self.why_declined(first, self.readings[0].finds) or not whole:
            return ("open",)
        return ("yes",)

    def settled_by(self, thing: dict, missing: set):
        """The name the rule declares missing that an import nothing holds is of, where the declaration may settle it: the import's
        module itself or a package over it; nothing holding the name's first part, and no finder able to serve it; and nothing of
        the project's able to bear the name (`declarable`, which is asked of the name, and so answers for an import that is relative
        or declined as for any other). The name is met, whatever else holds."""
        names = thing.get("unplaced") or []
        declared = next((name for name in sorted(missing) if names and (names[0] == name or names[0].startswith(name + "."))), None)
        if declared is None:
            return None
        self.met.add(declared)
        if self.declarable(declared) != ("yes",):
            return None
        self.settled.add(declared)
        return declared

    def settles(self, texts: list, first: str, missing: set) -> bool:
        """Whether a name no folder holds, whose first part is `first`, is certainly none of the modules a
        `modulesNamed` names: each of those lies outside the project or is declared missing, and nothing in
        the project's folder, nor in what is named, is called `first`."""
        stems, whole = self.names_in_the_tree()
        return self.are_elsewhere(texts, first, missing) and whole and first not in stems

    def are_elsewhere(self, texts: list, first: str, missing: set) -> bool:
        """The half of `settles` that what is named answers."""
        for name in texts:
            if first in name.split("."):
                return False
            found = self.found(name)
            if not found:
                if name in missing or self.known_to_python(name):
                    continue
                return False
            for answer in found:
                module = self.module(answer)
                if any(p["paths"] or p["behind"] or p["owner"] in ("project", None) for p in module["places"]):
                    return False
                for folder in [os.path.dirname(answer["path"])] if answer["found"] == "file" and answer["package"] else answer.get("portions", []):
                    if first in importable_stems(folder, self.environment["extension_suffixes"])[0]:
                        return False
        return True

    def bears(self, name: str):
        """The file or the folder of the project that bears a name's first part, where no root and no folder of the path holds that;
        with the folder that would have Python find the name there."""
        first = name.partition(".")[0]
        path = None if self.found(first) else self.names_in_the_tree()[0].get(first)
        return path and (path, self.root_for(path, first, name))

    def bears_declared(self, name: str):
        """The path of what of the project's bears a target's name that the rule declares missing (spike 1048, the target's door):
        the first file that would be the whole name under a folder nobody gave, which is no package itself; else what bears the
        name's first part, where nothing with Python in it holds that."""
        tail, whole = name.replace(".", "/"), []
        for path in self.by_tail.get(tail, ()):
            as_module = path.removesuffix(".py").removesuffix("/__init__")
            root = as_module[:len(as_module) - len(tail)].rstrip("/")
            if not (self.root / root / "__init__.py").is_file():
                whole.append(path)
        if whole:
            return min(whole)
        first = name.partition(".")[0]
        held = [answer for answer in self.found(first) if not self.only_folders(answer)] or self.known_to_python(first)
        return None if held else self.names_in_the_tree()[0].get(first)

    def root_for(self, path: str, borne: str, name: str):
        """The folder that what lies at a path would be imported from as `borne`, where Python, asked with it given, finds `name`
        there; None where it takes something else first, or finds nothing."""
        folder, at = folder_over(path, borne), os.path.normpath(self.root / path)
        found = self.readings[0].places_with(os.path.normpath(self.root / folder), name) if folder else []
        return folder if any(pathlib.Path(each).is_relative_to(at) for each in found) else None

    def keeps_open(self, thing: dict, targets: list, file: str, missing: set):
        """What of the project's bears the name of an import that nothing holds, where that is why each of the targets that leave it
        open cannot say it is none of theirs: the file that the target forbids, by a root that is not given; or, where what the
        target names is all another's, what has only the name. None for a target of whose the import is, which no name says."""
        if "unplaced" not in thing or not thing["missing"] or not thing.get("where_borne"):
            return None
        names, bearers = thing["unplaced"], []
        for kind, texts in targets:
            rival = next(((rival["paths"][0], self.root_for(rival["paths"][0], name, name)) for name in names for rival in self.bearing(name, file, [])
                          if self.rivalled(kind, texts, [rival])), None)
            named = kind == "modulesNamed" and self.are_elsewhere(texts, names[0].partition(".")[0], missing) and self.names_in_the_tree()[1]
            bearers.append(rival or (self.bears(names[0]) if named else None))
        return bearers[0] if bearers and None not in bearers else None

    def known_to_python(self, name: str) -> bool:
        """Whether the standard library has a module of this name that no folder holds (`msvcrt`, `os.path`)."""
        top, dotted, _ = name.partition(".")
        in_path = any(reading.find(name)["found"] == "stdlib" for reading in self.readings)
        return in_path and (not dotted or self.stdlib.get(name) == "provided")

    def shown(self, thing: dict, meant) -> str:
        """A thing an import names, with one file it is: of several, one that the finding is about (`meant`) and that holds
        Python, whichever root comes first."""
        if "unplaced" in thing:
            # What is found, or allowed, by a declaration says so.
            return f"`{thing['unplaced'][0]}`" + (" (declared missing: nothing holds it)" if self.settled_by(thing, self.declared) else "")
        if "perhaps" in thing:
            return f"`{thing['perhaps']}`"
        paths = sorted((not meant(place, path), not (os.path.isfile(place["file"]) or self.holds_python(place["file"])), place["paths"][0], at, path)
                       for place in thing["places"] for at, path in enumerate(place["paths"]))
        return f"`{thing['module']}`" + (f" (`{self.from_cwd(paths[0][-1])}`)" if paths else "")

    def why(self, thing: dict, bearer=None) -> str:
        """Why a thing is not known; `bearer`: what of the project's bears its name, where that is why."""
        if bearer and thing.get("where_borne"):
            path, folder = bearer
            return f"{parted(thing['why'])[0]}, though the project's `{self.from_cwd(path)}` bears the name; {or_its_folder(thing['where_borne'], folder)}"
        if "why" in thing:
            return thing["why"]
        if thing["replaced"]:
            return (f"the package `{thing['replaced']}` extends its own `__path__`, so another file may be found as `{thing['module']}` first; make it "
                    "a namespace package (no `__init__.py`)")
        rivals = [path for rival in thing["rivals"] for path in rival["paths"]]
        if rivals:
            folder = self.root_for(rivals[0], thing["module"], thing["module"])
            return (f"`{thing['module']}` is found outside the project, and the project's `{self.from_cwd(rivals[0])}` is a module of that name too, "
                    "in a folder that is not given as one modules are imported from; give the project's another name" + (f", or, {on_its_path(folder)}" if folder else ""))
        for place in thing["places"]:
            if place["behind"]:
                return (f"`{thing['module']}` is `{self.from_cwd(place['behind'])}`, reached through a link to what the walk does not "
                        "read; set project(root=…) to a folder that holds both")
            if place["unread"]:
                folder = folder_over(place["unread"], thing["module"])
                give = f"add {scripts_in(folder)}" if folder else "name the folder it is imported from in project({ scriptDirs })"
                return (f"`{thing['module']}` is `{self.from_cwd(place['unread'])}`, which the walk leaves out and the environment's path "
                        f"holds; {give}")
        return (f"`{thing['module']}` is a namespace package whose folders are not all the project's, or not all another's; import the "
                "module of it that is meant")

    def import_condition(self, only: bool, targets: list, file: str, facts: dict, own, missing: set):
        """Each import the condition finds wrong, and each it cannot judge: its line, what is said, whether it is a cause, and
        what to do about a finding, where that is more than what the condition always says."""
        for row in facts["imports"]:
            if row["level"] == 0 and row["module"] == "__future__":
                continue
            said = self.said(only, targets, row, file, own, missing)
            if said:
                yield said
        for read, row in self.by_name(file, facts, own):
            said = self.said(only, targets, row, file, own, missing) if row else (
                read["line"], f"what `{as_called(read)}` imports is not known: {UNWRITTEN}; write an import statement, or leave this module out of the "
                              "rule: better, move the call into a module of its own and leave that one out, so the rule still judges this module's other imports", True)
            if said:
                yield said

    def by_name(self, file: str, facts: dict, own):
        """Each call of what imports a module by name when it runs that is given a module's name, written out: the read, asked as `notCall`
        asks it, with the import it makes, as a row of the facts, where the call writes all that Python reads the module from (`__import__`
        with no `level` or `0`; `import_module` with an absolute name, or a relative one and its package as a text), and with no row where
        it does not, which is not known. One given a name that is computed is passed over, as every read that hands such a function on is:
        the source is judged as it is written (ADR-026 clause 7). And each module that a list of texts, or a text, given to `pytest_plugins`
        names, with its statement: pytest imports it once it has imported this one, so later than this one's own statements (bug 0775)."""
        for change in facts.get("pytest_plugins", []):
            for name in change["names"] or []:
                # pytest refuses a name that begins or ends with a dot, and an empty one.
                if "" in name.split("."):
                    continue
                yield {"line": change["line"], "scope": None}, {
                    "line": change["line"], "kind": "import", "module": f"_pytest.{name}" if name in PYTEST_OWN else name, "level": 0, "name": None,
                    "asname": None, "lazy": False, "eager": True, "type_checking": False, "try_import_error": False, "function": False,
                    "call": f'pytest_plugins = ["{name}"]', "by": (change["line"], name), "by_pytest": name}
        # One that a name of the module is assigned, by a statement on its line, is followed wherever that name is read; a `:=`
        # hands it on besides.
        given_on = {alias["reference"] for alias in facts["aliases"] for each in facts["variables"]
                    if each["qualname"] == alias["name"] and each["has_value"] and each["line"] == facts["references"][alias["reference"]]["line"]}
        for at, read in enumerate(facts["references"]):
            if at in given_on or not self.may_import(read, facts, file, own):
                continue
            calls = [call for call in facts["calls"] if (call["line"], call["col"], call["parts"]) == (read["line"], read["col"], read["parts"])]
            if not calls:
                continue
            # Which of them it is, for certain: each reads what it is given in its own way.
            module = self.asks(read, file, own, ["importlib.import_module"], False)[0] is True
            if not module and self.asks(read, file, own, sorted(IMPORTS_BY_NAME - {"importlib.import_module"}), False)[0] is not True:
                continue
            named = calls[0].get("as_import_module" if module else "as_import")
            if named is None:
                continue
            row = {"line": read["line"], "kind": "import", "level": 0, "name": None, "asname": None, "lazy": False, "eager": True,
                   "type_checking": False, "try_import_error": False, "function": False, "scope": read["scope"],
                   # Where the call stands and which function it is, for Python's own run of it as it is written (`call_as_written`).
                   "by": (read["line"], read["col"], tuple(read["parts"]), "import_module" if module else "__import__")}
            if named is False or isinstance(named, dict) and named["names"] is None:
                # The name is written and what is taken of the module is not.
                yield read, None
            elif isinstance(named, dict):
                # Each name of a `fromlist` is taken of the module as `from module import name` takes it.
                for name in named["names"]:
                    yield read, {**row, "kind": "from", "module": named["module"], "name": name,
                                 "call": f'{as_called(read)}("{named["module"]}", fromlist=["{name}"])'}
            else:
                yield read, {**row, "module": named, "call": f'{as_called(read)}("{named}")'}

    def held(self, calls, name: str, facts: dict, file: str, own) -> list:
        """The import that each call makes whose value a name is given and that imports a module by a name written out, as the row
        of the statement that binds the name to the same: `import m as name` for `importlib.import_module("m")` and for
        `__import__("m")` with a `fromlist`, which return the module; `import a.b` for `__import__("a.b")`, which returns `a`
        (bug 1009). Which function the call is of is asked as `by_name` asks it. Where that is not known (a `*` import may bind
        `__import__`), the row says why (`doubt`), once for each of the two ways such a function reads what it is given: the name is
        the module in doubt. Where the call does not write out all that Python reads the module from, a row says that what it
        returns is not known (`not_known`), as the import is not to the rules of imports. A call that is none of those functions,
        or writes no name, makes none: what it returns is what a call gives. One asked while it is being asked makes none either."""
        rows = []
        for at in calls:
            call, key = facts["calls"][at], (file, at)
            read = next((read for read in facts["references"] if call["parts"] is not None and
                         (read["line"], read["col"], read["parts"]) == (call["line"], call["col"], call["parts"])), None)
            if read is None or key in self.holding or not self.may_import(read, facts, file, own):
                continue
            self.holding.add(key)
            try:
                module = self.asks(read, file, own, ["importlib.import_module"], False)[0] is True
                other = not module and self.asks(read, file, own, sorted(IMPORTS_BY_NAME - {"importlib.import_module"}), False)[0] is True
                # Which of them it would be is not known either: each reads what it is given in its own way.
                doubt = None if module or other else self.asks(read, file, own, sorted(IMPORTS_BY_NAME), False)[0]
            finally:
                self.holding.discard(key)
            for itself in ([module] if module or other else [True, False] if isinstance(doubt, str) else []):
                named, why = call.get("as_import_module" if itself else "as_import"), doubt if isinstance(doubt, str) else None
                if named is False:
                    rows.append({"not_known": why or f"what `{as_called(read)}` imports, which it comes from, is not known: {UNWRITTEN}; write an import statement"})
                if not isinstance(named, (str, dict)) or itself and isinstance(named, dict):
                    continue
                to, as_itself = (named["module"], True) if isinstance(named, dict) else (named, itself)
                rows.append({"line": call["line"], "kind": "import", "module": to, "level": 0, "name": None, "asname": name if as_itself else None,
                             "lazy": False, "eager": True, "type_checking": False, "try_import_error": False, "function": False,
                             # Asked of by its name, as the call that it is.
                             "call": f'{as_called(read)}("{to}")', **({"doubt": why} if why else {})})
        return rows

    def may_import(self, read: dict, facts: dict, file: str, own) -> bool:
        """Whether a read is worth asking: one of no such last name is one only where another name, a `*` import or a module
        of the project gives it what it is."""
        lasts = {name.rpartition(".")[2] for name in IMPORTS_BY_NAME}
        rows = [self.located(facts["imports"][at], file, own) for at in read["imports"]]
        if read.get("aliases") or read["declined"] == "star-import" or read["parts"][-1] in lasts or lasts & {row["name"] for row in rows}:
            return True
        for row in rows:
            top = row["module"].partition(".")[0] if not row["level"] else None
            if top not in self.tops:
                self.tops[top] = top is None or any(place["owner"] in ("project", None) or place["paths"] for answer in self.found(top)
                                                    for place in self.module(answer)["places"])
            if self.tops[top]:
                return True
        return False

    def orders(self, file: str, own) -> list:
        """The answers of each order of the roots that loads the module the file is; all of them for a file
        that is no module, and none for one no order loads."""
        if own is None:
            return self.readings
        return [reading for reading in self.readings
                if reading.find(own)["found"] == "file" and os.path.normpath(file) in (
                    os.path.normpath(reading.find(own)["path"]),
                    # An extension built beside its source hides it, and both are the module.
                    str(beside(pathlib.Path(reading.find(own)["path"]), self.environment["extension_suffixes"])))]

    def located(self, row: dict, file: str, own) -> dict:
        """An import as its file means it: a relative one of a file that is no module of a root, and one of the
        interpreter's path by a single name, is of that module's package."""
        if not row["level"] or own is not None:
            return row
        module = absolute_module(row, *self.by_the_path(file))
        return {**row, "level": 0, "module": module, "located": True} if module else row

    def by_the_path(self, file: str) -> tuple:
        """The one name a file has by the interpreter's path, and whether it is a package's `__init__`."""
        return by_the_path(file, self.paths, self.environment["extension_suffixes"])

    def every_thing(self, row: dict, file: str, own) -> list:
        """What an import names under each order of the roots that can be, each answer once."""
        row = self.located(row, file, own)
        orders = self.orders(file, own)
        if not orders and row["level"]:
            return [{"module": {"unplaced": [], "missing": False,
                                "why": "no order of the roots loads this file as the module it is, for another of its name is found first; give its "
                                       "package a name of its own"},
                     "others": [], "alone": False}]
        out, known = [], set()
        for reading in orders or self.readings:
            named = self.things(row, reading, file)
            # A namespace package's folders are the same ones in whichever order.
            same = repr([[thing.get("takes", "either") for thing in named["others"]], *(self.which(thing) for thing in (named["module"], *named["others"], *named.get("runs", ())))])
            if same not in known:
                known.add(same)
                out.append(named)
        return out

    def which(self, thing: dict):
        """A thing by what tells it from another."""
        if "may" in thing:
            return [self.which(each) for each in thing["may"]]
        if "places" in thing:
            return thing["module"], thing["replaced"], sorted((place["file"], place["behind"] is not None) for place in thing["places"])
        # Missing under one order and not known under another are two answers.
        return thing.get("perhaps"), thing.get("unplaced"), thing["why"]

    def said(self, only: bool, targets: list, row: dict, file: str, own, missing: set):
        written = as_written(row)
        every = self.every_thing(row, file, own)
        answers = [self.one(only, targets, row, written, named, missing, file) for named in every]
        if all(answer is None for answer in answers):
            return None
        # Found wrong under each, or not known under each for one reason: one that holds under one order alone is not said as if it held under all (bug 0927).
        if None not in answers and (not any(cause for _, _, cause, *_ in answers) or len({text for _, text, *_ in answers}) == 1):
            line, text, cause, *rest = min(answers)
            # pytest asks first which installed plugin has an entry point of that name, which no file of the project says.
            if "by_pytest" in row and cause and "." not in row["module"]:
                text = or_else(text, "take it out of `pytest_plugins`, where it is an installed plugin's name to pytest, which loads each of those unasked, or write the plugin's module there instead, where the project turns that loading off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD` or `--disable-plugin-autoload`)")
            return line, text, cause, *rest
        return row["line"], f"what `{written}` imports is not known: {self.turns_on_the_roots(every)}", True

    def turns_on_the_roots(self, every: list) -> str:
        """Which files it may be, and the roots they lie under, each with why it is one (bug 1080); and what is right however the
        code is run, with the page that says what undoes a root and when that is wrong. How to undo one is not said here: it
        depends on how the code is run (bugs 1081 and 1127)."""
        files = sorted({self.lies(named) for named in every})
        which = (f"what {files[0]} gives by that name turns on which root comes first" if len(files) == 1
                 else f"it is {' or '.join(files)}, by which root comes first" if len(files) <= 4
                 else f"it is {', '.join(files[:3])} or one of {len(files) - 3} others, by which root comes first")
        roots = sorted({root for named in every for root in [self.root_under(named)] if root is not None})
        # One root says nothing of an order.
        named = ": " + " or ".join(f"`{root}` ({ROOT_REASON})" for root in roots) if len(roots) > 1 else ""
        return f"{which}{named}; give the modules names of their own. {ROOTS_PAGE} says what undoes a root, and when not to"

    def root_under(self, named: dict):
        """The root under which one reading of an import finds the file that `lies` names, as a finding names it: from the working
        directory. None where it names no file of the project, or none that a root holds by its module's name."""
        thing, module = named["others"][0] if named["others"] else named["module"], named["module"]
        ran = named["runs"][-1] if "unplaced" in thing and named.get("runs") else {}
        found = next((each for each in (thing, module, ran) if "places" in each), None)
        if not found or not found["places"] or not found["places"][0]["paths"]:
            return None
        file = pathlib.Path(os.path.normpath(self.root / found["places"][0]["paths"][0]))
        # The longest root first, as a file is named by it.
        for root in sorted(dict.fromkeys(self.roots), key=lambda root: -len(root.parts)):
            if file.is_relative_to(root) and found["module"] in self.module_names_under(file, root):
                return root.relative_to(self.cwd).as_posix() if root.is_relative_to(self.cwd) else str(root)
        return None

    def module_names_under(self, file: pathlib.Path, root: pathlib.Path) -> set:
        """The name a file has under one root, by each suffix a module's file may have."""
        parts = list(file.relative_to(root).parts)
        names = set()
        for suffix in [*self.environment["extension_suffixes"], *SOURCES]:
            if parts and parts[-1].endswith(suffix):
                stem = parts[-1].removesuffix(suffix)
                under = parts[:-1] if stem == "__init__" else [*parts[:-1], stem]
                if under and all(part.isidentifier() for part in under):
                    names.add(".".join(under))
        return names

    def lies(self, named: dict) -> str:
        """Which file an import is under one order of the roots; where Python finds nothing, the one it ran last, and what that lacks."""
        thing, module = named["others"][0] if named["others"] else named["module"], named["module"]
        if "places" in thing:
            # It is found there, and which file Python takes is not known: the package over it decides (bug 0927).
            return self.lying(thing) + (f" (or another file, or none: `{thing['replaced']}` extends its own `__path__`)" if thing["replaced"] else "")
        if "places" in module:
            name = (thing.get("perhaps") or thing.get("unplaced", [""])[0]).rpartition(".")[2]
            what = f"may give `{name}`" if "perhaps" in thing else f"{'holds' if module['namespace'] else 'binds'} no `{name}`"
            return self.lying(module) if "may" in thing else f"{self.lying(module)} (which {what})"
        if not named["runs"] or not module["unplaced"]:
            return "no module"
        ran = named["runs"][-1]
        lacked = module["unplaced"][0].removeprefix(ran["module"] + ".").partition(".")[0]
        return f"{self.lying(ran)} (which {f'holds no `{lacked}`' if ran['package'] else 'is no package'})"

    def lying(self, module: dict) -> str:
        place = module["places"][0] if module["places"] else None
        at = place and (place["paths"][0] if place["paths"] else place["behind"] or place["unread"])
        return f"`{self.from_cwd(at)}`" if at else f"`{module['module']}`"

    def one(self, only: bool, targets: list, row: dict, written: str, named: dict, missing: set, file: str):
        """What the condition says of an import that names one thing certain."""
        open_, by = None, []
        if only:
            for thing in named["others"] if named["alone"] else [named["module"], *named["others"]]:
                answer = self.allows(targets, thing, row["try_import_error"])
                if answer == YES:
                    continue
                if answer == NO:
                    allowed = " or ".join(target_said(*target) for target in targets)
                    meant = lambda place, _: not any(self.answer(kind, texts, thing, place) == YES for kind, texts in targets)  # noqa: B023, E731
                    return row["line"], f"`{written}` imports {self.shown(thing, meant)}, which is none of what the rule allows: {allowed}", False
                open_ = open_ or thing
        else:
            found = any("places" in other for other in named["others"])
            for thing in [*named["others"], named["module"]]:
                # A namespace package holds no code: whose a module of it is, the module says.
                passed_through = thing is named["module"] and thing.get("namespace") and found
                for kind, texts in targets:
                    if passed_through and kind in OWNERS:
                        continue
                    answer = self.forbids(kind, texts, thing, missing)
                    if answer == YES:
                        meant = lambda place, path: any(matches(glob, path) for glob in texts) if kind == "files" else self.answer(kind, texts, thing, place) == YES  # noqa: B023, E731
                        return row["line"], f"`{written}` imports {self.shown(thing, meant)}, which the rule forbids: {self.matched(kind, texts, thing, missing)}", False
                    if answer == UNKNOWN:
                        open_ = open_ or thing
                        by += [(kind, texts)] if thing is open_ else []
        if not open_:
            return None
        bearer = self.keeps_open(open_, by, file, missing)
        said = f"what `{written}` imports is not known: {self.why(open_, bearer)}"
        files = not only and any(kind == "files" for kind, _ in by)
        return row["line"], self.or_declared_missing(said, open_, files, bool(bearer and open_.get("where_borne")), only, targets), True

    @functools.cached_property
    def holds_an_import_installed(self) -> bool:
        """Whether some module that a file of the project imports by its name is found among the installed packages."""
        answers = [answer for name in sorted(self.imported_modules) if "." not in name for answer in self.found(name) if not self.only_folders(answer)]
        return any(self.place(path, answer["found"] != "file")["owner"] == "third-party"
                   for answer in answers for path in ([answer["path"]] if answer["found"] == "file" else answer.get("portions", [])))

    def or_declared_missing(self, said: str, thing: dict, files: bool, borne: bool, only: bool, targets: list) -> str:
        """The cause of an import whose first part nothing holds, with what a declaration would do about it (spike 1048, its third
        step): to install the package stays first; the declaration is offered with its condition where the name can be declared,
        and not where the environment holds none of what the project imports; under `notImport(files(…))` the root or the module's
        name settles it, and under `onlyImport(thirdParty())` the rule must allow the name too."""
        if not thing.get("unplaced") or not thing["missing"] or borne:
            return said
        first = thing["unplaced"][0].partition(".")[0]
        if self.declarable(first) != ("yes",):
            return said
        where = "where no environment that runs these rules has it"
        if files:
            return or_else(said, "give the folder it is imported from as a root, or forbid the module by its name, where a file of the project is meant")
        # No declaration is offered, in either of its forms, where the environment is what is wrong.
        if not self.holds_an_import_installed:
            return said
        if only and any(kind == "thirdParty" for kind, _ in targets):
            return or_else(said, f"allow it by name too (modulesNamed('{first}')) and declare it missing with .expectMissing('{first}') {where}")
        return or_else(said, f"declare it missing with .expectMissing('{first}') {where}")

    # The names a module reads.

    def spelled(self, dotted_name: str, reading: Reading) -> set:
        """Every name a dotted name has: the longest module it starts with, by each name that module has."""
        parts = dotted_name.split(".")
        for n in range(len(parts), 0, -1):
            answer = reading.finds.get(".".join(parts[:n]))
            if answer and answer["found"] in ("file", "namespace"):
                return {dotted_name} | {".".join([name, *parts[n:]]) for name in self.module(answer)["names"]}
        return {dotted_name}

    def modules_of_names(self, texts) -> list:
        """The module each dotted name lies in: the longest one that is found, or all but its last part."""
        out = []
        for text in texts:
            parts = text.split(".")
            top = plain(text).partition(".")[0]
            # A dotted name of a module that is found is that module's, whatever builtin the module is named as.
            if top == "__builtins__" or top in self.environment["builtin_names"] and not ("." in text and self.known(top)):
                out.append("builtins")
                continue
            prefixes = [".".join(parts[:n]) for n in range(len(parts), 0, -1)]
            held = [prefix for prefix in prefixes if self.found(prefix) or self.known_to_python(prefix)]
            out.append(held[0] if held else ".".join(parts[:-1]) or text)
        return out

    def not_known(self, row: dict, reading: Reading, file: str) -> list:
        """What an import names that nothing holds, or that may be another than the one found: each module, whether its name may
        settle what it is not, and why; and what a rule of imports says of one that nothing holds."""
        out, named = [], self.things(row, reading, file)
        for thing in [named["module"], *named["others"]]:
            if thing.get("unplaced"):
                name, comes = thing["unplaced"][0], "may come" if row["name"] == "*" else "comes"
                out.append((name, thing["missing"], f"`{name}`, which it comes from, is no module eess-py finds",
                            (f"it {comes} from `{name}`, and {thing['why']}", thing.get("where_borne"))))
            elif thing.get("replaced") or "places" in thing and thing["rivals"]:
                out.append((thing["module"], False, f"`{thing['module']}`, which it comes from, may be another module than the one found", None))
            elif "perhaps" in thing and thing["owner"] == "project":
                # As the engine says it: a package whose path may be another's says no reason where nothing declines it.
                out.append((thing["perhaps"], False, thing["why"] or "", None))
        return out

    # What `names.py` asks of the project's files.

    def read_at_path(self, path: str) -> dict:
        return self.facts_by_file.get(os.path.realpath(path)) or self.source_of({"path": path})

    def name_of(self, path: str):
        return module_name(pathlib.Path(path), self.roots)[0]

    def absolute(self, row: dict, path: str, own):
        return absolute_module(row, own, path.endswith("/__init__.py"))

    def absolute_in(self, row: dict, over: dict):
        """The module an import names, written in one that is found as `over`."""
        return absolute_module(row, over["module"], over["package"])

    def asked_of(self, row: dict, over: dict, reading: Reading) -> dict:
        """An import of a module that is found, as its file reads it, or by its full name where the file is reached by another
        path."""
        path = over["path"]
        row = self.located(row, path, self.name_of(path))
        return row if path in reading.rows else {**row, "level": 0, "module": self.absolute_in(row, over), "located": True}

    def may_be_the_builtin(self, path: str, facts: dict, first: str) -> bool:
        """Whether a name is a builtin's that a module binds, and every statement that binds it may not run."""
        if first not in self.environment["builtin_names"]:
            return False
        return self.binds_by_a_statement(facts, first) and not always_binds(path, first, "")

    @staticmethod
    def binds_by_a_statement(facts: dict, first: str) -> bool:
        """Whether some statement of a module but a `*` import binds a name of it."""
        symbols = [symbol for symbol in facts["scopes"]["symbols"] if symbol["name"] == first]
        return any({"assigned", "imported"} & set(symbol["flags"]) for symbol in symbols) or binds_elsewhere(facts["scopes"], first)

    def star_gives(self, answer: dict, first: str, reading: Reading, at: tuple):
        """Whether a `*` import of a module gives a name; nothing where its source does not say. `at`: the file that runs it and
        the line."""
        running = (os.path.realpath(at[0]) if at[0] else None, at[1])
        held = self.star_binds(answer, first, reading, running, (answer["path"],))
        return None if held == UNKNOWN else held == YES

    def always_gives(self, answer: dict, first: str) -> bool:
        return always_binds(self.source_path(answer), first, "")

    def not_said(self, over: dict, first: str, reading: Reading) -> str | None:
        """Why it is not known of a name that nothing in its module gives anything whether the module binds it; nothing where it is."""
        held = self.bound(over, first, reading, (None, 0))
        if held != UNKNOWN and held not in SERVED:
            return None
        return (
            f"no folder holds `{over['module']}.{first}`, and whether `{over['module']}` binds `{first}` is not read; import it from the module that defines it")

    def is_ours(self, reading: Reading):
        """Whether a dotted name is one of a module of the project."""
        def ours(name):
            over = next((reading.finds[module] for module in meant.beginnings(name)[1:] if reading.finds.get(module, {}).get("found") == "file"), None)
            return bool(over) and self.owner(over) == "project"
        return ours

    def meanings(self, texts: tuple, whole: bool, tells: bool = False) -> tuple:
        """What a rule asks for, and what the project's names mean where it is asked for, under each order of the roots; with `tells`,
        what else each may be too."""
        if (texts, whole, tells) not in self.spellings:
            sure, doubted = {}, {}
            for text in texts:
                for reading in self.readings:
                    # And by what the project's own modules take it from: one function, whichever of them is asked for.
                    certain, perhaps = meant.Meaning(self, reading, meant.Asked(whole, {}, {})).given(text)
                    for name in sorted(certain):
                        sure.setdefault(plain(name), text)
                    may_be(doubted, {plain(name): why for name, why in perhaps.items()})
            asked = meant.Asked(whole, sure, doubted)
            self.spellings[texts, whole, tells] = asked, {id(reading): meant.Meaning(self, reading, asked, tells) for reading in self.readings}
        return self.spellings[texts, whole, tells]

    def means(self, read, file: str, own, texts: tuple, whole: bool, as_written: bool, tells: bool = False) -> list:
        """What a read means under each order of the roots that loads its file."""
        meanings = self.meanings(texts, whole, tells)[1]
        each = [meanings[id(reading)] for reading in self.orders(file, own) or self.readings]
        return [(meaning, meaning.of_read(read, file, own, as_written)) for meaning in each]

    def known(self, module: str) -> bool:
        return bool([answer for answer in self.found(module) if not self.only_folders(answer)]) or self.known_to_python(module)

    def of_python(self, module: str, answers: list) -> bool:
        """Whether a module is the standard library's, and not one of the project's by its name."""
        return module.partition(".")[0] in self.environment["stdlib_module_names"] and (self.known_to_python(module) or bool(answers) and (
            answers[0]["found"] in ("builtin", "frozen") or answers[0]["found"] == "file" and self.owner(answers[0]) == "stdlib"))

    @functools.cached_property
    def imported_modules(self) -> set:
        """Each module an absolute import of the files the walk kept names, and each it is under."""
        rows = [row for path in self.kept_files for row in (self.facts_by_file.get(os.path.realpath(self.root / path)) or {"imports": []})["imports"]]
        names = [row["module"].split(".") for row in rows if not row["level"] and row["module"]]
        return {".".join(parts[:n]) for parts in names for n in range(1, len(parts) + 1)}

    def is_defined(self, name: str, called: bool, as_written: bool, extended: bool) -> tuple:
        """Whether a name that a rule asks for names anything, as the interpreter itself has it (`DEFINED_HERE`), or where
        its source does not say (`UNKNOWN`); and what it is, with how far of a name past it is there; or why not."""
        never = "no class extends" if extended else "nothing calls"
        builtins, parts = set(self.environment["builtin_names"]), plain(name).split(".")
        finds = self.readings[0].finds
        prefixes = [".".join(name.split(".")[:n]) for n in range(len(name.split(".")), 0, -1)]
        no_class = self.is_no_class(name) if extended else None
        so = ", so none extends it" if no_class == "no class" else ", which no class extends"
        of_no_class = (f"`{name}` is {no_class}{so}", "Name a class, or what a module binds to one.", no_class)
        # A module of the project of the name hides no builtin from another's code, but a dotted name of it is the module's.
        if parts[0] in builtins and not (len(parts) > 1 and self.known(parts[0])):
            if no_class:
                return False, of_no_class
            return True, "a builtin", parts[0] if len(parts) > 1 else None
        declined = None
        # A module is never called, and that one is missing would never expire (bug 0914).
        imported = called and name in self.imported_modules and (
            False, (f"`{name}` is a module, which {never}", f"Name what the module defines (`{name}.…`).", "a module that the project imports"))
        for module in prefixes:
            answers = [answer for answer in self.found(module) if not self.only_folders(answer)]
            if not answers and not self.known_to_python(module):
                first = None if finds.get(module, {"found": "file"})["found"] not in ("not-found", "stdlib") else self.why_declined(module, finds)
                declined = declined or first
                continue
            if imported and module != name:
                return imported
            inside = name[len(module) + 1:].partition(".")[0]
            of_python = self.of_python(module, answers)
            over = next((name for name in prefixes if f"{module}.".startswith(name + ".") and self.environment["named_stdlib_modules"].get(name, ()) is None), None)
            if of_python and over and (inside or not called):
                return False, (f"`{over}` is a module of the standard library that this Python cannot import, as one of another platform", meant_for_nothing(name))
            if not inside:
                if not called:
                    return True, f"the module `{module}`", None
                own = self.defined_in(answers, extended)
                return False, (f"`{module}` is a module, which {never}",
                               f"Name what the module defines{f', such as `{module}.{own}`' if own else f' (`{module}.…`)'}.", f"the module `{module}`")
            if of_python and not self.environment["named_stdlib_modules"].get(module):
                return UNKNOWN, (f"the environment does not say what `{module}` holds (`named_stdlib_modules`); send what the interpreter the rules run "
                                 "in says of it")
            there = self.stdlib["defined"].get(name)
            says = self.says_what_it_holds(module, answers)
            if there is None:
                raise SystemExit(f"{name}: the interpreter was not asked of it")
            # What its source binds, as the engine reads it (`defined.rs`): a name it binds by its own statements is there, though Python
            # did not load it here, as a module that asks for settings, or bound it only by an import that does not run (bug 0844).
            sources = [self.facts_by_file.get(os.path.realpath(answer["path"])) for answer in answers if answer["found"] == "file"]
            written = any(symbol["name"] == inside and {"assigned", "imported"} & set(symbol["flags"]) for facts in sources if facts for symbol in facts["scopes"]["symbols"])
            # What its own statements bind only on some ways through it is not known to be there (bug 0848, by bug 0840's reading).
            # Of the project's modules only: installed code's name under a condition is there, or its module does not say.
            if inside and answers[:1] and answers[0]["found"] == "file" and self.place(answers[0]["path"], False)["owner"] == "project":
                read = self.source_of(answers[0])
                top = read["scopes"] if read else None
                own = top is not None and any(s["name"] == inside and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"])
                if own and not set_elsewhere(top, inside) and not binds_on_every_way(self.source_path(answers[0]), inside):
                    return UNKNOWN, f"`{module}` binds `{inside}` only on some ways through it; correct the name, or bind it on every way"
            over_it, _, last = name.rpartition(".")
            if there["of_an_object"] == "nothing":
                return False, (f"the source of `{over_it}` gives it no `{last}`", "Correct the name.")
            if no_class and not there["of_an_object"]:
                return False, of_no_class
            if there["of_an_object"]:
                return OF_AN_OBJECT, f"{there['of_an_object']} of `{over_it}`'s objects", None
            if there["holds"] or written:
                return True, f"`{module}`'s `{inside}`", f"{module}.{inside}" if f"{module}.{inside}" != name else None
            if says and self.is_open(answers):
                return False, self.of_nobody(f"{module}.{inside}", name)
            # What the interpreter says of the standard library is of this platform's (`os.startfile`).
            of_another = f" Where another platform's Python has it, declare it with .expectMissing('{name}')." if of_python else ""
            return (False, (f"`{module}` binds no `{inside}`", advised(self.correct(module, answers, inside, False)) + of_another)) if says else (UNKNOWN, None)
        # A file of the project with no facts may bind it: what it binds is not read.
        unread = any(os.path.realpath(self.root / path) not in self.facts_by_file for path in self.kept_files)
        if as_written and (unread or any(binds_anywhere(facts["scopes"], parts[0]) for facts in self.facts_by_file.values())):
            return True, "a name of the project's", None
        if imported:
            return imported
        if declined:
            return UNKNOWN, or_declared(declined, name)
        if "." in name:
            return False, self.of_nobody(name.partition(".")[0], name)
        # No module is called, so none would be what a called name means.
        return False, (f"`{name}` is no builtin, and no module is named so", meant_for_nothing(name) if called else self.of_nobody(name, name)[1])

    # What to do about a name that names nothing.

    def of_nobody(self, absent: str, name: str) -> tuple:
        """That nothing holds a module, with what of the project's bears it, and what to do: only here may the rule declare that
        its name is another environment's."""
        path, folder = self.bears(absent) or (None, None)
        why = self.held_by_nothing(absent) + (f", though the project's `{self.from_cwd(path)}` bears the name" if path else "")
        return why, (f"{advised(or_its_folder(INSTALL_OR_CORRECT, folder))} Where no environment is meant to hold it, "
                     f"declare it with .expectMissing('{name}').")

    def longest(self, name: str):
        """The longest module a name starts with that something holds, and what it is found as."""
        parts = name.split(".")
        for module in (".".join(parts[:n]) for n in range(len(parts), 0, -1)):
            answers = [answer for answer in self.found(module) if not self.only_folders(answer)]
            if answers or self.known_to_python(module):
                return module, answers
        return None

    def is_open(self, answers: list) -> bool:
        """Whether what is installed may add a module to the one found: a namespace package, but one whose folders are the project's."""
        return bool(answers) and answers[0]["found"] == "namespace" and not self.lies_in_it(answers)

    def lies_in_it(self, answers: list) -> bool:
        """Whether what is found lies in the project, every folder of it."""
        paths = answers[0].get("portions") or [answers[0].get("path")] if answers else []
        return bool(paths) and all(path and self.place(path, answers[0]["found"] == "namespace")["owner"] == "project" for path in paths)

    def correct(self, module: str, answers: list, written: str, of_modules: bool) -> str:
        """To correct the name, by what the module has that is nearest to what is written, where that is read."""
        near = sorted((distance(written, has), has) for has in self.held_by(module, answers, of_modules) if not has.startswith("_") or written.startswith("_"))
        others = ", among others" if len(near) > MOST_NAMED else ""
        return f"correct the name: `{module}` has {in_a_row([has for _, has in near[:MOST_NAMED]])}{others}" if near else "correct the name"

    def held_by(self, module: str, answers: list, of_modules: bool) -> set:
        """The names in a module: what a module of the project's binds and the modules in it, and what the interpreter says of the
        standard library's."""
        if self.of_python(module, answers):
            return set() if of_modules else set(self.environment["named_stdlib_modules"].get(module) or [])
        if not self.lies_in_it(answers):
            return set()
        found = answers[0]
        folders = found["portions"] if found["found"] == "namespace" else [os.path.dirname(found["path"])] if found["package"] else []
        names = {name for name in child_names(folders, self.environment["extension_suffixes"]) if self.known(f"{module}.{name}")}
        read = self.source_of(found) if found["found"] == "file" and not of_modules else None
        return names | {symbol["name"] for symbol in read["scopes"]["symbols"] if {"assigned", "imported"} & set(symbol["flags"])} if read else names

    def defined_in(self, answers: list, extended: bool):
        """The first function or class that a module of the project's defines, or the first class."""
        read = self.source_of(answers[0]) if self.lies_in_it(answers) and answers[0]["found"] == "file" else None
        return next((each["name"] for each in read["defs"] if (each["kind"] == "class" or not extended) and "." not in each["qualname"] and not each["name"].startswith("_")), None) if read else None

    def is_no_class(self, name: str):
        """What a name is that no class extends: a function, whatever else defines it, where nothing gives it a value; or something of a
        compiled module of Python's that is no class. Whoever's it is, as far as a source says."""
        read = self.with_sources_of("stdlib", "third-party")
        held = [meaning.solve(("dotted", name)) for meaning in read.meanings((), False)[1].values()]
        kinds = {each["kind"] for one in held for path, at in one["defined"] for each in read.read_at_path(path)["defs"] if each["qualname"] == at}
        if kinds == {"function"} and not any(one["value"] for one in held):
            return "a function"
        ours, others = Heritage.ends(read, name)
        return "no class" if others and not ours and all(read.compiled(other) == ANOTHER for other in others) else None

    def compiled(self, other: tuple):
        """What something that no statement defines is, where it is one of a compiled module of Python's, as the interpreter says: a class,
        by its own name with what it extends after it; `ANOTHER`; or the module that cannot be imported, and why. `None` of any other."""
        if other[0] not in OF_A_NAME or "stdlib" not in self.sources:
            return None
        module, _, name = other[1].rpartition(".")
        said = self.environment.get("compiled_classes", {}).get(module or "builtins")
        if said is None or not module and name not in self.environment["builtin_names"] or module not in ("", "builtins") and Heritage.rank(self, other) != RANKS.index("stdlib"):
            return None
        COMPILED.add(module or "builtins")
        if isinstance(said, str):
            return module, said
        # What each module has beside what it defines is not said.
        return said.get(name) or (None if name.startswith("__") else ANOTHER)

    def compiled_gives(self, module: str, first: str):
        """Whether a `*` import of a compiled module of Python's gives a name: each class of it does, and none by the name of a builtin
        class, which is that class in all of them; nothing where it is no class's, or the interpreter says nothing of the module."""
        said = self.compiled(("named", f"{module}.{first}"))
        if isinstance(said, list):
            return not first.startswith("_")
        return False if said == ANOTHER and isinstance(self.compiled(("named", first)), list) else None

    def says_what_it_holds(self, module: str, answers: list, met: frozenset = frozenset()) -> bool:
        """Whether the names a module has are read: by the interpreter's word for one of the standard library's, by its source where
        nothing in that gives it names it does not write, and by those of the modules it takes all of."""
        if self.of_python(module, answers) and self.environment["named_stdlib_modules"].get(module) is not None or module in met:
            return True
        at = [answer["path"] for answer in answers if answer["found"] == "file"]
        if answers and not at and all(answer["found"] == "namespace" for answer in answers):
            return True
        search = [entry / (module.replace(".", "/") + ".py") for entry in self.paths]
        path = next((pathlib.Path(path) for path in [*at, *search] if pathlib.Path(path).is_file()), None)
        path = beside(path, self.environment["extension_suffixes"]) or path if path else None
        if path is None or path.suffix != ".py":
            return False
        # Read by the interpreter recorded: no other need parse its library (`lazy import`).
        if path not in SAID:
            SAID[path] = json.loads(interpreter(self.stdlib["python"], SAYS, str(path)))
        if SAID[path] is None:
            return False
        for level, taken in SAID[path]:
            base = module if path.name == "__init__.py" else module.rpartition(".")[0]
            star = absolute_module({"level": level, "module": taken}, base, True) if level else taken
            found = [answer for answer in self.found(star)]
            # One that only another platform has gives nothing.
            if (found or star in self.environment["builtin_module_names"]) and not self.says_what_it_holds(star, found, met | {module}):
                return False
        return True

    def asks(self, read, file: str, own, texts: list, whole: bool, as_written=False, lacked=False) -> tuple:
        """Whether a read names one of `texts`, or what is in one where `whole`: true, false, or why that is not known;
        and which, as the rule writes it. `lacked`: what is taken of a module of the project's own that is not found is not known,
        by whatever name (bug 0969)."""
        asked, said = self.meanings(tuple(texts), whole)[0], []
        for meaning, held in self.means(read, file, own, tuple(texts), whole, as_written):
            certain, may, other = meaning.said(held["things"], asked.sure, asked.doubted)
            said.append((meaning, held, certain if not other else set(), bool(certain) or may))
        if all(certain for _, _, certain, _ in said):
            return True, min((asked.sure[name] for _, _, certain, _ in said for name in certain), key=texts.index)
        if any(certain for _, _, certain, _ in said):
            return "which module it comes from turns on which root comes first", None
        if any(may for *_, may in said):
            whys = [meaning.why(read, file, own, as_written) for meaning, *_ in said]
            return min(filter(None, whys), default=meant.MORE), None
        gaps = [gap for _, held, *_ in said for gap in held["gaps"]]
        return self.in_a_gap(gaps, texts, whole) or lacked and self.lacked(gaps, texts) or False, None

    def lacked(self, gaps: list, texts=()):
        """Why nobody says what a name is, whatever is asked for: the module it is taken from is the project's own, and is not found
        here. It is the project's own where a file of the project is that module once its folder is given as one modules are imported
        from, and where the project has the package that would hold it. Of anyone else's nothing is said: what that hands on is
        followed nowhere, installed or not."""
        # A module of the project that is found and not read (bug 1000), or one that a call imports and does not write out: what is
        # taken of it, and the module itself only where one of the names asked for is a module's own.
        asked = [meant.plain(text) for text in texts]
        of_a_module = any(module == text for text, module in zip(asked, self.modules_of_names(asked)))
        whys = {gap.why for gap in gaps if gap.unread and (gap.last or of_a_module)}
        whys |= {self.why_its_own_is_lacked(gap) for gap in gaps if gap.lacked}
        return min((why for why in whys if why is not None), default=None)

    def why_its_own_is_lacked(self, gap):
        """`lacked`, of the module of one gap; none of one that is not the project's own."""
        module, (why, where_borne) = gap.module, gap.lacked
        path, folder = self.bears(module) or (None, None)
        if folder and not where_borne:
            # A finder or a `.pth` line may serve it, and so may the folder.
            reason, to_do = parted(why)
            return or_else(f"{reason}, though the project's `{self.from_cwd(path)}` bears the name" + (f"; {to_do}" if to_do else ""), on_its_path(folder))
        if not folder and where_borne == INSTALL_OR_CORRECT and self.has_the_package_of(module):
            # The package that would hold it is the project's, so no other provides it.
            return f"{parted(why)[0]}; generate or install the module, or correct the name"
        if folder or self.has_the_package_of(module):
            return self.why({"why": why, "where_borne": where_borne}, (path, folder) if folder else None)
        return None

    def has_the_package_of(self, module: str) -> bool:
        """Whether what would hold a module, which nothing does, is the project's: the nearest name over it that is found as more than
        folders with no Python. But a name that a module of the project's imports is not the project's for that: it hands on what
        it imports."""
        over, _, name = module.rpartition(".")
        read = [self.source_of(answer) for answer in self.found(over) if answer["found"] == "file"] if over else []
        if any(each["name"] == name for facts in read if facts for each in facts["imported"]):
            return False
        while over:
            found = [answer for answer in self.found(over) if not self.only_folders(answer)]
            if found:
                return any(place["owner"] in ("project", None) or place["paths"] for answer in found for place in self.module(answer)["places"])
            over = over.rpartition(".")[0]
        return False

    def in_a_gap(self, held: list, texts: list, whole: bool):
        """Why what is taken of a module that is not known may be one of `texts`: it may define that by another name of its own, but
        where its name settles that it does not."""
        gaps = collections.defaultdict(set)
        for gap in held:
            gaps[gap.why, gap.module, gap.missing] |= gap.parts if whole else {gap.last}
        declared = set(self.modules_of_names(sorted(self.declared & set(texts))))
        for (why, module, missing), parts in sorted(gaps.items(), key=lambda gap: gap[0]):
            wanted = [text for text in texts if text.rpartition(".")[2] in parts]
            if wanted and not (missing and self.settles(self.modules_of_names(wanted), module.partition(".")[0], declared)):
                return why
        return False

    def is_apart(self, names: list, texts: list) -> bool:
        """Whether each of some names a rule writes is known to be none of some others."""
        asked, meanings = self.meanings(tuple(texts), False)
        for name in names:
            held = [meanings[id(reading)].solve(("dotted", name)) for reading in self.readings]
            said = [meanings[id(reading)].said(each["things"], asked.sure, asked.doubted) for reading, each in zip(self.readings, held)]
            if any(certain or may for certain, may, _ in said) or self.in_a_gap([gap for each in held for gap in each["gaps"]], texts, False):
                return False
        return True

    def may_be_its_own(self, read, file: str, own) -> bool:
        """Whether a module of the project defines a class or a function by the name of a read too, here or where it is taken from."""
        return any(held["defined"] for _, held in self.means(read, file, own, (), False, False))

    def holds_a_value(self, read, file: str, own) -> bool:
        """Whether what a read gives may be a value that no name says: its own name's, that of one it is given, or that of a
        name of the project's that it takes from elsewhere. What is taken of a value is not asked."""
        return any(held["value"] for _, held in self.means(read, file, own, (), False, False))

    def catches_broadly(self, handler, facts, file: str, own):
        """Whether a handler catches every ordinary exception: true, false, or why it is not known."""
        if handler["type"] is None:
            return True
        why_not = None
        for name in handler["catches"]:
            held = "what it catches is an expression; name the exceptions in the handler itself"
            if name is not None:
                read = read_at(facts, name)
                held, _ = self.asks(read, file, own, ["Exception", "BaseException"], False)
                if held is True and self.may_be_its_own(read, file, own):
                    held = f"`{read['name']}` is given more than one value, and one of them catches broadly; name the exceptions in the handler itself"
                elif held is True:
                    return True
                elif held and read["name"] not in ("Exception", "BaseException"):
                    # One that writes the builtin's own name has named it.
                    held += "; name the exceptions in the handler itself"
                if not held and self.holds_a_value(read, file, own):
                    held = f"what `{read['name']}` holds is not read; name the exceptions in the handler itself"
            why_not = why_not or held
        return why_not or False

    def enumerations(self, named: list) -> dict:
        """Whether each class of the project is an enumeration (`YES`, `NO` or `UNKNOWN`), by its file and its place among its definitions:
        one of the standard library's, of a backport of it, or of the classes that the rule names."""
        return self.heritage((*ENUMERATIONS, *BACKPORTS, *named)).said

    def heritage(self, names: tuple, besides: tuple = ()) -> "Heritage":
        """`besides`: names whose classes are climbed from too, whether one of the project's leads to them or none does."""
        if (names, besides) not in self.climbed:
            self.climbed[names, besides] = Heritage(self, names, besides)
        return self.climbed[names, besides]

    def is_at_its_word(self, name: str) -> bool:
        """Whether nothing here holds a name, whose package the project imports: only an environment with the package says what it names."""
        return not self.longest(name) and name not in self.imported_modules and any(over in self.imported_modules for over in meant.beginnings(name))

    def no_enumeration(self, name: str) -> tuple:
        """Of a name that something here holds, what keeps the rule from being taken at its word that it is an enumeration: what it names
        in its place, why, and what to do; or that whether it names one is not known, and why. Nothing where it is known to be one."""
        _, answers = self.longest(name) or (None, [])
        if answers and {place["owner"] for place in self.module(answers[0])["places"]} == {"project"}:
            return (f"no class of a package: `{name}` is the project's own, and what that extends is read",
                    "Take it out. Where it extends an enumeration of a package that is not installed, name that one.")
        known = (*ENUMERATIONS, *BACKPORTS)
        said, why = (YES, None) if name in known else self.heritage(known, (name,)).of_a_name(name)
        if said == NO:
            return f"no enumeration: `{name}` does not extend `enum.Enum`", "Take it out: what is bound in a class under it is asked for its hint, as in any other."
        return (None, why if parted(why)[1] else or_else(why, "take it out")) if said == UNKNOWN else ()

    def module_names_of(self, file: str) -> set:
        return self.place(file, False)["names"]


# Whose a name is, the lowest first: what is of one extends nothing that is of a higher.
RANKS = ("builtin", "stdlib", "third-party", "project")
# What a base may be by a dotted name alone (`Thing.others`).
OF_A_NAME = ("named", "perhaps")
# What a name of a compiled module of Python's is that is no class.
ANOTHER = "another"
# The compiled modules that something was asked of: those that a recorded environment holds.
COMPILED = {"builtins"}
# The functions of `typing` that a class may have as a base, each with what the class extends by it.
STANDS_FOR = {f"{module}.{name}": base for module in ("typing", "typing_extensions") for name, base in (("NamedTuple", "tuple"), ("TypedDict", "dict"))}
# What a base may be: whether one of the names asked for; the classes and functions of the project's, each by its file and its place
# there, with whether it is itself asked for (`YES`, or the name that may be it); and what else.
# `open`: that it may be one of the names, and no more.
Base = collections.namedtuple("Base", "it above others open")
# Where a chain of bases breaks: the file, the line and the name there, whether of the statement that it is (`there`) or of a class
# that needs it, why, and what to name in the rule beside.
Break = collections.namedtuple("Break", "at there why name_it")


def against(others) -> list:
    """What else a base may be, but the builtin that it is where a condition does not hold: a class may be under that, and is no less
    under the rest."""
    return [other for other in others if other[0] != "perhaps"]


def is_a_value(name: str, full: str) -> str:
    return f"`{name}` is a value, and which class {'that' if name == full else f'`{full}`'} is, its source does not say"


class Heritage:
    """Whether each class of a project extends one of some names (ADR-017 rule 8, plan 1235's decisions 5 and 6), and where it is not
    known, what it waits on. A class does where some base does, whichever of the things that base may be it is; it may where some thing
    that some base may be does or may. Both are asked of the bases alone first, then by the classes found so far, until there are no
    more. What lies outside the project and extends nothing that is asked for, by whose each is, is none of it, read or not; the
    source of what may is read, a package's and Python's own (decision 2)."""

    def __init__(self, project: "Project", names: tuple, besides: tuple = ()):
        self.names, self.itself, self.compiled, either = names, {}, {}, []
        # Whose each name is, is decided where it ends: a package may hand on a class of Python's, which its source says.
        self.lowest, rank, reading = len(RANKS), RANKS.index("project"), project
        while rank < self.lowest:
            self.lowest = rank
            read = {"project": (), "third-party": ("third-party",)}.get(RANKS[rank], ("stdlib", "third-party"))
            reading = project.with_sources_of(*read)
            rank = min([rank, *(self.rank(reading, other) for name in names for other in self.ends(reading, name)[1])])
        self.project, certain = (project := reading), []
        for name in names:
            ours, others = self.ends(project, name)
            for said in map(project.compiled, others):
                if isinstance(said, list):
                    self.compiled[said[0]] = YES if not ours and len(others) == 1 else self.compiled.get(said[0], name)
            for each in self.places(ours):
                self.itself[each] = YES if not others and len(ours) == 1 else self.itself.get(each, name)
            certain.append(self.places(ours) if not others and len(self.places(ours)) == 1 else set())
            either += [[self.places({each}) for each in sorted(ours)]] if not others and len(ours) > 1 else []
        self.bases, waiting = {}, [(path, at) for path, facts in project.facts_by_file.items() if project.inside(pathlib.Path(path), project.real) is not None
                                   for at in range(len(facts["defs"]))]
        waiting += [each for name in besides for each in self.places(self.ends(project, name)[0])]
        while waiting:
            path, at = below = waiting.pop()
            each = project.read_at_path(path)["defs"][at]
            if below in self.bases or each["kind"] != "class":
                continue
            self.bases[below] = self.bases_of(below, names)
            # And each class of a package's that one of them may be.
            waiting += [above for base in filter(None, self.bases[below][2]) for above, _ in base.above if not self.is_ours(above[0])]
        self.over = set.intersection(*map(self.over_of, certain))
        # A name that is one of several classes: whoever is under each of them is under it, whichever it is.
        does, may = {each for ends in either for each in set.intersection(*map(self.under, ends))}, set()
        while more := {each for each, (_, _, bases) in self.bases.items() if any(base and self.does(base, does) for base in bases)} - does:
            does |= more
        while more := {each for each, (_, _, bases) in self.bases.items() if any(not base or self.may(base, may) for base in bases)} - self.over - may:
            may |= more
        self.said = {each: YES if each in does else UNKNOWN if each in may else NO for each in self.bases}

    def bases_of(self, below: tuple, names: tuple) -> tuple:
        """The file of a class, as a read in it is asked of; the module's name; and what each base may be, asked for `names`."""
        (path, at), project = below, self.project
        file = str(project.root / project.kept.get(path, [project.inside(pathlib.Path(path), project.real)])[0]) if self.is_ours(path) else path
        (own, _), facts = module_name(pathlib.Path(file), project.roots), project.read_at_path(path)
        return file, own, [base and self.of_a_base(read_at(facts, base), file, own, below, names) for base in facts["defs"][at].get("base_names") or ()]

    def of_a_name(self, name: str) -> tuple:
        """Whether the class that a name is, which was climbed from, is one of those asked for or extends one, and where that is not
        known, why."""
        (asked, meanings), nowhere = self.project.meanings(self.names, False, tells=True), ("", 0, "")
        held = [(meaning, meaning.solve(("dotted", name))) for meaning in meanings.values()]
        each = [meaning.it_or_ours(meant["things"], asked.sure, asked.doubted) for meaning, meant in held]
        ours, others = self.places({found for _, defined, *_ in each for found in defined}), {told for _, _, others, *_ in each for told in others}
        base = Base(any(it for it, *_ in each), {(place, self.itself.get(place)) for place in ours}, others, any(only for *_, only in each))
        does = {place for place, said in self.said.items() if said == YES}
        may = does | {place for place, said in self.said.items() if said == UNKNOWN}
        if self.does(base, does) or not self.may(base, may):
            return YES if self.does(base, does) else NO, None
        breaks = [broken for start in ours if self.said.get(start) == UNKNOWN for broken in self.breaks(start, nowhere)]
        breaks += [self.broken(other, held, f"`{name}`", nowhere) for other in others if self.beside(other) == UNKNOWN]
        whys = [broken.why for broken in sorted(breaks, key=lambda broken: (broken.there, broken.why))]
        return UNKNOWN, (whys or [f"`{name}` may be more than one thing, and not each of them extends `enum.Enum`"])[0]

    @staticmethod
    def ends(project: "Project", name: str) -> tuple:
        """Where a name that the rule writes ends: the definitions that it may be, and what else."""
        ours, others = set(), set()
        for meaning in project.meanings((), False, tells=True)[1].values():
            _, found, told, untold, _ = meaning.it_or_ours(meaning.solve(("dotted", name))["things"], {}, {})
            ours, others = ours | found, others | told | ({("local", name, "")} if untold and not told else set())
        return ours, others

    def is_ours(self, path: str) -> bool:
        """Whether a file is the project's own, so that a finding may stand there."""
        place = self.project.place(path, False)
        return place["owner"] == "project" or bool(place["paths"])

    def over_of(self, named: set) -> set:
        """What the one class that a name is for certain is, and is under for certain: classes, and what else a base is. None of that
        extends the class. What a value is, is certain where one assignment binds it: with two, one may be made of the class."""
        over, waiting = set(), [*named]
        while waiting:
            if (each := waiting.pop()) in over:
                continue
            over.add(each)
            for _, above, others, _ in filter(None, self.bases_of(each, ())[2]):
                if len(above) + len(others) != 1:
                    continue
                waiting += [place for place, _ in above]
                over |= {other for other in others if other[0] == "named" or other[0] == "of" and self.is_bound_once(*other[1:3])}
        return over

    def is_bound_once(self, path: str, name: str) -> bool:
        return sum(given["qualname"] == name for given in self.project.read_at_path(os.path.realpath(path))["variables"]) == 1

    def under(self, end: set) -> set:
        """The classes that are under one of the project's for certain, by what their bases are whatever a rule asks for."""
        out = set()
        bases = {(path, at): [self.held(read_at(self.project.read_at_path(path), base), file, own, ()) for base in self.project.read_at_path(path)["defs"][at]["base_names"] if base]
                 for (path, at), (file, own, _) in self.bases.items()}
        while more := {each for each, above in bases.items() if any(ours and not against(others) and ours <= end | out for _, ours, others, _ in above)} - out:
            out |= more
        return out

    def does(self, base: Base, does: set) -> bool:
        above = [said == YES for said in map(self.beside, against(base.others)) if said] + [each in does or itself == YES for each, itself in base.above]
        return bool(base.it or above) and not base.open and all(above)

    def may(self, base: Base, may: set) -> bool:
        return base.it or any(self.beside(other) in (YES, UNKNOWN) for other in base.others) or any(each in may or bool(itself) for each, itself in base.above)

    def beside(self, other: tuple):
        """Whether a class extends one that is asked for by something that no statement defines; `None` where that is no class."""
        said = self.project.compiled(other)
        if said == ANOTHER:
            return None
        if isinstance(said, list):
            asked = {self.compiled[each] for each in said if each in self.compiled}
            return YES if YES in asked else UNKNOWN if asked else NO
        return UNKNOWN if self.leads(other) else NO

    def leads(self, other: tuple) -> bool:
        """Whether something that no source says more of may extend one that is asked for."""
        return self.rank(self.project, other) >= self.lowest and other not in self.over

    @staticmethod
    def rank(project: "Project", other: tuple) -> int:
        if other[0] not in OF_A_NAME:
            return RANKS.index("project")
        name = other[1]
        if name != plain(name) or name in project.environment["builtin_names"]:
            return RANKS.index("builtin")
        # A class is no module, so what may be one is the name over it.
        for module in meant.beginnings(name.rpartition(".")[0] or name):
            found = next((answer for answer in project.found(module) if not project.only_folders(answer)), None)
            if found:
                owners = {place["owner"] for place in project.module(found)["places"]} or {"stdlib"}
                return RANKS.index(owners.pop() if len(owners) == 1 and None not in owners else "project")
            if project.known_to_python(module):
                return RANKS.index("stdlib")
            if project.why_declined(module, project.readings[0].finds):
                return RANKS.index("project")
        # Of a package that is not installed, but where something of the project's bears its name.
        return RANKS.index("project" if project.bears(name) else "third-party")

    def name_at(self, path: str, place: int) -> str:
        return self.project.read_at_path(path)["defs"][place]["qualname"]

    def places(self, ours) -> set:
        """Each definition that some names of files may be: its file, and its place there."""
        return {(os.path.realpath(path), at) for path, name in ours for at, each in enumerate(self.project.read_at_path(path)["defs"])
                if each["qualname"] == name}

    def of_a_base(self, read, file: str, own, below: tuple, names: tuple) -> Base:
        """What a base of the class `below` may be. The class itself is none of its own bases, so that of `class Order(Order)` those
        above it are meant; and where the rule asks for `Order`, that is no name of theirs."""
        name = self.name_at(*below)
        its_own = lambda each: each[0] == below[0] and self.name_at(*each) == name  # noqa: E731
        one, ours, others, is_open = self.held(read, file, own, names)
        if below in self.itself:
            of_no_name = self.held(read, file, own, ())
            if below in of_no_name[1]:
                one, ours, others, is_open = of_no_name
        above = {(each, None if its_own(each) else self.itself.get(each)) for each in ours if not its_own(each) or each < below}
        # `class Point(NamedTuple)` extends `tuple`, and what the function is called no class does.
        for each, itself in [*above]:
            stands_for = STANDS_FOR.get(f"{self.project.by_the_path(each[0])[0]}.{self.name_at(*each)}")
            if stands_for and itself is None:
                above, others = above - {(each, itself)}, others | {("named", stands_for)}
        return Base(one, above, others, is_open)

    def held(self, read, file: str, own, names: tuple) -> tuple:
        """Whether a read may be one of some names, the definitions that it may be, what else, and whether nothing says more of it."""
        asked, one, ours, others, unsaid, is_open = self.project.meanings(names, False, tells=True)[0], False, set(), set(), False, False
        for meaning, held in self.project.means(read, file, own, names, False, False, tells=True):
            it, found, told, untold, only = meaning.it_or_ours(held["things"], asked.sure, asked.doubted)
            one, ours, others, unsaid, is_open = one or it, ours | self.places(found), others | told, unsaid or untold, is_open or only
        return one, ours, others or ({("local", read["name"], "")} if unsaid else set()), is_open

    # What it waits on.

    def breaks(self, start: tuple, needed_by=None) -> list:
        """What leaves it not known whether a class extends one of the names: at it, and at each class above it that is not known."""
        out, met, todo = set(), set(), [(start, needed_by, None)]
        while todo:
            each, needed_by, name_it = todo.pop()
            if self.said[each] == UNKNOWN and each not in met:
                met.add(each)
                todo += self.breaks_at(each, needed_by, name_it, out)
        return sorted(out, key=lambda broken: (pathlib.Path(broken.at[0]).parts, broken.at[1:], broken.there, broken.why, broken.name_it or ""))

    def breaks_at(self, below: tuple, needed_by, name_it, out: set) -> list:
        """What breaks at a class, and the classes above it where the chain does; `needed_by`: the last class of the project's on the
        way, where what breaks at one of a package's is said; `name_it`: its base on that way, by the name that says it whole."""
        path, at = below
        (file, own, bases), facts = self.bases[below], self.project.read_at_path(path)
        element, waits = facts["defs"][at], []
        is_ours, module = self.is_ours(path), None if self.is_ours(path) else self.project.by_the_path(path)[0]
        here = (path, element["line"], element["qualname"]) if is_ours else needed_by
        # Its base, as a reason calls it.
        base_of = lambda written: f"the base `{written}` of `{module}.{element['qualname']}`" if module else f"its base `{written}`"  # noqa: E731
        does = {each for each, said in self.said.items() if said == YES}
        may = does | {each for each, said in self.said.items() if said == UNKNOWN}
        for base, written, name in zip(bases, element["bases"], element["base_names"]):
            if not base:
                out.add(Break(here, is_ours, f"{base_of(written)} is no name", None))
                continue
            if self.does(base, does) or not self.may(base, may):
                continue
            read = read_at(facts, name)
            name_it = self.in_whole(read, file, own) if is_ours else name_it
            held = self.project.means(read, file, own, self.names, False, False)
            unsaid = [other for other in base.others if not isinstance(self.project.compiled(other), list) and self.beside(other) == UNKNOWN]
            leading = [self.broken(other, held, base_of(read["name"]), here) for other in unsaid]
            unknown = [each for each, _ in base.above if self.said.get(each) == UNKNOWN]
            if not leading and not unknown:
                it = base_of(read["name"])
                perhaps = [(itself, it) for each, itself in sorted(base.above, key=lambda above: above[0]) if itself not in (None, YES)]
                of_python = [said for said in map(self.project.compiled, sorted(base.others)) if isinstance(said, list)]
                # Of a class of Python's, what it extends too: no statement above it says that.
                perhaps += [(self.compiled[name], f"`{name}`, which {it} extends" if at else it) for each in of_python for at, name in enumerate(each)
                            if self.compiled.get(name, YES) != YES]
                whys = [why for meaning, _ in held for why in [meaning.why(read, file, own, False, True)] if why]
                why = min(whys, default=f"`{perhaps[0][0]}`, which the rule names, may be {perhaps[0][1]}, and may be another" if perhaps else
                          f"{it} is defined more than once, and not each of them does")
                out.add(Break(here, False, why, name_it))
            out.update(leading)
            waits += [(each, here, name_it) for each in sorted(unknown, key=lambda each: (pathlib.Path(each[0]).parts, self.name_at(*each), each[1]))]
        return waits

    def in_whole(self, read, file: str, own):
        """The dotted name of a base that a rule can name for it: what an import or a builtin says, where that is each thing the base is."""
        name = read["qualified"]
        ours, others = self.ends(self.project, name) if name else (set(), set())
        return name if name and self.held(read, file, own, ())[1:3] == (self.places(ours), others) else None

    def called(self, each: tuple) -> str:
        """A class, by the name that finds it."""
        return ".".join(filter(None, [self.bases[each][1], self.name_at(*each)]))

    def why_no_source(self, name: str):
        """Why the module that a name lies in, which is found, says nothing of it."""
        said = self.project.compiled(("named", name))
        if isinstance(said, tuple):
            return f"this Python cannot import `{said[0]}` ({said[1]})"
        for module in meant.beginnings(name)[1:]:
            found = self.project.readings[0].known(module)
            if found.get("found") in ("builtin", "frozen"):
                return f"`{module}` is compiled into Python, and has no source"
            if found.get("found") == "file":
                return f"`{module}` is a source that is not read" if found["path"].endswith(".py") else f"`{module}` is compiled, and has no source"
            if found.get("found") == "stdlib" or self.project.known_to_python(module):
                return f"`{module}` is Python's own, and no folder of its path has the source"
        return None

    def broken(self, other: tuple, held: list, base: str, here: tuple) -> Break:
        """The break that something else that a base may be is; `base`: the base, as a reason calls it."""
        if other == meant.TOO_MANY:
            return Break(here, False, f"{base} may be one of more than {meant.TOLD} things", None)
        kind, name = other[0], other[1]
        # What an import of the module says, where that is not found, or is past the top-level package.
        def why_not_found(name: str):
            gaps = [gap for _, each in held for gap in each["gaps"] if gap.module in ("", *meant.beginnings(name))]
            return min(((self.project.why_its_own_is_lacked(gap) if gap.lacked else None) or gap.why for gap in gaps), default=None)
        if kind in (*OF_A_NAME, "unread"):
            why = why_not_found(name)
            if why and kind != "unread" and not parted(why)[1] and RANKS[self.rank(self.project, other)] == "third-party":
                why = or_else(why, "install the package that holds it in this environment")
            why = why or (self.why_no_source(name) if kind != "unread" else None)
            if kind == "unread":
                return Break(here, False, f"a base is not read: {why}" if why else f"a base of `{name}` is not read", None)
            return Break(here, False, f"what `{name}` extends is not read" + (f": {why}" if why else ""), name)
        taken = other[-1]
        if kind == "local":
            return Break(here, False, is_a_value(name, ".".join(filter(None, [name, taken]))), None)
        path, name, module = os.path.realpath(name), other[2], self.project.name_of(name) or self.project.by_the_path(name)[0]
        shown = f"{module}.{name}" if module else name
        full = ".".join(filter(None, [shown, taken]))
        for given in self.project.read_at_path(path)["variables"]:
            if given["first"] and given["qualname"] == name:
                there = self.is_ours(path)
                return Break((path, given["line"], name) if there else here, there, is_a_value(shown, full), full if module else None)
        why = why_not_found(full)
        return Break(here, False, f"what `{full}` extends is not read: {why}" if why else f"no statement that is read says what `{full}` is", None)

    def causes(self, start: tuple, first: dict, selects: bool = True) -> list:
        """A cause for each, told where it is, and where no statement is it, at the class that first needs it, by what to do for
        that. A rule that asks it of the classes, and does not select them by it, would pass by a name of what is not read whatever is under that."""
        listed, out = or_listed(self.names), []
        for broken in self.breaks(start):
            (path, line, name), _, _, name_it = broken if broken.there else first.setdefault(broken.why, broken)
            said = f"whether a class extends {listed} is not known: {broken.why}"
            if name_it and selects:
                said = or_else(said, f"name `{name_it}` too, and each class under it is selected")
            said = or_else(said, "leave the classes that wait on it out with `doNotResideIn(…)`")
            shown = self.project.kept.get(path, [self.project.inside(pathlib.Path(path), self.project.real)])[0]
            out.append({"file": self.project.from_cwd(shown), "element": name, "line": line, "message": said})
        return out


# The scopes that run where they stand: a comprehension's and a generator expression's.
IN_PLACE = {"genexpr", "listcomp", "setcomp", "dictcomp"}


def in_a_function(top: dict, path: str) -> bool:
    """Whether every scope a path may be (`top/outer/inner`) lies in a function or a lambda."""
    at = [(top, False)]
    for name in path.split("/")[1:]:
        at = [(inner, later or inner["kind"] == "function" and inner["name"].strip("<>") not in IN_PLACE)
              for scope, later in at for inner in scope["children"] if inner["name"] == name]
    return bool(at) and all(later for _, later in at)


def listed_lazily(facts: dict, line: int) -> set:
    """What `__lazy_modules__` holds at a line, as the module's statements above it say; nothing where one is not read."""
    held = set()
    for change in facts["lazy_modules"]:
        if change["line"] >= line:
            break
        if change["op"] == "other" or change["names"] is None:
            return set()
        held = set(change["names"]) | (set() if change["op"] == "=" else held)
    return held


# The file nobody can name: what may import any module leads to it, and it to each.
ANY = "any"


def taken_instead(package: str, module: dict) -> str:
    """What an import may take in place of a package's module of the name."""
    return f"`{package}` may bind that name to something else than its module `{module['module']}`"


class Cycles:
    """`beFreeOfCycles`, over the files of a project, each by its real path: what each of their imports depends on, by
    the readings above, which Python's own run of each is compared with (`ran_as_found`)."""

    def __init__(self, project: Project):
        self.project, self.nodes, self.at = project, {}, {}

    def built(self, reads: dict, deferred: bool, minor: tuple) -> "Cycles":
        """It with the project's files read: what each leads to."""
        project = self.project
        self.reads, self.deferred, self.minor = reads, deferred, minor
        # A file of several paths is named by the first, folder by folder: `lib/util.py` before `lib.py`.
        for path in sorted(project.kept_files, key=lambda path: path.split("/")):
            self.file(str(project.root / path), path)
        todo = [each for node in self.nodes.values() for link in node["links"] for way in link["ways"] for each in way]
        while todo:
            real = todo.pop()
            if real not in self.nodes:
                # Not kept by the walk, and imported: read all the same.
                self.file(self.at[real], None)
                todo += [each for link in self.nodes[real]["links"] for way in link["ways"] for each in way]
        self.to = {real: set().union(*(set.intersection(*link["ways"]) for link in node["links"] if link["ways"])) for real, node in self.nodes.items()}
        self.may = {real: {each for link in node["links"] for way in link["ways"] for each in way}
                    | ({ANY} if node["unread"] or any(link["any"] for link in node["links"]) else set()) for real, node in self.nodes.items()}
        self.may[ANY] = {real for real, node in self.nodes.items() if node["importable"]}
        self.back, self.may_back = turned(self.to), turned(self.may)
        return self

    def code(self, place: dict) -> str:
        """The file a place is read by: the source beside an extension."""
        source = beside(pathlib.Path(place["file"]), self.project.environment["extension_suffixes"])
        real = str(source) if source else place["file"]
        at = self.project.root / place["paths"][0] if place["paths"] else pathlib.Path(real)
        self.at.setdefault(real, str(beside(at, self.project.environment["extension_suffixes"]) or at))
        return real

    def file(self, path: str, kept) -> None:
        project = self.project
        place = project.place(path, False)
        real = self.code(place) if kept is None else place["file"]
        shown = project.from_cwd(place["paths"][0]) if place["paths"] else str(pathlib.Path(real).relative_to(project.cwd))
        node = self.nodes.setdefault(real, {"links": [], "unread": None, "importable": bool(place["names"]), "path": shown})
        own, _ = module_name(pathlib.Path(path), project.roots)
        at = project.from_cwd(kept) if kept else shown
        facts = project.facts_by_file.get(real)
        if facts is None:
            if real.endswith(".py"):
                said = no_facts(at, kept, self.reads[path])
                node["unread"] = {"file": at, "element": own or at, "line": said["line"], "message": said["message"]}
            return
        rows = [(None, row) for row in facts["imports"] if row["level"] or row["module"] != "__future__"]
        for read, row in [*rows, *project.by_name(path, facts, own)]:
            # What is imported for type checking alone never runs.
            if row and row["type_checking"]:
                continue
            later = True if row and "by_pytest" in row else in_a_function(facts["scopes"], read["scope"]) if read else row["function"] or row["lazy"] or self.lazy(facts, row, own, path)
            if later and self.deferred:
                continue
            line = read["line"] if read else row["line"]
            link = {"file": at, "element": own or at, "line": line, "later": later}
            if row is None:
                link |= {"ways": [set()], "any": True, "written": as_called(read),
                         "why": f"what `{as_called(read)}` imports is not known: {UNWRITTEN}, and a cycle goes through every "
                                "module of the project, the rule's or not; write an import statement"
                                + (", or ask with `beFreeOfCycles({ ignoring: 'deferred-imports' })`, which leaves out every import made in a function" if later else
                                   "; where it cannot be one, make it in a function, whose imports this rule leaves out" if self.deferred else
                                   "; where it cannot be one, make it in a function, and ask with `beFreeOfCycles({ ignoring: 'deferred-imports' })`, which leaves out every "
                                   "import made in one")}
            else:
                link |= {"written": as_written(row)} | self.depends(row, path, own)
            if link["any"] or any(link["ways"]):
                node["links"].append(link)
        self.reads_through(node, facts, path, own, at)

    def reads_through(self, node: dict, facts: dict, path: str, own, at: str) -> None:
        """The links that the file's reads make (bug 0979): a read of a name through an import counts as an import of what it reads, made
        where the read stands. What an import statement of the file leads to already, or an earlier read, is not said twice: but one that
        a function makes has led nowhere yet when a read outside every function is made."""
        for read, later, doubt, rows in self.through_imports(facts, path, own):
            before = [link for link in node["links"] if later or not link["later"]]
            led = {each for link in before if link["ways"] for each in set.intersection(*link["ways"])}
            perhaps, anywhere = {each for link in before for way in link["ways"] for each in way}, any(link["any"] for link in before)
            written, ways, any_, why = as_called(read), [set()], False, None
            for row in rows:
                found = self.depends(row, path, own)
                doubt = doubt or found["why"] and (read["line"], self.of_the_read(found["why"], written))
                # What the file is led to already is no way of the read's own.
                each = [way - led for way in found["ways"]]
                if not found["any"] and not any(each):
                    continue
                each += [set()] if doubt else []
                ways, any_, why = [way | other for way in ways for other in each], any_ or found["any"], why or doubt
            ways = [way for nth, way in enumerate(ways) if way not in ways[:nth]]
            sure, may = set.intersection(*ways), set().union(*ways)
            if sure <= led and may <= perhaps and (anywhere or not any_):
                continue
            line, why = why or (read["line"], None)
            node["links"].append({"file": at, "element": own or at, "line": read["line"], "later": later, "written": written, "read": True,
                                  "ways": ways, "any": any_, "why": why, "why_at": line})

    def through_imports(self, facts: dict, path: str, own):
        """Each read of a name through an import: the read, whether it is made in a function, why what the name is is not known, with the line
        that says it, and the imports the read counts as."""
        project, package = self.project, path.endswith("/__init__.py")
        # What the file's own statements load, each by its name: the module, each package over it, and what a `from` import takes of it; with the
        # places in the file where that has been done for certain. And where a read of the name each binds starts from: the module, and what of
        # it the name is; and all that each loads.
        loaded, takes, bases, gives = collections.defaultdict(list), collections.defaultdict(list), {}, {}
        for index, row in enumerate(facts["imports"]):
            module = absolute_module(project.located(row, path, own), own, package)
            if module is None or row["type_checking"] or row["module"] == "__future__" and not row["level"]:
                continue
            for n in range(1, module.count(".") + 2):
                loaded[".".join(module.split(".")[:n])].extend(facts["made"][index])
            takes[f"{module}.{row['name']}"].extend(facts["made"][index])
            gives[index] = {f"{module}.{row['name']}", *(".".join(module.split(".")[:n]) for n in range(1, module.count(".") + 2))}
            if row["name"] != "*":
                bases[index] = (module, (row["name"],)) if row["name"] else (module if row["asname"] else module.partition(".")[0], ())
        typing, itself = set(facts.get("typing_reads", ())), own or project.by_the_path(path)[0]
        for index, read in enumerate(facts["references"]):
            function = in_a_function(facts["scopes"], read["scope"])
            # An annotation that Python never evaluates reads nothing, nor does what stands under `if TYPE_CHECKING:`.
            if index in typing or read["lookup"] is None or self.deferred and function:
                continue
            of = sorted({bases[each] for each in read["imports"] if each in bases and self.of_the_project(bases[each][0].partition(".")[0])})
            has = [{name for name, places in names.items() if any(start <= [read["line"], read["col"]] < end for start, end in places)} for names in (loaded, takes)]
            rows = []
            for base, taken in of:
                # The read goes by one of the imports that give its name so, and that one has been made then, wherever it stands.
                given = set.intersection(*(gives[each] for each in read["imports"] if bases.get(each) == (base, taken)))
                rows += self.taken(base, [*taken, *read["parts"][1:]], [has[0] | given, has[1]], itself, read, function, path, own)
            if not rows:
                continue
            doubt, written = None, as_called(read)
            # A name that the module gives another value too may be that one.
            if read.get("aliases") or read.get("opaque") or read.get("value"):
                doubt = (read["line"], f"what `{written}` reads is not known: this module gives `{read['parts'][0]}` another value too; "
                                       "give that a name of its own")
            # A read starts from what its import gives: where that is not known, nor is what is read, and the cause is the import's.
            for each in read["imports"]:
                if doubt is None and each in bases:
                    row = facts["imports"][each]
                    why = self.depends(row, path, own)["why"]
                    doubt = why and (row["line"], why)
            yield read, function, doubt, rows

    def taken(self, at: str, names: list, statements: list, itself, read: dict, function: bool, path: str, own):
        """Each import that a read of `names`, one after another from the module `at`, counts as. A name of a module is that module's; a
        module of a package is that module, and the package's too where no statement of the file has loaded it by then: it has to be there."""
        for name in names:
            to = f"{at}.{name}"
            row = {"line": read["line"], "kind": "from", "module": at, "level": 0, "name": name, "asname": None, "lazy": False, "eager": True,
                   "type_checking": False, "try_import_error": False, "function": function, "call": as_called(read)}
            others = [named["others"][0] for named in self.project.every_thing(row, path, own) if named["others"]]
            is_module = any("places" in other and other.get("takes") != "bound" for other in others)
            # `import a.b` leaves `a` with its `b`; `from a import b` may take what `a` binds by that name, and load no module.
            is_loaded = to in statements[0] or to in statements[1] and all(other.get("takes", "either") != "either" for other in others)
            if not is_module or not is_loaded:
                yield {**row, "kind": "import", "name": None}
            if not is_module:
                return
            if not is_loaded or f"{itself}.".startswith(f"{to}."):
                yield row
            at = to

    @staticmethod
    def of_the_read(why, written: str):
        """Why what an import names is not known, said of the read that counts as it. An import of the package would be one more of what
        is asked too early, so the read's own way out is a `from` import of what it reads, which asks the module and no package over it."""
        opening, _, rest = why.partition(f"what `{written}` imports is not known: ")
        rest = re.sub(r"; import the module as `([^`]*)`, or give", r"; write `from \1 import …` for what it takes of that, or give", rest)
        return f"{opening}what `{written}` reads is not known: {rest}"

    def of_the_project(self, top: str) -> bool:
        """Whether some module of that first name may be the project's."""
        tops = self.project.tops
        if top not in tops:
            tops[top] = any(place["owner"] in ("project", None) or place["paths"] for answer in self.project.found(top) for place in self.project.module(answer)["places"])
        return tops[top]

    def lazy(self, facts: dict, row: dict, own, path: str) -> bool:
        if self.minor < (3, 15) or row["eager"]:
            return False
        return absolute_module(self.project.located(row, path, own), own, path.endswith("/__init__.py")) in listed_lazily(facts, row["line"])

    def depends(self, row: dict, file: str, own) -> dict:
        """The files an import depends on, in each way it can be read; whether it may be any; and why that is not known."""
        every, written = self.project.every_thing(row, file, own), as_written(row)
        ways, any_, whys = [], False, []
        for named in every:
            each, may_be_any, doubt = self.one(named, row["name"] == "*", file, written)
            for way in each:
                # One file by two names is one way.
                ways += [way] if way not in ways else []
            any_ = any_ or may_be_any
            whys.append(doubt)
        # Where one order reads it as known and another does not (bug 0790), or each has a reason of its own (bug 0927), which root comes first decides.
        why = whys[0] if len(set(whys)) == 1 and whys[0] else f"what `{written}` imports is not known: {self.project.turns_on_the_roots(every)}"
        return {"ways": ways, "any": any_, "why": why if any_ or len(ways) > 1 else None}

    def one(self, named: dict, star: bool, file: str, written: str) -> tuple:
        """What an import depends on under one order of the roots."""
        module, others = named["module"], named["others"]
        plain = "places" in module and not module["package"] and not module["namespace"]
        sure, ways, any_, why = set(), [], False, None
        # The submodule, or what the package binds by its name: one of them, and which is not known.
        either = not star and any("places" in other and other.get("takes", "either") == "either" for other in others)
        for thing in [*others, module]:
            if thing is module and (named["alone"] or not star and others and others[0].get("takes") == "served") or thing.get("takes") == "bound" or "unplaced" in thing and thing is not module and plain:
                continue
            files, may_be_any, none_too = self.files(thing, file)
            any_ = any_ or may_be_any
            # A module a `*` import takes by its name where the package may bind that name to something else: it, or none of it.
            bound_instead = star and "places" in thing and thing.get("takes") == "either"
            known = "places" in thing and not thing["replaced"] and not thing["rivals"]
            if thing is module:
                instead = either or any("perhaps" in other and self.files(other, file)[0] for other in others)
                known = known and not instead
            else:
                known = known and thing.get("takes", "either") in ("submodule", "served")
            if either and module.get("package") and "places" in thing:
                # The package or its module: the one is a way where the other is none of the project's files.
                ways.append(files)
            elif known or not files:
                sure |= files
            else:
                ways += [{each} for each in sorted(files)] + ([set()] if none_too or bound_instead else [])
            own_doubt = "places" not in thing or thing["replaced"] or thing["rivals"] or any(place["behind"] or place["unread"] for place in thing["places"])
            binds_instead = either and module.get("package") or bound_instead
            if why is None and (files and not known or may_be_any) and (own_doubt or binds_instead):
                first = thing if bound_instead else others[0] if others else {}
                why = (f"what `{written}` imports is not known: {taken_instead(module['module'], first)}; import the module as `{first['module']}`, or give one of them another name"
                       if binds_instead and "places" in thing else f"what `{written}` imports is not known: {self.why(thing, file)}")
        # Each package run on the way, whichever of the two is taken.
        for thing in named.get("runs", ()):
            files, may_be_any, none_too = self.files(thing, file)
            any_ = any_ or may_be_any
            if files and (thing["replaced"] or thing["rivals"]):
                ways += [{each} for each in sorted(files)] + ([set()] if none_too else [])
            else:
                sure |= files
            if why is None and (may_be_any or files and (thing["replaced"] or thing["rivals"])):
                why = f"what `{written}` imports is not known: {self.why(thing, file)}"
        return [way | sure for way in ways or [set()]], any_, why

    def why(self, thing: dict, file: str) -> str:
        """Why a thing is not known. An import that nothing holds leads to no file of the project unless one bears its name, so what
        bears it is named: what has its first part, or, where a folder of the path holds that, the file that has the whole. A relative
        import is of the package its file is in, whatever other root is given."""
        names, project = thing.get("unplaced") or [], self.project
        whole = ((place["paths"][0], project.root_for(place["paths"][0], name, name)) for name in names for place in project.bearing(name, file, []))
        return project.why(thing, project.bears(names[0]) or next(whole, None) if names and thing["missing"] else None)

    def files(self, thing: dict, file: str) -> tuple:
        """The project's files a thing is, or may be; whether it may be any; and whether it may be none of those."""
        project = self.project
        if "may" in thing:
            places, any_, none_too = [place for each in thing["may"] for place in each["places"]], False, True
        elif "perhaps" in thing:
            places = project.bearing(thing["perhaps"], *thing["in"])
            if thing.get("sets"):
                places = places + self.tail(thing["perhaps"].rpartition(".")[2] if thing["owner"] == "project" else thing["perhaps"])
            any_, none_too = False, thing["owner"] != "project"
        elif "unplaced" in thing:
            places, any_ = self.missing(thing["unplaced"], file)
            none_too = True
        else:
            places, any_, none_too = [*thing["rivals"], *([] if thing["namespace"] else thing["places"])], False, bool(thing["rivals"])
            if thing["replaced"]:
                places = places + self.tail(thing["module"][len(thing["replaced"]) + 1:])
        hidden = [place for place in places if place["behind"] or place["unread"]]
        return {self.code(place) for place in places if place not in hidden and (place["owner"] == "project" or place["paths"])}, any_ or bool(hidden), none_too

    def tail(self, name: str) -> list:
        """The project's files that would have a name under some folder over them."""
        return [self.project.place(str(self.project.root / path), False) for path in self.project.by_tail.get(name.replace(".", "/"), ())]

    def missing(self, names: list, file: str) -> tuple:
        """The project's files a module nobody finds may be, and whether it may be one that is not there or not read."""
        project = self.project
        if not names or names[0].partition(".")[0] == "__main__":
            return [], True
        places = [place for name in names for place in project.bearing(name, file, []) + self.left_out(name)]
        parts = names[0].split(".")
        for n in range(len(parts), 0, -1):
            over = ".".join(parts[:n])
            found = [answer for answer in project.found(over) if not project.only_folders(answer)]
            if found:
                holds = [answer for answer in found if answer["found"] == "namespace" or answer["found"] == "file" and answer["package"]]
                return places, any(place["owner"] in ("project", None) or place["paths"] for answer in holds for place in project.module(answer)["places"])
            if project.known_to_python(over):
                return places, False
            if n < len(parts) and project.bearing(over, file, []):
                return places, True
        # A build may give a folder another name: what that folder imports by it is its own.
        for inside in (name.partition(".")[2].replace(".", "/") for name in names if "." in name):
            for path in project.by_tail.get(inside, ()):
                folder = project.root / path.removesuffix(".py").removesuffix("/__init__")[:-len(inside)].rstrip("/")
                if pathlib.Path(file).is_relative_to(folder) and folder not in [*project.roots, *self.anchors] and not project.place(str(folder), True)["names"] & project.imported_modules:
                    places.append(project.place(str(project.root / path), False))
        return places, False

    @functools.cached_property
    def written(self) -> list:
        """Each import of the files the walk kept, with its file."""
        files = [self.project.root / path for path in sorted(self.project.kept_files)]
        return [(file, row) for file in files for row in (self.project.facts_by_file.get(os.path.realpath(file)) or {"imports": []})["imports"]]

    @functools.cached_property
    def anchors(self) -> set:
        """Each folder that a relative import of the project is of."""
        return {file.parents[row["level"] - 1] for file, row in self.written if row["level"]}

    def left_out(self, name: str) -> list:
        """The Python files of the project's folder the walk did not keep, but for a venv's, that would have a name under
        some folder that is no package."""
        project, out = self.project, []
        tail = name.replace(".", "/")
        for path in project.not_kept:
            module = path.removesuffix(".py").removesuffix("/__init__")
            root = module[:len(module) - len(tail)]
            if module.endswith(tail) and root[-1:] in ("", "/") and not (project.root / root / "__init__.py").is_file():
                out.append(project.place(str(project.root / path), False))
        return out

    def judge(self, path: str, at: str):
        """What is found of the file kept at `path`, written `at`: each import's place, what is said, whether it is a cause."""
        real = self.project.place(path, False)["file"]
        node, back, open_ = self.nodes[real], closure(self.back, real) - {real}, False
        open_ = node["unread"] is not None
        for link in node["links"]:
            if link["file"] != at:
                continue
            to = self.leads_back(link, back)
            if to:
                yield link, self.cycle(real, link, to), False
            else:
                open_ = open_ or self.may_lead_back(real, link)
        if not open_:
            return
        # What leaves it open: what is not known of each file it leads to for certain, and may be on a way back.
        around = self.around(real)
        near = {real} | closure({each: to & around for each, to in self.to.items()}, real)
        doubts = [(each, link) for each in sorted(near & around) for link in self.nodes[each]["links"] if link["why"] and self.may_lead_back(each, link)]
        open_ = [link for each, link in doubts if not self.leads_back(link, closure(self.back, each) - {each})]
        unread = [self.nodes[each]["unread"] for each in sorted(near & around) if self.nodes[each]["unread"]]
        # Where each leads back to its own module whichever way it is read, that is not to say it leads back to this one.
        for link in open_ or ([] if unread else [link for _, link in doubts]):
            # Of a read that starts from an import that is not known, it is the import that is not.
            yield {**link, "line": link.get("why_at", link["line"])}, link["why"], True
        for at in unread:
            yield at, at["message"], True

    def leads_back(self, link: dict, back: set):
        """The file an import leads back by, where it does in each way it can be read."""
        return min(set().union(*link["ways"]) & back, key=lambda real: self.nodes[real]["path"]) if link["ways"] and all(way & back for way in link["ways"]) else None

    def around(self, real: str) -> set:
        """The files that may lead to this one and that it may lead to."""
        return (closure(self.may, real) & closure(self.may_back, real) | {real}) - {ANY}

    def may_lead_back(self, real: str, link: dict) -> bool:
        around = self.around(real) - {real}
        return bool(around and link["any"] or set().union(*link["ways"]) & around)

    def cycle(self, real: str, link: dict, to: str) -> str:
        """The shortest way back, the first by its files of several."""
        ways = [[to]]
        while not any(way[-1] == real for way in ways):
            ends = {}
            for way in sorted(ways, key=lambda way: [self.nodes[each]["path"] for each in way]):
                for each in self.to[way[-1]]:
                    ends.setdefault(each, [*way, each])
            ways = list(ends.values())
        way = next(way for way in ways if way[-1] == real)
        steps = [f"`{link['file']}:{link['line']}`"]
        for at, after in zip(way, way[1:]):
            steps.append(f"`{self.nodes[at]['path']}:{min(each['line'] for each in self.nodes[at]['links'] if after in set.intersection(*each['ways']))}`")
        return f"{'the read of ' if 'read' in link else ''}`{link['written']}` is in an import cycle: {' → '.join([*steps, '`' + link['file'] + '`'])}"


def turned(to: dict) -> dict:
    """A graph the other way round."""
    out = collections.defaultdict(set)
    for at, each in to.items():
        for other in each:
            out[other].add(at)
    return out


def closure(to: dict, start) -> set:
    """Everything a node leads to, itself where a way comes back."""
    met, todo = set(), [start]
    while todo:
        new = to.get(todo.pop(), set()) - met
        met |= new
        todo += new
    return met


def walrus_at_top(top: dict, name: str) -> bool:
    """Whether a comprehension at a module's top binds a name of the module by `:=`."""
    def declared(scope):
        return any(symbol["name"] == name and "declared_global" in symbol["flags"] for symbol in scope["symbols"])

    def within(scope):
        return any(declared(inner) or within(inner) for inner in scope["children"])

    return declared(top) and not within(top)


def binds_anywhere(scope: dict, name: str) -> bool:
    """Whether a scope, or one in it, binds a name."""
    return any(symbol["name"] == name and {"assigned", "imported", "parameter"} & set(symbol["flags"]) for symbol in scope["symbols"]) or any(
        binds_anywhere(inner, name) for inner in scope["children"])


def binds_elsewhere(top: dict, name: str) -> bool:
    """Whether a module's name is bound by a function or a class that declares it global, or a `:=` in a comprehension."""
    def within(scope):
        return any(any(s["name"] == name and "declared_global" in s["flags"] and {"assigned", "imported"} & set(s["flags"]) for s in inner["symbols"])
                   or within(inner) for inner in scope["children"])
    return within(top) or walrus_at_top(top, name)


def may_be(perhaps: dict, names: dict) -> None:
    """Adds names that may be, each with why that is not known: of several reasons, the first by its words."""
    for name, why in names.items():
        perhaps[name] = min(why, perhaps.get(name, why))


def plain(name: str) -> str:
    """`builtins.x` and `x` are one name."""
    return name.removeprefix("builtins.")


def as_written(row: dict) -> str:
    """One name of an import as it is written, or the call that makes it."""
    if "call" in row:
        return row["call"]
    written = f"from {'.' * row['level']}{row['module'] or ''} import {row['name']}" if row["kind"] == "from" else f"import {row['module']}"
    return ("lazy " if row["lazy"] else "") + written + (f" as {row['asname']}" if row["asname"] else "")


def inside_names(module: str, path: str, row: dict) -> list:
    """The absolute names an import written in `module`, whose source is at `path`, may be of: the module, and
    the submodule of a `from` import; none past the top-level package."""
    package = os.path.basename(path).startswith("__init__.")
    absolute = absolute_module(row, module, package)
    if absolute is None:
        return []
    return [absolute] + ([f"{absolute}.{row['name']}"] if row["name"] and row["name"] != "*" else [])


def beside(path: pathlib.Path, suffixes: list):
    """The Python source beside an extension module's file, if it is one and has one."""
    suffix = next((s for s in suffixes if path.name.endswith(s)), None)
    source = path.with_name(path.name.removesuffix(suffix) + ".py") if suffix else None
    return source if source and source.is_file() else None


def binds_all_unread(read: dict) -> bool:
    """Whether a module binds `__all__` by what the facts list as no change of it: a tuple's target, a loop's,
    a function's `global`."""
    def binds(scope, declared):
        return any(s["name"] == "__all__" and {"assigned", "imported"} & set(s["flags"]) and (not declared or "declared_global" in s["flags"])
                   for s in scope["symbols"]) or any(binds(inner, True) for inner in scope["children"])

    return not read["all"] and binds(read["scopes"], False)


def entries_of(answer: dict) -> list:
    """The folders of the path a module was found under, by its name: `site` for `a.b` at `site/a/b.py`."""
    paths = [answer["path"]] if answer["found"] == "file" else answer.get("portions", [])
    up = answer["module"].count(".") + bool(answer["found"] == "file" and answer["package"])
    return [pathlib.Path(path).parents[up] for path in paths]


def names_in(target) -> list:
    """The names a target binds or a `del` takes away: itself, or those of a tuple or a list, starred or not."""
    if isinstance(target, (ast.Tuple, ast.List)):
        return [name for each in target.elts for name in names_in(each)]
    return names_in(target.value) if isinstance(target, ast.Starred) else [target.id] if isinstance(target, ast.Name) else []


def unbound(body: list, own: bool = True) -> set:
    """The names of the module that statements may take away again: a `del`, or the end of an `except … as`; in a
    function or a class, only what it declares `global`."""
    out, inner, todo = set(), [], list(body)
    while todo:
        node = todo.pop()
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            inner.append(node)
            continue
        out |= {name for target in node.targets for name in names_in(target)} if isinstance(node, ast.Delete) else set()
        out |= {node.name} - {None} if isinstance(node, ast.ExceptHandler) else set()
        out |= {("global", name) for name in node.names} if isinstance(node, ast.Global) else set()
        todo += [child for child in ast.iter_child_nodes(node) if isinstance(child, (ast.stmt, ast.ExceptHandler, ast.match_case))]
    declared = {each[1] for each in out if isinstance(each, tuple)}
    taken = {each for each in out if isinstance(each, str)}
    return (taken if own else taken & declared).union(*(unbound(each.body, False) for each in inner))


def writes_own_package(top: dict) -> bool:
    """Whether the module's own statements assign its `__package__`, from which Python reads its relative imports (bug 0843)."""
    own = any(s["name"] == "__package__" and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"])
    return own or set_elsewhere(top, "__package__")


def set_elsewhere(top: dict, name: str) -> bool:
    """Whether the module's `name` is bound by what is not the module's own code: a function that declares it global, or a `:=`
    in a comprehension at its top, which its table says is declared global where nothing in the module declares so."""
    inner = list(top["children"])
    while inner:
        scope = inner.pop()
        inner += scope["children"]
        if any(s["name"] == name and "declared_global" in s["flags"] and {"assigned", "imported"} & set(s["flags"]) for s in scope["symbols"]):
            return True
    return walrus_at_top(top, name)


@functools.cache
def binds_on_every_way(path: str, name: str, line: int | None = None, itself: frozenset = frozenset(), given: bool = False) -> bool:
    """Whether the module at `path` binds `name` on every way through its body, as far as its own statements show: one at its top
    that binds it; an `if` each of whose branches does, an `else` among them; a `try` whose body and each handler do, or whose
    `finally` does; a `with` that does; and nothing after that may take it away again (bug 0840). With `line`, on every way to the
    statement there, whatever block it is in (bug 0851). `itself`: the imports by which the module takes a name from itself, each
    its line, what it binds and what it takes: it gives what is bound by then, and nothing else. `given`: what is no statement of the
    module's gives it the name, which it then has but where a statement takes it away."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            body = ast.parse(pathlib.Path(path).read_bytes()).body
        except (OSError, SyntaxError, ValueError):
            return False
    return Ways(body, name, line, itself).through(body, given)


class Ways:
    """What a module's statements bind by one name, whichever way they run, to its end or to a line."""

    def __init__(self, module: list, name: str, line: int | None, itself: frozenset, caught: bool = False):
        self.module, self.name, self.line, self.itself, self.caught = module, name, line, itself, caught

    def in_try(self, node) -> "Ways":
        """The same, asked of the body of a `try`: whether it catches the `ImportError` of a name a module does not have, which a
        `ModuleNotFoundError` is not. An import of the module from itself has then gone to a handler, or the name is bound; where
        nothing catches it, the module does not load."""
        def over(kind) -> bool:
            if isinstance(kind, ast.Tuple):
                return any(map(over, kind.elts))
            return kind is None or getattr(kind, "id", getattr(kind, "attr", None)) in ("ImportError", "Exception", "BaseException")

        return Ways(self.module, self.name, self.line, self.itself, self.caught or any(over(handler.type) for handler in node.handlers))

    def through(self, body: list, bound: bool) -> bool:
        """Whether `body`, run from its first statement with the name bound or not, has bound it at its end, or at the line."""
        for node in body:
            if self.line is not None and node.end_lineno >= self.line:
                return self.reached(node, bound)
            bound = self.name not in unbound([node]) and (bound or self.binds(node))
        return bound

    def has_line(self, body: list) -> bool:
        return bool(body) and body[0].lineno <= self.line <= body[-1].end_lineno

    def reached(self, node, bound: bool) -> bool:
        """The same at the line, which is in `node`."""
        def takes(*bodies) -> bool:
            return any(self.name in unbound(body) for body in bodies)

        if isinstance(node, ast.ClassDef):
            return bound and not takes([node])
        if isinstance(node, ast.With):
            return self.through(node.body, bound or self.binds(node))
        if isinstance(node, (ast.For, ast.While)):
            # A round before may have taken the name away.
            bound = bound and not takes([node])
            if self.has_line(node.body):
                return self.through(node.body, bound or isinstance(node, ast.For) and self.name in names_in(node.target))
            return self.through(node.orelse, bound) if self.has_line(node.orelse) else bound
        if isinstance(node, (ast.Try, *((ast.TryStar,) if sys.version_info >= (3, 11) else ()))):
            if self.has_line(node.body):
                return self.in_try(node).through(node.body, bound)
            if self.has_line(node.orelse):
                return self.through(node.orelse, self.in_try(node).through(node.body, bound))
            # The `try` may have raised before it bound anything, and after it took the name away. A name a handler catches as is
            # gone where it ends: none the module keeps.
            for handler in node.handlers:
                if self.has_line(handler.body):
                    # Another handler runs before it only in an `except*`.
                    before = [] if isinstance(node, ast.Try) else node.handlers
                    return self.through(handler.body, bound and not takes(node.body, before))
            return self.through(node.finalbody, bound and not takes(node.body, node.orelse, node.handlers))
        bodies = [node.body, node.orelse] if isinstance(node, ast.If) else [case.body for case in node.cases] if isinstance(node, ast.Match) else []
        if not bodies:
            # One before the import on its line may be a `del`.
            return bound and not takes([node])
        return next((self.through(body, bound) for body in bodies if self.has_line(body)), bound)

    def binds_from_itself(self, line: int) -> bool:
        """Whether the import there, of a name of the module's own, binds the name whichever way it runs: where each one it takes was
        bound on every way to it, or what it raises is caught. One of the same name binds nothing that was not."""
        if self.caught:
            return True
        # One step: an import of that name from the module itself, in turn, gives nothing.
        step = frozenset((at, binds, binds) for at, binds, _ in self.itself)
        return all(taken != self.name and Ways(self.module, taken, line, step).through(self.module, False)
                   for taken in sorted(takes for at, binds, takes in self.itself if (at, binds) == (line, self.name)))

    def binds(self, node) -> bool:
        """Whether a statement binds the name whichever way it runs."""
        name = self.name
        if isinstance(node, ast.Import):
            return any((alias.asname or alias.name.partition(".")[0]) == name for alias in node.names)
        if isinstance(node, ast.ImportFrom):
            lines = [alias.lineno for alias in node.names if (alias.asname or alias.name) == name]
            own = {(at, binds) for at, binds, _ in self.itself}
            return any((line, name) not in own or self.binds_from_itself(line) for line in lines)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            return node.name == name
        if isinstance(node, ast.Assign):
            return any(name in names_in(target) for target in node.targets)
        if isinstance(node, ast.AnnAssign):
            return node.value is not None and name in names_in(node.target)
        if sys.version_info >= (3, 12) and isinstance(node, ast.TypeAlias):
            return name in names_in(node.name)
        if isinstance(node, ast.If):
            return self.through(node.body, False) and bool(node.orelse) and self.through(node.orelse, False)
        if isinstance(node, (ast.Try, *((ast.TryStar,) if sys.version_info >= (3, 11) else ()))):
            each_handler = all(self.through(handler.body, False) for handler in node.handlers)
            ran = self.through(node.orelse, self.in_try(node).through(node.body, False))
            return ran and each_handler or self.through(node.finalbody, False)
        if isinstance(node, ast.With):
            # Its `as` targets alone: what its body binds, a context manager may have swallowed what raised before it.
            return any(item.optional_vars is not None and name in names_in(item.optional_vars) for item in node.items)
        return False


@functools.cache
def always_binds(init: str, name: str, package: str) -> bool:
    """Whether the `__init__` of `package` binds a name by a statement that runs whenever it does: one of the module's
    own body, by Python's parse of it, under no `if`, `try` or other block; and nothing in it may unbind it again. An
    import of the package's own submodule of that name is no other binding: it is the module itself."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        body = ast.parse(pathlib.Path(init).read_bytes()).body
    return name not in unbound(body) and any(name in bound_here(node, package) for node in body)


def bound_here(node: ast.stmt, package: str) -> list:
    """The names a statement of a module's own body binds, in the `__init__` of `package`: but not the name of the package's
    own submodule by an import of it, which is the module itself."""
    if isinstance(node, ast.ImportFrom):
        base = absolute_module({"level": node.level, "module": node.module}, package, True)
        return [alias.asname or alias.name for alias in node.names if f"{base}.{alias.name}" != f"{package}.{alias.asname or alias.name}"]
    if isinstance(node, ast.Import):
        return [alias.asname or alias.name.partition(".")[0] for alias in node.names
                if not (alias.asname and alias.name == f"{package}.{alias.asname}")]
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
        return [node.name]
    if isinstance(node, ast.Assign):
        return [each for target in node.targets for each in names_in(target)]
    return names_in(node.target) if isinstance(node, ast.AnnAssign) and node.value else []


def child_names(folders: list, suffixes: list) -> list:
    """The names a package's folders may hold a module of: each folder's, and each file's that a module is
    loaded from."""
    names = set()
    for folder in folders:
        for entry in os.scandir(folder):
            if entry.is_dir():
                name = entry.name
            else:
                suffix = next((s for s in [*suffixes, ".py", ".pyc"] if entry.name.endswith(s)), None)
                if suffix is None:
                    continue
                name = entry.name.removesuffix(suffix)
            if name.isidentifier() and name not in ("__init__", "__pycache__"):
                names.add(name)
    return sorted(names)


def importable_stems(top: pathlib.Path, suffixes: list, skipped=lambda folder: is_somebody_elses(pathlib.Path(folder))) -> tuple:
    """Every name a module under `top` could be imported by: those of each file that one is loaded from, or a stub, and of each
    link to a folder or to nothing, which are not entered, with those of the folders over it, each with what bears it, the first
    by its path; and whether each folder could be read. A folder that holds none of these is called by no import."""
    stems, whole, inside = {}, True, [(top, [])]
    while inside:
        folder, over = inside.pop()
        try:
            entries = list(os.scandir(folder))
        except OSError:
            whole = False
            continue
        for entry in entries:
            borne = [*over, (entry.name.split(".")[0], pathlib.Path(entry.path).relative_to(top).as_posix())]
            if entry.is_dir(follow_symlinks=False):
                if not skipped(entry.path):
                    inside.append((entry.path, borne))
            # A source beside the way through a venv is left out as a folder there is.
            elif (entry.is_symlink() and not os.path.isfile(entry.path) or entry.name.endswith((*suffixes, *SOURCES))) and not (
                    entry.name.endswith(".py") and skipped(entry.path)):
                for stem, path in borne:
                    stems[stem] = min(path, stems.get(stem, path))
    return stems, whole


def declarable(left_out: list) -> list:
    """What the walk left out and knows of without reading a folder: a file it does not read, a link, what the ignore names."""
    return [left for left in left_out if is_unread(left) or "a symbolic link" in left["reason"] or left["reason"] == "the project's ignore"]


def target_faults(rule, project: Project, cwd: pathlib.Path, root: pathlib.Path, files: list, left_out: list, seen: dict):
    """What is wrong with the rule's targets themselves: the findings' messages and what each says to do, and
    the causes' messages."""
    faults, causes = [], []
    missing, globs_not_there = missing_of(rule), {text for text, _ in globs_missing(rule)}
    for kind, texts, forbids in targets_judged(rule):
        for text in texts:
            if kind == "files":
                if not any(matches(text, path) for path in files):
                    # Of a declared one no folder that the walk leaves out is asked: another checkout has none.
                    asked = text, root, rule["project"], files, declarable(left_out) if text in globs_not_there else left_out, seen
                    broken = is_broken(*asked)
                    if text in globs_not_there and not broken:
                        continue
                    there = further_in(text, [], files)
                    correct = f"Correct the glob: '{there[1]}' names {there[0]}." if there and not broken else "Correct the glob."
                    option = f", {{ not: '{there[2]}' }}" if there else ""
                    declare = "" if broken else f" Where it is meant to name nothing here, declare it with .expectMissing('{text}'{option})."
                    faults.append((f"this rule's target files('{text}') names no file: {diagnose(*asked)}", f"{correct}{declare}"))
                    continue
                for half in dead_halves(text, files) if forbids else []:
                    why = diagnose_half(half, root, rule["project"], files, left_out, seen)
                    alone = "" if is_broken(half, root, rule["project"], files, left_out, seen) else (
                        f" Where it is meant to name nothing here, write it as a glob of its own and declare that with .expectMissing('{half}').")
                    faults.append((f"this rule's target '{half}', from the braces of files('{text}'), names no file: {why}", MEND_HALF + alone))
                continue
            found = project.found(text)
            found = [answer for answer in found if not project.only_folders(answer)]
            known = found or project.known_to_python(text)
            declined = None if known else project.why_declined(text, project.readings[0].finds)
            if not known and not declined and project.readings[0].find(text)["found"] == "stdlib":
                # The standard library's by its first name: a folder that holds the package says whether it has
                # this one, and Python itself agrees.
                parent = text.rpartition(".")[0]
                if not project.found(parent):
                    declined = (f"`{parent}` is the standard library's by its name alone, and no folder of the environment's path holds it; "
                                f"run the rules with a Python that has it, or declare it with .expectMissing('{text}')")
                elif project.stdlib[text] != "missing":
                    raise SystemExit(f"{text}: the interpreter has it, and the fixture's standard library does not")
            # A declared name is there as an import's door reads it (spike 1048): a folder with no Python too, which Python imports.
            there = found or (project.found(text) if text in missing else [])
            if known or there:
                if text in missing:
                    at = [path for a in there[:1] for path in ([a["path"]] if a["found"] == "file" else a.get("portions", []))]
                    shown = [pathlib.Path(p).relative_to(cwd).as_posix() if pathlib.Path(p).is_relative_to(cwd) else p for p in at]
                    is_ = " and ".join(f"`{p}`" for p in shown) or "the standard library's"
                    faults.append((f"this rule's .expectMissing('{text}') has expired: `{text}` is {is_}.", "Remove the declaration."))
            elif text in missing:
                moved = re.search(r"the package `([^`]+)` (?:extends its own `__path__`|is not read)", declined or "")
                bearer = None if moved else project.bears_declared(text)
                if moved:
                    # Under a package whose `__path__` moves, or may: what the package gives is not read (D1), and it stays not known.
                    faults.append((f"this rule's .expectMissing('{text}') declares what cannot be missing: `{moved.group(1)}` is there, and what it "
                                   f"gives as `{text}` is not read", "Remove the declaration."))
                    causes.append(f"whether the target modulesNamed('{text}') names a module is not known: " + perhaps_a_module(project, text, declined))
                elif bearer:
                    # Contradicted at this door as at an import's (spike 1048, C1): what the project bears is not missing.
                    faults.append((f"this rule's .expectMissing('{text}') declares a name that the project's `{project.from_cwd(bearer)}` bears: "
                                   "what the project holds is not missing", "Remove the declaration."))
            elif declined:
                causes.append(f"whether the target modulesNamed('{text}') names a module is not known: " + perhaps_a_module(project, text, declined))
            else:
                folders = [at for at in project.found(text) if project.only_folders(at)]
                at = pathlib.Path(folders[0]["portions"][0]) if folders else None
                empty = at and f"the folder `{at.relative_to(cwd).as_posix() if at.is_relative_to(cwd) else at}` holds no Python"
                why, fix = no_module(project, text, empty)
                faults.append((f"this rule's target modulesNamed('{text}') names no module: {why}", fix))
    return faults, causes


def no_module(project: Project, name: str, empty) -> tuple:
    """What is wrong with a name that no module has, and what to do; `empty`: that a folder of the name holds no Python."""
    held = project.longest(name)
    if held and not project.is_open(held[1]):
        first = name[len(held[0]) + 1:].partition(".")[0]
        return empty or f"`{held[0]}` has no module `{first}`", advised(project.correct(*held, first, True))
    if empty:
        # Python imports such a folder, so the name is there, and a declaration that it is missing would have expired.
        return empty, "Correct the name, or take the target out: Python imports a folder with no Python in it, so the name cannot be declared missing."
    return project.of_nobody(f"{held[0]}.{name[len(held[0]) + 1:].partition('.')[0]}" if held else name.partition(".")[0], name)


def perhaps_a_module(project: Project, name: str, declined: str) -> str:
    """Why it is not known whether a name has a module, and what to do: correct it, by what the module over it has, or, where
    nothing holds that, declare it missing."""
    held = project.longest(name)
    if not held:
        return or_declared(declined, name)
    why, to_do = parted(declined)
    correct = project.correct(*held, name[len(held[0]) + 1:].partition(".")[0], True)
    return f"{why}; {correct}" + (f", or, if it is right, {to_do}" if to_do else "")


def of_every_object(target: str, name: str, said: str) -> tuple:
    """That a rule asks for what the objects of a class have, and what to do."""
    return (f"this rule's target {target} passes over every object: `{name}` is {said}, and eess-py does not follow which class an object is of",
            f"Name an object that a module binds, by that module (`app.db.session.commit`), or take `{name}` out: no rule of eess-py asks it of every object.")


def names_faults(rule, project: Project):
    """What is wrong with the names the rule asks for of what modules define: what is said of each that names nothing, or
    that no longer does, with what to do; and of each that is not known, with nothing to do beside its own words."""
    missing = missing_of(rule)
    for step, args in rule["steps"]:
        for name in args if step in DEFINED else ():
            step = step.removesuffix("!")
            is_there, said, *as_far = project.is_defined(name, step != "notRead", step == "haveDecorator", step == "extend")
            if is_there in (True, OF_AN_OBJECT) and name in missing:
                far = as_far[0]
                what = f"`{far}` is there, and whether it has a `{name.partition(far + '.')[2]}` is not checked" if far else f"`{name}` is {said}"
                yield f"this rule's .expectMissing('{name}') has expired: {what}.", "Remove the declaration."
            elif is_there is False and name not in missing:
                yield f"this rule's target {step}('{name}') names nothing: {said[0]}", said[1]
            elif is_there is False and len(said) == 3:
                # It is a module, there (bug 0857) or not (bug 0914), and the rule asks who calls it.
                yield f"this rule's .expectMissing('{name}') has expired: `{name}` is {said[2]}.", "Remove the declaration."
            elif is_there is OF_AN_OBJECT:
                yield of_every_object(f"{step}('{name}')", name, said)
            elif is_there is UNKNOWN and said and name not in missing:
                yield f"whether the target {step}('{name}') names anything is not known: {said}", None
    for step, option, name in names_in_options(rule["steps"]):
        is_there, said, *_ = project.is_defined(name, True, False, True)
        if project.is_at_its_word(name):
            continue
        # No rule declares such a name missing.
        undeclared = lambda text: re.sub(r"( Where [^.]*?,|, or|; correct the name, or) declare it with \.expectMissing\('[^']*'\)", lambda m: "; correct the name" if m.group(1).startswith(";") else "", text)  # noqa: E731
        target = f"{step}({{ {option}: ['{name}'] }})"
        if is_there is False:
            yield f"this rule's target {target} names nothing: {said[0]}", undeclared(said[1]).replace("..", ".")
        elif is_there is OF_AN_OBJECT:
            yield of_every_object(target, name, said)
        elif is_there is UNKNOWN and said:
            yield f"whether the target {target} names anything is not known: {undeclared(said)}", None
        elif found := project.no_enumeration(name):
            what, more = found
            yield (f"this rule's target {target} names {what}", more) if what else (f"whether the target {target} names an enumeration is not known: {more}", None)


def missing_of(rule) -> set:
    """The names `.expectMissing()` declares."""
    return set(names_missing(rule))


def module_name(path: pathlib.Path, roots: list):
    """The module a file is, by the longest root that holds it, and whether it is a package's `__init__`;
    none where no root holds it or a part of its path is no name."""
    held = [root for root in roots if path.is_relative_to(root)]
    if not held:
        return None, False
    parts = list(path.relative_to(max(held, key=lambda root: len(root.parts))).with_suffix("").parts)
    package = parts[-1] == "__init__"
    parts = parts[:-1] if package else parts
    return (".".join(parts) if parts and all(part.isidentifier() for part in parts) else None), package


def by_the_path(file: str, paths: list, suffixes: list) -> tuple:
    """The one name a file has by the entries of a path, and whether it is a package's `__init__`."""
    names = [name for entry in paths for name in [module_name(pathlib.Path(file), [entry])[0]] if name]
    return (names[0] if len(names) == 1 else None), file.endswith("/__init__.py")


def absolute_module(row, own, package):
    """The absolute name of the module an import names, as importlib resolves a relative one."""
    if not row["level"]:
        return row["module"]
    if own is None:
        return None
    base = own if package else own.rpartition(".")[0]
    try:
        return importlib.util.resolve_name("." * row["level"] + (row["module"] or ""), base)
    except ImportError:
        return None


def have_decorator(function, facts, asked, project, file, own):
    """Whether one of the function's decorators is one of `asked`: true, false, or why it is not known."""
    why_not = None
    reads = {(read["line"], read["col"], tuple(read["parts"])): read for read in facts["references"]}
    for name, written in zip(function["decorator_names"], function["decorators"]):
        if name is None:
            why_not = why_not or f"`@{written}` is no name"
            continue
        held, _ = project.asks(reads[(name["line"], name["col"], tuple(name["parts"]))], file, own, asked, False, True, lacked=True)
        if held is True:
            return True
        why_not = why_not or held or None
    return why_not if why_not else False


def written_call(call) -> str:
    """A call as it is written: a decorator that is a name alone is one."""
    return f"@{as_called(call)}" if call.get("decorator") else f"{as_called(call)}()"


def admitted(rule, element, facts, project, file, own):
    """Whether the filters that read an element hold of it: true, false, or why it is not known."""
    unknown = None
    for name, args in rule["steps"]:
        if name == "arePublic":
            holds = is_public(element["qualname"])
        elif name in ("areMethods", "areClassFields"):
            holds = element["in_class"]
        elif name == "areAsync":
            holds = element["async"]
        elif name == "haveDecorator":
            holds = have_decorator(element, facts, args, project, file, own)
        elif name == "call":
            # A callee that is no dotted name is of nothing a rule asks for by name.
            holds = bool(element["parts"]) and project.asks(element, file, own, args, False, lacked=True)[0]
        elif name == "areTypeIgnores":
            holds = element["kind"] == "type_ignore"
        elif name == "haveNameMatching":
            # The class's own name, whatever holds the class: `Meta` of `Order.Meta`.
            holds = name_matches(element["qualname"].rpartition(".")[2], args[0])
        elif name == "extend":
            place = os.path.realpath(file), next(at for at, each in enumerate(facts["defs"]) if each is element)
            said = project.heritage(tuple(args)).said[place]
            # Each `extend()` that is not known has causes of its own.
            holds = said == YES or said == UNKNOWN and [*(unknown or []), (tuple(args), place)]
            unknown = holds if said == UNKNOWN else unknown
        elif name == "catchBroadly":
            holds = project.catches_broadly(element, facts, file, own)
            # Where the rule asks that none be silent and no more, one that is not is passed whether it is broad or not.
            asks = [step for step, _ in rule["steps"] if step not in (*FILTERS, "that", "should")]
            only_if_silent = bool(asks) and set(asks) == {"notBeSilent"} and rule["expect"] != "expectEmpty"
            if holds not in (True, False):
                # It is judged, and passes: it counts as examined.
                logged = "log the exception or raise it again, for then what it catches does not matter"
                holds = True if only_if_silent and not is_silent(element) else ": " + (or_else(holds, logged) if only_if_silent else holds)
        else:
            continue
        if holds is False:
            return False
        if holds is not True:
            unknown = unknown or holds
    return True if unknown is None else unknown


def plural(n: int) -> str:
    return f"{n} Python file" + ("" if n == 1 else "s")


def diagnose(glob: str, root: pathlib.Path, project: dict, files: list, left_out: list, seen: dict) -> str:
    """Why a glob that matches no kept Python file matches none: what it matches of what was not kept, or
    how it is written otherwise than a glob is read."""
    why = diagnosed(glob, root, project, files, left_out, seen)
    return why if isinstance(why, str) else why[0]


#: What a finding of one half of a glob's braces says to do.
MEND_HALF = "Correct it, or take it out of the braces; where one name is left, write that name without braces."


def diagnose_half(glob: str, root: pathlib.Path, project: dict, files: list, left_out: list, seen: dict) -> str:
    """`diagnose`'s words of the glob that one half of a brace makes, and what is near it where it names what is not there."""
    why = diagnosed(glob, root, project, files, left_out, seen)
    if isinstance(why, str):
        return why
    return why[0] + (near_to(glob, files) if why[0].startswith("no file under") else "")


def is_broken(glob: str, root: pathlib.Path, project: dict, files: list, left_out: list, seen: dict) -> bool:
    """Whether a glob that matches no kept Python file is at fault: what it was written for is there, Python that the
    project or the walk leaves out or that it is written otherwise than a glob is read to match. One that is not names
    what is not there, or what holds no Python: what a rule of absence asserts (ADR-018 clause 3; plan 0686, task 94)."""
    return isinstance(diagnosed(glob, root, project, files, left_out, seen), str)


def diagnosed(glob: str, root: pathlib.Path, project: dict, files: list, left_out: list, seen: dict):
    """`diagnose`'s words: alone where the glob is at fault (`is_broken`), in a tuple where it names what is not there."""
    base = project.get("root", ".").rstrip("/")
    # What its text alone settles comes first (bug 1025): but a glob written whole, from a root given whole, is a path under
    # the root, and what is wrong with it is asked of the rest.
    problem = None if glob.startswith("/") and glob.startswith(base + "/") else text_problem(glob)
    if problem:
        return problem
    read = glob_regex(glob)
    ignored = sum(bool(read.match(path)) for path in seen["ignored"])
    if ignored:
        return f"it matches {plural(ignored)} the project's ignore leaves out"
    unread = [left for left in left_out if is_unread(left) and read.match(left["path"])]
    if unread:
        more = f", and {len(unread) - 1} more that are not read" if len(unread) > 1 else ""
        return (f"it matches no `.py` file, and eess-py reads only those: it matches `{unread[0]['path']}`, "
                f"{unread[0]['reason'].removesuffix(': ' + ONLY_PY)}{more}")
    # The text as a folder's path: without the one leading `./` a glob's reader strips, and without a trailing `/`.
    folder = glob.removeprefix("./").rstrip("/")
    names_kept = bool(folder) and any(path.startswith(folder + "/") for path in files)
    for left in left_out:
        if is_unread(left):
            continue
        at, reason = left["path"], left["reason"]
        if "a symbolic link" in reason or reason == "the project's ignore":
            if glob == at or glob.startswith(at + "/"):
                return f"it names `{at}`, {reason}"
            continue
        # Walked no further than its bound, whatever the glob names: past that the glob is at fault, for what it may match
        # there was not read, and a rule of absence is red (ADR-016 clause 1; spike 1026).
        if holds_more_than(root / at, WALKED):
            return (f"it may match files in `{at}`, which the walk leaves out ({reason}) and which holds more than {WALKED} entries, "
                    "so it was not read: a glob that matches no file eess-py reads is looked for in every folder the walk leaves "
                    "out, however it is written, so where the rule is about what code does, select by a glob that matches files eess-py "
                    "reads and narrow it by a filter that is no path; a rule about a path that must stay gone cannot be written beside "
                    f"such a folder yet, and is red for as long as `{at}` holds that many entries")
        inside = [p.relative_to(root).as_posix() for p in map(pathlib.Path, python_paths(root / at))]
        matched = sum(bool(read.match(path)) for path in inside)
        if matched:
            return f"it matches {plural(matched)} in `{at}`, which the walk leaves out: {reason}"
        # The folder's fault and the separator's, asked of what the walk left out as of what it kept (bug 1053): the first is
        # the kept files' own question, whether the text is the path of a folder that holds Python; the second gives the glob
        # with its `\\` written as `/` to the reader.
        # A folder that holds kept files is the kept files' to say, below, with what to write.
        slashed = as_separators(glob)
        under = sum(path.startswith(folder + "/") for path in inside) if folder and not names_kept else 0
        if under:
            return (f"it names a folder, and a glob matches files: the folder holds {plural(under)}, in `{at}`, which the walk leaves out "
                    f"({reason}): the rule is about a folder that eess-py does not read, so nothing can be said of what it holds: write "
                    "the rule about the project's own folders")
        escaped = sum(matches(slashed, path) for path in inside) if slashed else 0
        if escaped:
            return (f"a `\\` is an escape in a glob, not a path separator: '{slashed}' matches {plural(escaped)} in `{at}`, which the walk "
                    f"leaves out: {reason}")
    slashed = as_separators(glob)
    if slashed and any(matches(slashed, path) for path in files):
        return f"a `\\` is an escape in a glob, not a path separator: write '{slashed}'"
    behind = from_a_source_root(glob, files, seen["roots"])
    behind = behind and f"{NOT_FROM} `{behind[0]}`, which modules are imported from: write '{behind[1]}'"
    others = [path for path in seen["others"] if read.match(path)]
    if others and behind:
        return behind
    if others:
        more = f" and {len(others) - 1} more" if len(others) > 1 else ""
        return (f"it matches no Python file, only others (`{others[0]}`{more})",)
    if names_kept:
        return f"it names a folder, and a glob matches files: write '{folder}/**'"
    hidden = glob_regex(glob, dot=True)
    for path in files:
        if hidden.match(path):
            return f"`*` and `**` pass over a name that starts with a dot (`{path}`): write that name out"
    if glob.startswith(base + "/") and any(matches(glob[len(base) + 1:], path) for path in files):
        return f"a glob is read from the project's root `{base}`: write '{glob[len(base) + 1:]}'"
    written = as_a_module(glob, files)
    if written:
        return f"it is a module's name, and a glob is a path from the project's root: write '{written}'"
    return behind or ("no file under the project's root has such a path: a segment is misspelt, or names what is not there",)


# How the diagnosis of a glob begins that is written from a source root.
NOT_FROM = "a glob is read from the project's root, and not from"


def as_a_module(name: str, files: list):
    """The glob of the package's folder or of the file that a module's name is among the files, or None."""
    # A file's name is one, though each part of it could be a module's: `legacy.py` is the file that stays gone.
    if "." not in name or not dotted(name) or name.endswith(".py"):
        return None
    path = name.replace(".", "/")
    return f"{path}/**" if any(file.startswith(path + "/") for file in files) else f"{path}.py" if f"{path}.py" in files else None


def from_a_source_root(glob: str, files: list, roots: list):
    """The first of the folders that modules are imported from in which a glob, a folder's path or a module's name is of a file, and
    what to write for it from the project's root; or None."""
    text = in_the_project(glob)
    for root in roots:
        inside = [path[len(root) + 1:] for path in files if path.startswith(root + "/")]
        written = (text if any(matches(text, path) for path in inside)
                   else as_a_module(text, inside) or (f"{text}/**" if any(path.startswith(text + "/") for path in inside) else None))
        if written:
            return root, f"{root}/{written}"
    return None


def text_problem(glob: str):
    """Why a glob can never match a path from the project's root, by its text alone, and what to write: a leading `/`, a
    `../` anywhere, a `./` after the first (picomatch strips a leading one)."""
    if glob.startswith("/"):
        return f"a leading `/` can never match a path relative to the project's root: write '{glob.lstrip('/')}'"
    if glob.startswith("../") or "/../" in glob:
        return "a `../` segment can never match a path under the project's root: name a folder under it, or change the project's root"
    if "/./" in glob:
        return f"a `./` segment after the first can never match a path: write '{re.sub(r'/(?:[.]/)+', '/', glob)}'"
    return None


def as_separators(glob: str):
    """A glob with each `\\` that escapes nothing a glob reads written as `/`; none where it holds no such `\\`."""
    out, i, any_ = "", 0, False
    while i < len(glob):
        c, after = glob[i], glob[i + 1:i + 2]
        if c == "\\" and after and after in "[](){}!@+|\\ -^":
            out, i = out + c + after, i + 1
        elif c == "\\" and after:
            out, any_ = out + "/", True
        else:
            out += c
        i += 1
    return out if any_ else None


def leaves_out_all(rule):
    """The filter that leaves out all that a selecting glob of the rule selects, as the rule writes it, with what it leaves out:
    an exclusion whose text is the selecting glob's own, a leading `./` apart (ADR-018: what resolves to everything is a
    finding). Whether one glob covers another otherwise is not asked (bug 1046)."""
    selecting, excluding = [], []
    for name, args in rule["steps"]:
        if name in ("resideIn", "doNotResideIn"):
            glob, negated = negation(args[0])
            (selecting if (name == "resideIn") != negated else excluding).append((glob.removeprefix("./"), f"{name}('{args[0]}')"))
    for glob, site in excluding:
        for selects, selector in selecting:
            if glob == selects:
                return f"{site}: it leaves out every file that {selector} selects"
    return None


def clears(why: str) -> str:
    """What clears a rule of absence of a glob that is at fault as `diagnose` says, which is said to that rule alone."""
    if why.startswith("it matches no `.py` file, and eess-py reads only those"):
        return ", so nothing can be said of what is there: a rule about `.py` files alone has a glob that ends in `.py`"
    return ""


def fails_absence(why: str, *asked) -> bool:
    """Whether a rule of absence fails for a glob that `diagnose` says `why` of: it is at fault, and not only for being written from a
    source root, which is also how one says that nothing is to be where the code was before it moved into that folder."""
    return is_broken(*asked) and not why.startswith(NOT_FROM)


def dead_globs(rule, root: pathlib.Path, files: list, left_out: list, seen: dict):
    """The kernel's finding for each glob that leaves nothing out, and the diagnosis of those that select
    nothing; of the first of those that is at fault, how the rule writes it and why (`is_broken`); and what is said of each half
    of a selecting glob's braces that selects nothing, where the glob selects something. A half that leaves nothing out is not said:
    the rule judges more for it."""
    selecting, excluding, broken, halves = [], [], [], []
    if not files:
        return selecting, excluding, None, halves
    project = rule["project"]
    for name, args in rule["steps"]:
        if name not in ("resideIn", "doNotResideIn"):
            continue
        glob, negated = negation(args[0])
        if any(matches(glob, path) for path in files):
            for half in dead_halves(glob, files) if (name == "resideIn") != negated else []:
                why = diagnose_half(half, root, project, files, left_out, seen)
                site = f"'{half}', from the braces of {name}('{args[0]}'),"
                halves.append(f"{site} matches no file, so it selects nothing — {why}")
                if fails_absence(why, half, root, project, files, left_out, seen):
                    broken.append(f"{site}: {why}{clears(why)}")
            continue
        why = diagnose(glob, root, project, files, left_out, seen)
        if (name == "resideIn") != negated:
            selecting.append(f"{name}('{args[0]}') matches no file: {why}")
            if fails_absence(why, glob, root, project, files, left_out, seen):
                broken.append(f"{name}('{args[0]}'): {why}{clears(why)}")
        else:
            excluding.append(f"{name}('{args[0]}') matches no file, so it leaves nothing out — {why}")
    for glob in project.get("ignore", []):
        if not any(matches(glob, path) for path in files + seen["ignored"]):
            why = diagnose(glob, root, project, files, left_out, seen)
            excluding.append(f"project({{ ignore }}) glob '{glob}' matches no file, so it leaves nothing out — {why}")
    return selecting, excluding, (broken or [None])[0], halves


def admitted_path(rule, path: str) -> bool:
    return all(
        matches(args[0], path) if name == "resideIn" else not matches(args[0], path)
        for name, args in rule["steps"]
        if name in ("resideIn", "doNotResideIn")
    )


# Why a file has no facts, as its cause says it, and what to do but to leave it out; of a syntax error only that it is one: its
# words are the parser's, which the runner does not compare.
NO_FACTS = {
    "syntax": ("cannot be parsed: a syntax error for Python {}, which runs these rules", "correct it"),
    "not-utf-8": ("cannot be read: its bytes are not UTF-8", "save it as UTF-8"),
    "encoding": ("cannot be read: its `coding` comment declares `{}`, and eess reads UTF-8 only", "save it as UTF-8 and remove the `coding` comment"),
    "nested-too-deeply": ("cannot be parsed: it is nested too deeply", "simplify the nesting"),
    "not-read": ("cannot be read", "make it readable"),
}


def no_facts(file: str, path: str | None, read) -> dict:
    """The cause a file with no facts is, by its path from the working directory and from the project's root: every subject in it is
    undecided (ADR-021). `path`: none of a file the project leaves out already, which only what imports it reaches."""
    kind = next(iter(read)) if isinstance(read, dict) else read
    why, mend = NO_FACTS[kind]
    why = why.format(read[{"syntax": "python"}.get(kind, kind)]) if isinstance(read, dict) else why
    out = "" if path is None else f", or leave it out: project({{ ignore: ['{path}'] }})"
    return {"file": file, "element": file, "line": read["syntax"] if kind == "syntax" else 1, "message": f"`{file}` {why}; {mend}{out}"}


def elements_of(subject: str, read: dict) -> list:
    """The elements of a rule's subject in a file, by its facts; a module is its file, and has no fact of its own."""
    if subject == "functions":
        return [d for d in read["defs"] if d["kind"] == "function"]
    if subject == "classes":
        return [d for d in read["defs"] if d["kind"] == "class"]
    if subject in ("variables", "calls", "references", "comments", "exceptHandlers"):
        return read[{"exceptHandlers": "handlers"}.get(subject, subject)]
    return [None]


def judge(rule, fixture: pathlib.Path, roots: list, reads: dict, facts: dict, resolved=None):
    """The receipt the engine must give, the kernel's outcome for the rule's shape among it; `resolved`: what
    importlib finds each import of each file as, and each module the rule names, in its environment."""
    project = rule["project"]
    root = fixture / project.get("root", ".")
    named, refused = named_folders(root, fixture, project, roots)
    if refused:
        return refused
    walked, refused = walk(root, project.get("ignore", []), named, project)
    if refused:
        return refused
    files, left_out, unreadable, seen = walked
    if unreadable:
        # No fixture holds one, as git stores no folder that cannot be read: the engine's own tests do.
        raise SystemExit(f"{from_cwd(project, unreadable[0])}: a folder this evaluator cannot read, which it does not judge")
    asserting, should, misplaced, conditions = False, False, [], []
    for name, args in rule["steps"]:
        if name == "should":
            asserting, should = True, True
        elif name == "that":
            asserting = False
        elif name == "expectMissing":
            continue
        elif name not in FILTERS:
            conditions.append((name, args))
        elif asserting:
            misplaced.append(name)
    # What the conditions run over: each element its file's path from the working directory, its facts
    # and the fact it is (a module is its file).
    selected, undecided, causes, first, waiting = [], [], [], {}, collections.defaultdict(dict)
    root = pathlib.Path(os.path.normpath(root))
    at_roots = [pathlib.Path(os.path.normpath(fixture / r)) for r in roots]
    seen["roots"] = under(root, at_roots)

    def at_fault(text):
        return is_broken(text, root, project, files, declarable(left_out), seen)

    imports = Project(fixture, root, project, files, left_out, seen, at_roots, resolved, named) if resolved and files else None
    if imports:
        imports.declared, imports.met, imports.settled = missing_of(rule), set(), set()
    for path in files:
        if not admitted_path(rule, path):
            continue
        if reads[str(root / path)] != "facts":
            undecided.append(no_facts(from_cwd(project, path), path, reads[str(root / path)]))
            continue
        read = facts[str(root / path)]
        elements = elements_of(rule["subject"], read)
        own, _ = module_name(root / path, at_roots)
        for element in elements:
            holds = admitted(rule, element, read, imports, str(root / path), own)
            if holds is True:
                selected.append((path, read, element))
            elif holds is not False and rule["subject"] == "exceptHandlers":
                undecided.append({
                    "file": from_cwd(project, path), "element": element["within"] or own or from_cwd(project, path), "line": element["line"],
                    "message": f"whether `{written_handler(element)}` catches broadly is not known{holds}"})
            elif holds is not False and rule["subject"] == "classes":
                for names, place in holds:
                    for cause in imports.heritage(names).causes(place, first):
                        waiting[cause["file"], cause["line"], cause["message"]][place] = imports.heritage(names).called(place)
                        undecided.append(cause)
            elif holds is not False and rule["subject"] == "calls":
                asked = next(args for name, args in rule["steps"] if name == "call")
                undecided.append({
                    "file": from_cwd(project, path), "element": element["callee"], "line": element["line"],
                    "message": f"whether `{written_call(element)}` calls {' or '.join(f'`{a}`' for a in asked)} is not known: {holds}"})
            elif holds is not False:
                asked = next(args for name, args in rule["steps"] if name == "haveDecorator")
                undecided.append({
                    "file": from_cwd(project, path), "element": element["qualname"], "line": element["first_line"],
                    "message": f"whether a decorator of `{element['qualname']}` is {' or '.join(f'`{a}`' for a in asked)} is not known: {holds}"})
    if rule["subject"] == "classes" and not rule["select"]:
        say_who_waits(undecided, waiting)
    outcome, findings, examined = [], [], len(selected)
    source_empty = not files
    selecting, excluding, broken, halves = dead_globs(rule, root, files, left_out, seen)
    asserts_nothing = bool(selected) and rule["expect"] is None and (not conditions or misplaced)
    # A rule whose every condition is that nothing is selected asserts cardinality, as the family's does (ADR-010): an empty
    # selection is what it asks for.
    absence = bool(conditions) and all(name == "notExist" for name, _ in conditions)
    faults = []
    if files and (targets_of(rule) or names_in_options(rule["steps"]) or any(name in DEFINED for name, _ in rule["steps"])):
        faults, open_ = target_faults(rule, imports, fixture, root, files, left_out, seen)
        for text, fix in names_faults(rule, imports):
            (faults if fix else open_).append((text, fix) if fix else text)
        causes += [{"file": "", "element": rule["id"] or sentence(rule), "line": 0, "message": message} for message in open_]
    # What a half of a selecting glob names and is not there: a rule of absence says as little of it as of a whole glob, and so
    # does one that is declared to select nothing.
    if not absence and rule["expect"] != "expectEmpty":
        faults = [(f"this rule's {half}", MEND_HALF) for half in halves] + faults
    said = sentence(rule)
    meant = {"because": rule["because"], "docs": rule["docs"]}
    if not asserts_nothing and conditions:
        for name, args in conditions:
            cycles = deferred = None
            first, waiting, asked = {}, collections.defaultdict(dict), []
            if name == "beFreeOfCycles" and selected:
                deferred = bool(given(name, args))
                cycles = Cycles(imports).built(reads, deferred, tuple(resolved[1]["version_info"][:2]))
            for path, read, element in selected:
                file = from_cwd(project, path)
                own, _ = module_name(root / path, at_roots)
                if cycles:
                    for at, message, cause in cycles.judge(str(root / path), file):
                        if cause:
                            causes.append({"file": at["file"], "element": at["element"], "line": at["line"], "message": message})
                        else:
                            findings.append({"rule": said, "ruleId": rule["id"], "file": file, "element": at["element"], "line": at["line"],
                                             "message": message, **meant, "suggestion": rule["suggestion"] or fix_of(name, rule, deferred)})
                    continue
                if name == "notExist":
                    found = [(*not_to_exist(rule["subject"], element, own or file), False)]
                elif name in ("notCall", "notRead"):
                    named, verb = (written_call(element), "calls") if name == "notCall" else (as_called(element), "uses")
                    held, which = imports.asks(element, str(root / path), own, args, name == "notRead", lacked=True) if element["parts"] else (False, None)
                    message = f"`{which}` is used here, which the rule forbids" if held is True and named == which else f"`{named}` {verb} `{which}`, which the rule forbids" if held is True else f"what `{named}` {verb} is not known: {held}"
                    found = [(named.removesuffix("()").removeprefix("@"), element["line"], message, held is not True)] if held else []
                elif name == "haveNameMatching!":
                    message = f"`{element['qualname']}` does not have a name matching `{pattern_said(args[0])}`"
                    found = [] if name_matches(element["qualname"].rpartition(".")[2], args[0]) else [(element["qualname"], element["first_line"], message, False)]
                elif name == "extend!":
                    heritage = imports.heritage(tuple(args))
                    place = os.path.realpath(root / path), next(at for at, each in enumerate(read["defs"]) if each is element)
                    for cause in heritage.causes(place, first, selects=False) if heritage.said[place] == UNKNOWN else []:
                        waiting[cause["file"], cause["line"], cause["message"]][place] = heritage.called(place)
                        asked.append(cause)
                    message, fix = f"`{element['qualname']}` does not extend {or_listed(args)}", f"Write {or_listed(args)} as a base of the class, or of one that it extends."
                    found = [(element["qualname"], element["first_line"], message, False, fix)] if heritage.said[place] == NO else []
                elif rule["subject"] == "variables":
                    messages = variable_hints(element, read, given(name, args), [text for *_, text in names_in_options([(name, args)]) if imports.is_at_its_word(text)],
                                              imports, str(root / path), own) if name == "haveTypeHints" else (
                        [f"`{element['qualname']}` has a type hint"] if element["annotation"] is not None else [])
                    found = [(element["qualname"], element["line"], message, False) for message in messages]
                elif name == "notBeSilent":
                    message = f"`{written_handler(element)}` is silent: it raises nothing, calls nothing and does not use the exception it catches"
                    found = [(element["within"] or own or file, element["line"], message, False)] if is_silent(element) else []
                elif name == "haveAReason":
                    found = [] if says_why(element["text"]) else [(element["text"], element["line"], f"`{element['text']}` gives no reason", False)]
                elif name in CONDITIONS:
                    found = [(element["qualname"], element["first_line"], message, False)
                             for message in CONDITIONS[name](element, read, given(name, args))]
                else:
                    targets = [(arg["chain"][0]["name"], arg["chain"][0]["args"]) for arg in args]
                    found = [(own or file, *answer) for answer in
                             imports.import_condition(name == "onlyImport", targets, str(root / path), read, own, missing_of(rule))]
                for element_name, line, message, cause, *fix in found:
                    if cause:
                        causes.append({"file": file, "element": element_name, "line": line, "message": message})
                        continue
                    findings.append({"rule": said, "ruleId": rule["id"], "file": file, "element": element_name, "line": line,
                                     "message": message, **meant,
                                     "suggestion": rule["suggestion"] or (fix or [fix_of(name, rule, False)])[0]})
            say_who_waits(asked, waiting)
            causes += asked
    if imports:
        for args in [args for name, args in rule["steps"] if name in ("extend", "extend!")]:
            if "object" in imports.heritage(tuple(args)).compiled:
                texts = ", ".join(f"'{name}'" for name in args)
                return {"refusedFor": "asks for `object`, which every class extends", "path": f"extend({texts})"}
    if rule["select"]:
        return select(rule, selected, undecided, selecting + halves, excluding, project, root, at_roots, files, left_out, at_fault)
    # A stale declaration is said whatever the project holds, as the refusal it was: of a project with no Python too.
    faults = [fault for name in stale_of(rule) for fault in [declaration_fault(rule, name, imports, fixture)] if fault] + faults
    # Of what is declared, as `target_faults` asks it: of no folder that the walk leaves out.
    faults += declared_glob_faults(rule, files, at_fault)
    if imports and imports.settled and EXCUSED:
        # What Python says of a declared import is the oracle for "missing": no file that changes itself as it runs may excuse it.
        raise SystemExit(f"{rule['id'] or sentence(rule)}: an import is settled by a declaration in a set that excuses files (`rewritten_at_run_time`): "
                         "record a declared import where Python's own run of it is compared whole")
    findings += [{"rule": said, "ruleId": rule["id"], "file": "", "element": rule["id"] or said, "line": 0, "message": fault,
                  **meant, "suggestion": f"{fix} {UNSUPPRESSABLE}", "unsuppressable": True} for fault, fix in faults]
    kept = next((args for name, args in rule["steps"] if name == "call"), None)
    if kept and selected and not (findings or causes or undecided):
        # It passes whatever it examines.
        as_texts = lambda names: ", ".join(f"'{name}'" for name in names)  # noqa: E731
        listed = lambda names: " or ".join(f"`{name}`" for name in names)  # noqa: E731
        keeps = f"call({as_texts(kept)})"
        for name, args in conditions:
            if name == "notCall" and imports.is_apart(kept, args) and imports.is_apart(args, kept):
                findings.append({
                    "rule": said, "ruleId": rule["id"], "file": "", "element": rule["id"] or said, "line": 0, **meant, "unsuppressable": True,
                    "message": f"this rule's notCall({as_texts(args)}) forbids nothing: {keeps} leaves only calls of other names",
                    "suggestion": f"To forbid {listed(args)}, take {keeps} out; to say that {listed(kept)} must be called, end with "
                                  f".expectNonEmpty() and take notCall({as_texts(args)}) out. {UNSUPPRESSABLE}"})
    # One finding for each cause, whatever asks it twice; those of subjects are what is counted.
    told = {}
    for cause in undecided + causes:
        finding = {"rule": said, "ruleId": rule["id"], **cause, **meant, **told_as(cause["message"]), "unsuppressable": True}
        told.setdefault((finding["file"], finding["line"], finding["message"]), finding)
    counted = {(cause["file"], cause["line"], told_as(cause["message"])["message"]) for cause in undecided}
    findings += told.values()
    if examined == 0:
        if source_empty:
            outcome.append("zero-loaded: " + no_python(project, left_out))
        elif absence and (broken or leaves_out_all(rule)):
            # It checked no absence: a selector of it is at fault, which outranks what it declares (bug 0460).
            outcome.append("selector-fault: " + (broken or leaves_out_all(rule)))
        elif rule["expect"] == "expectNonEmpty":
            outcome.append("unmet-expect-non-empty")
        elif absence:
            pass
        elif rule["expect"] is None and selecting and not selected:
            outcome.append("dead-glob: " + "; ".join(selecting))
        elif rule["expect"] is None and not counted:
            outcome.append("zero-examined: " + kept_nothing(rule, files, root, reads, facts, imports, at_roots))
    elif asserts_nothing:
        outcome.append("asserts-nothing: " + ("misplaced" if misplaced else "no condition" if should else "no should"))
    elif rule["expect"] == "expectEmpty":
        outcome.append("expired-expect-empty")
    outcome += [f"dead-exclusion: {site}" for site in excluding]
    return {"examined": examined, "sourceEmpty": source_empty, "undecided": len(counted), "kernel": outcome,
            "findings": findings, "red": bool(outcome or findings), "leftOut": left_out}


def say_who_waits(causes: list, waiting: dict) -> None:
    """One break is one finding, which says how many wait on it; a file that is not read is none."""
    for cause in causes:
        wait = [f"`{name}`" for name in waiting.get((cause["file"], cause["line"], cause["message"]), {}).values()]
        if wait:
            why, advice = parted(cause["message"])
            first_of = f"{', among them' if len(wait) > 2 else ':'} {' and '.join(wait[:2])}"
            cause["message"] = f"{why} ({'1 class waits' if len(wait) == 1 else f'{len(wait)} classes wait'} on it{first_of}); {advice}"


def not_to_exist(subject: str, element, module: str) -> tuple:
    """What `notExist` says of an element the filters select: its name, its line, and that it should not exist, by what a
    reader finds on that line."""
    if subject == "modules":
        name, line, shown = module, 1, module
    elif subject == "exceptHandlers":
        name, line, shown = element["within"] or module, element["line"], written_handler(element)
    elif subject == "comments":
        name, line, shown = element["text"], element["line"], element["text"]
    elif subject in ("calls", "references"):
        name, line = as_called(element), element["line"]
        shown = written_call(element) if subject == "calls" else name
    else:
        name, line, shown = element["qualname"], element.get("first_line", element["line"]), element["qualname"]
    return name, line, f"`{shown}` should not exist"


def kept_nothing(rule, files, root, reads, facts, imports, at_roots) -> str:
    """Which of the rule's filters, in the order they are written, was the first to leave none of its subjects, and what to do
    about it, of a rule that examined nothing over files that were read and left nothing undecided (bug 0858)."""
    def subjects(count):
        if rule["subject"] == "classes":
            return "class" if count == 1 else "classes"
        every = "`type: ignore` comments" if rule["subject"] == "comments" else words(rule["subject"])
        return every[:-1] if count == 1 else every
    read = [path for path in files if reads[str(root / path)] == "facts"]
    # Of the comments a rule reads, the one kind it may ask for: a waiver is no subject of it.
    left = [(path, element) for path in read for element in elements_of(rule["subject"], facts[str(root / path)])
            if rule["subject"] != "comments" or element["kind"] == "type_ignore"]
    if not left:
        return (f"the {python_said(len(read))} read {'holds' if len(read) == 1 else 'hold'} no {subjects(1)}; "
                "give project({ root }) the folder the rule is about")
    among, others = f"in the {python_said(len(read))} read", [step for step in rule["steps"] if step[0] not in FILTERS]
    for name, args in rule["steps"]:
        if name not in FILTERS:
            continue
        before, alone = len(left), {**rule, "steps": [[name, args], *others]}
        left = [(path, element) for path, element in left if admitted_path(alone, path) and admitted(
            alone, element, facts[str(root / path)], imports, str(root / path), module_name(root / path, at_roots)[0]) is not False]
        given_ = ', '.join(pattern_said(arg) if isinstance(arg, dict) else f"'{arg}'" for arg in args)
        written = f"`{name}({given_})`"
        if not left:
            does = {"haveDecorator": "is decorated with", "call": "calls", "extend": "extends"}.get(name)
            passes = f"{does} " + " or ".join(filter(None, [", ".join(f"`{arg}`" for arg in args[:-1]), f"`{args[-1]}`"])) if does else f"passes {written}"
            none = f"the only {subjects(1)} {among} is not one that" if before == 1 else f"none of the {before} {subjects(before)} {among}"
            return f"{none} {passes}; correct the {('name' if len(args) == 1 else 'names') if does else 'filter'}"
        among = f"left by {written}"
    raise SystemExit(f"{rule['id']}: examined nothing, and each of its filters leaves a subject")


def select(rule, selected, undecided, selecting, excluding, project, root, at_roots, files, left_out, at_fault):
    """What `.select()` hands back: the elements the filters hold of, or why it cannot: it reports no
    finding, so it refuses what a rule would report (ADR-021 clause 6)."""
    stale = stale_of(rule)
    if stale:
        return {"refusedFor": "select() cannot answer: a declaration of the rule names no target and no step", "path": f"expectMissing('{stale[0]}')"}
    for fault, _ in declared_glob_faults(rule, files, at_fault):
        return {"refusedFor": f"select() cannot answer: {fault}", "path": ""}
    if undecided:
        return {"refusedFor": "select() cannot answer: a predicate cannot judge a subject", "path": undecided[0]["message"]}
    dead = excluding + ([] if rule["expect"] == "expectEmpty" else selecting)
    if dead:
        return {"refusedFor": "select() cannot answer: a glob of the rule matches no file", "path": dead[0].replace(" matches no file, so it leaves nothing out — ", " matches no file: ").replace(" matches no file, so it selects nothing — ", " matches no file: ")}
    elements = []
    for path, _, element in selected:
        file = from_cwd(project, path)
        if rule["subject"] == "modules":
            elements.append({"element": module_name(root / path, at_roots)[0] or file, "file": file, "line": 1})
        elif rule["subject"] in ("exceptHandlers", "comments"):
            name = element["text"] if "text" in element else element["within"] or module_name(root / path, at_roots)[0] or file
            elements.append({"element": name, "file": file, "line": element["line"]})
        else:
            name = element.get("qualname") or as_called(element)
            elements.append({"element": name, "file": file, "line": element.get("first_line", element["line"])})
    return {"selected": elements, "sourceEmpty": not files, "leftOut": left_out}


def python_paths(folder: pathlib.Path):
    """Every `.py` path under the fixture CPython is asked about: files and links to files; a link to
    a folder not entered."""
    for entry in os.scandir(folder):
        if entry.is_dir(follow_symlinks=False):
            yield from python_paths(pathlib.Path(entry.path))
        elif entry.name.endswith(".py"):
            yield entry.path


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def tree_digest(folder: pathlib.Path) -> str:
    """A folder's bytes as one digest, as the runner computes it: each entry by its path from the
    folder (`/`, in byte order), its kind and what it holds (a file's SHA-256, a link's target),
    links not followed. A fixture holds nothing git does not store, or a fresh checkout would not be what
    was recorded: an empty folder stops the recording (the crate's own tests make such a folder)."""
    entries = []

    def walk(at: pathlib.Path, rel: str):
        held = list(os.scandir(at))
        if not held:
            raise SystemExit(f"{at} is an empty folder, which git does not store: remove it, or put a file in it")
        for entry in held:
            path = f"{rel}/{entry.name}" if rel else entry.name
            if entry.is_symlink():
                entries.append((path, "link", os.readlink(entry.path)))
            elif entry.is_dir():
                entries.append((path, "dir", ""))
                walk(pathlib.Path(entry.path), path)
            else:
                entries.append((path, "file", sha256(pathlib.Path(entry.path).read_bytes())))

    walk(folder, "")
    entries.sort(key=lambda e: e[0].encode())
    return sha256("".join(f"{p}\0{k}\0{v}\n" for p, k, v in entries).encode())


def interpreter(python: str, script: str, stdin: str = "") -> str:
    return subprocess.run([python, "-I", "-B", "-c", script], input=stdin, check=True, capture_output=True,
                          text=True, cwd="/").stdout


def named_modules(plan) -> list:
    """The dotted names a plan's `modulesNamed` and `haveDecorator` name, for importlib to find."""
    names = [text for step in plan["chain"][1:] for arg in step["args"] if isinstance(arg, dict) for call in arg.get("chain", [])
             if call["name"] == "modulesNamed" for text in call["args"] if dotted(text)]
    return names + defined_names(plan) + [text for step in plan["chain"][1:] if step["name"] == "haveDecorator" for text in step["args"] if dotted(text)]


def defined_names(plan) -> list:
    """The dotted names a plan's steps ask for of what modules define."""
    steps = [(step["name"], step["args"]) for step in plan["chain"][1:]]
    return [text for name, args in steps if name in DEFINED for text in args if dotted(text)] + [text for *_, text in names_in_options(steps)]


# Runs in the interpreter being recorded, over its own standard library: whether it has each dotted name of a
# list, as a file its finders find, or only as a module another puts in `sys.modules` (`os.path`).
STDLIB = r"""
import importlib, json, sys, warnings
from importlib import machinery
warnings.simplefilter("ignore")
out = {}
asked = json.load(sys.stdin)
for star in [name for name in asked if name.endswith(".*")]:
    asked.remove(star)
    try:
        module = importlib.import_module(star[:-2])
        asked += [f"{star[:-2]}.{name}" for name in dir(module) if f"{star[:-2]}.{name}" in sys.modules]
    except ImportError:
        pass
for name in asked:
    parent = name.rpartition(".")[0]
    try:
        path = getattr(importlib.import_module(parent), "__path__", None)
        # A module that is no package holds none: what is under its name is put there, frozen or not.
        found = path is not None and (machinery.FrozenImporter.find_spec(name) or machinery.PathFinder.find_spec(name, list(path)))
        out[name] = "file" if found else "provided" if name in sys.modules else "missing"
    except ImportError:
        out[name] = "missing"
print(json.dumps(out))
"""


# Runs in the interpreter being recorded, with the roots and the path of a case before its own: whether the module each
# dotted name of a list lies in, the longest that is imported, has the first name past it.
DEFINED_HERE = r"""
import abc, ast, contextlib, dataclasses, functools, importlib, sys, typing, warnings
warnings.simplefilter("ignore")
asked = ast.literal_eval(sys.stdin.read())
sys.path[:] = asked["search"] + [path for path in sys.path if "site-packages" not in path]
out = {}


def holds(held, name):
    # A `__getattr__` that raises gives nothing, as one that is not there.
    try:
        return hasattr(held, name)
    except Exception:
        return False


# What an object of a class has by a name (bug 0898). The classes, and those above each, are Python's own, as it made them; what each
# one's source says of the name is read of it.
KEEP = [abc.abstractmethod, contextlib.asynccontextmanager, contextlib.contextmanager, functools.cache, functools.lru_cache,
        functools.singledispatchmethod, functools.wraps, typing.final, typing.no_type_check, typing.overload, typing.override]
KEEP += [warnings.deprecated] if hasattr(warnings, "deprecated") else []
KEEP_CLASS = [dataclasses.dataclass, functools.total_ordering, typing.final, typing.runtime_checkable]
# What two classes say of a name in two ways is the last of these.
SAID = ["an attribute", "a method", "a property"]
# What only reads a class it is given: by its own name, and read off something else.
ASKS = {"callable", "cast", "getattr", "hasattr", "hash", "id", "isinstance", "issubclass", "print", "repr", "str", "super"}
ASKS_OF = {"__new__", "cast", "format"}
FUNCTIONS = (ast.FunctionDef, ast.AsyncFunctionDef)


def statements(body):
    # Those of a body, and of each `if`, `try`, `with` and `for` in it.
    for each in body:
        yield each
        if not isinstance(each, (*FUNCTIONS, ast.ClassDef)):
            inner = [one for field in ("body", "orelse", "finalbody") for one in getattr(each, field, ())]
            yield from statements(inner + [one for handler in getattr(each, "handlers", ()) for one in handler.body])


class Source:
    '''The source of a class: its module's tree, each node with what is around it.'''

    def __init__(self, kind):
        self.module = sys.modules.get(kind.__module__)
        file = getattr(self.module, "__file__", None)
        self.written = None
        if not file or not file.endswith(".py") or "<locals>" in kind.__qualname__:
            return
        self.tree, self.around = ast.parse(open(file, "rb").read()), {}
        for node in ast.walk(self.tree):
            self.around.update({child: node for child in ast.iter_child_nodes(node)})
        held = [self.tree]
        for part in kind.__qualname__.split("."):
            held = [each for one in held for each in statements(one.body) if isinstance(each, ast.ClassDef) and each.name == part]
        self.written = held or None

    def over(self, node):
        while node in self.around:
            node = self.around[node]
            yield node

    def receiver(self, node):
        '''The first parameter of the method around a node, and whether it is one of the class.'''
        method = next((each for each in self.over(node) if isinstance(each, FUNCTIONS) and isinstance(self.around[each], ast.ClassDef)
                       or isinstance(each, FUNCTIONS) and any(each in statements(one.body) for one in self.written)), None)
        first = [*method.args.posonlyargs, *method.args.args][:1] if method else []
        return (first[0].arg if first else None), method is not None and any(method in statements(one.body) for one in self.written)

    def is_object(self, node):
        return isinstance(node, ast.Name) and self.receiver(node) == (node.id, True)

    def is_class(self, node):
        if isinstance(node, ast.Name):
            inside = any(each in self.written for each in self.over(node))
            return node.id != "self" and (node.id == self.written[0].name or node.id == "__class__" and inside or self.is_object(node))
        of = self.type_of(node)
        return of is not None and self.is_object(of)

    def type_of(self, node):
        if isinstance(node, ast.Attribute) and node.attr == "__class__":
            return node.value
        named = isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == "type"
        return node.args[0] if named and len(node.args) == 1 else None

    def is_handed_on(self, node):
        '''Whether what reads the class may give it names, or hand it to what does.'''
        up = self.around[node]
        while isinstance(up, ast.Tuple):
            node, up = up, self.around[up]
        if isinstance(up, ast.keyword):
            node, up = up, self.around[up]
        if isinstance(up, ast.Call):
            return node is not up.func and getattr(up.func, "id", None) not in ASKS and getattr(up.func, "attr", None) not in ASKS_OF
        if isinstance(up, ast.BinOp) and isinstance(up.op, ast.Mod):
            return False
        if isinstance(node, ast.Tuple):
            return True
        if isinstance(up, (ast.ClassDef, ast.Raise, ast.ExceptHandler, ast.Compare, ast.Attribute)):
            return False
        annotated = any(node is each for each in (getattr(up, "annotation", None), getattr(up, "returns", None)))
        return not (annotated or isinstance(up, ast.Subscript) and node is up.value)

    def says(self, name):
        '''What the class's own source says of `name`: what it is, `nothing`, `unread`; and whether the class, and an object of it,
        may have more.'''
        if not self.written:
            return "unread", True, True
        here = [each for one in self.written for each in statements(one.body)]
        defs = [each for each in here if isinstance(each, (*FUNCTIONS, ast.ClassDef)) and each.name == name]
        noted = [each for each in here if isinstance(each, ast.AnnAssign) and getattr(each.target, "id", None) == name]
        bound = [node for each in here if not isinstance(each, (*FUNCTIONS, ast.ClassDef)) for node in ast.walk(each)
                 if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store) and node.id == name
                 or isinstance(node, ast.alias) and (node.asname or node.name.partition(".")[0]) == name]
        answers = [None if isinstance(each, ast.ClassDef) else self.of_a_function(each) for each in defs]
        if None in answers or len(bound) > len(noted) or any(each.value or "ClassVar" in ast.unparse(each.annotation) for each in noted):
            return "unread", True, True
        if answers:
            return max(answers, key=SAID.index), False, False
        nodes = list(ast.walk(self.tree))
        to_class = any(self.is_class(node) and not isinstance(getattr(node, "ctx", None), ast.Store) and self.is_handed_on(node) for node in nodes)
        stores = [node.value for node in nodes if isinstance(node, ast.Attribute) and node.attr == name and isinstance(node.ctx, ast.Store)]
        slots = [each for each in here if isinstance(each, ast.Assign) and any(getattr(to, "id", None) == "__slots__" for to in each.targets)]
        texts = [node for each in slots for node in ast.walk(each.value) if isinstance(node, ast.expr)]
        of_self = [on for on in stores if self.is_object(on) and not self.is_class(on)]
        others = [on for on in stores if on not in of_self and not (isinstance(on, ast.Name) and self.receiver(on)[0] == on.id)]
        if any(self.is_class(on) or self.type_of(on) for on in stores) or to_class and others:
            return "unread", True, True
        to_object = any(not isinstance(node, (ast.Constant, ast.Tuple, ast.List, ast.Set, ast.Dict)) for node in texts)
        methods = {each.name for each in here if isinstance(each, FUNCTIONS)}
        to_object = to_object or any(self.gives(node) for node in nodes) or bool(methods & {"__getattr__", "__getattribute__"})
        to_class = to_class or "__init_subclass__" in methods or not self.is_plain()
        has = noted or of_self or any(getattr(node, "value", None) == name for node in texts)
        return "an attribute" if has else "nothing", to_class, to_object

    def gives(self, node):
        '''Whether a node gives an object of the class, or the class, a name that it does not spell.'''
        inside = any(each in self.written for each in self.over(node))
        its = lambda each: self.is_object(each) or self.is_class(each)
        if isinstance(node, ast.Attribute):
            return node.attr == "__dict__" and its(node.value) or node.attr == "__setattr__" and inside
        called = isinstance(node, ast.Call) and getattr(node.func, "id", getattr(node.func, "attr", None))
        return called in ("exec", "eval") and inside or called in ("setattr", "vars") and bool(node.args) and its(node.args[0])

    def is_plain(self):
        made = [self.made(each) for one in self.written for each in one.decorator_list]
        keywords = [each for one in self.written for each in one.keywords]
        return all(any(it is keep for keep in KEEP_CLASS) for it in made) and all(
            each.arg == "metaclass" and self.made(each.value) is abc.ABCMeta for each in keywords)

    def made(self, node):
        while isinstance(node, ast.Call):
            node = node.func
        try:
            return eval(ast.unparse(node), vars(self.module))
        except Exception:
            return None

    def of_a_function(self, node):
        if [arg.arg for arg in [*node.args.posonlyargs, *node.args.args][:1]] != ["self"]:
            return None
        said = "a method"
        for each in node.decorator_list:
            if isinstance(each, ast.Attribute) and isinstance(each.value, ast.Name) and each.attr in ("setter", "getter", "deleter"):
                said = "a property"
                continue
            made = self.made(each)
            if made in (property, functools.cached_property):
                said = "a property"
            elif not any(made is keep for keep in KEEP):
                return None
        return said


def of_an_object(held, parts):
    if len(parts) < 2 or parts[-1].startswith("__") and parts[-1].endswith("__"):
        return None
    name = parts[-1]
    for part in parts[:-1]:
        held = getattr(held, part, None)
    waiting, met, said = [held], [object, typing.Generic, typing.Protocol, abc.ABC], []
    of_class = of_object = False
    while waiting:
        kind = waiting.pop()
        if kind in met:
            continue
        met.append(kind)
        if not isinstance(kind, type):
            return None
        says, *more = Source(kind).says(name)
        if says == "unread":
            return None
        said += [says] if says != "nothing" else []
        of_class, of_object = of_class or more[0], of_object or more[1]
        if says in ("nothing", "an attribute"):
            if "." in kind.__qualname__:
                return None
            waiting += kind.__bases__
    if not said:
        return None if of_class or of_object or name in ("mro", "register") else "nothing"
    most = max(said, key=SAID.index)
    return None if most == "an attribute" and of_class else most


for name in asked["names"]:
    parts = name.split(".")
    for n in range(len(parts), 0, -1):
        module = ".".join(parts[:n])
        try:
            held = importlib.import_module(module)
        except BaseException:
            continue
        out[name] = {"module": module, "holds": n == len(parts) or holds(held, parts[n]), "of_an_object": of_an_object(held, parts[n:])}
        break
print("\n" + repr(out))
"""


def orders_of(roots: list) -> list:
    """Every order the roots can come in, the order given first."""
    if len(roots) > 4:
        raise SystemExit(f"{len(roots)} roots: every order of them is asked of importlib, which is not done for more than 4")
    return [list(order) for order in itertools.permutations(roots)]


def probed(names, python: str, at: list, path: list, cwd: str) -> dict:
    """What importlib finds each module name as, its parents among them."""
    every = sorted({".".join(name.split(".")[:n]) for name in names for n in range(1, name.count(".") + 2)})
    # Asked by an `import` statement of each, which a name with a keyword in it (`locale.is`) cannot be.
    every = [name for name in every if not any(keyword.iskeyword(part) or not part.isidentifier() for part in name.split("."))]
    with tempfile.TemporaryDirectory(prefix="eess-py-rules-") as tmp:
        probe = pathlib.Path(tmp).resolve() / "probe.py"
        probe.write_text("".join(f"import {name}\n" for name in every), encoding="utf-8")
        rows = load("resolve").ask(python, at, path, [str(probe)], cwd, None)["imports"][str(probe)]
    return {row["module"]: row for row in rows}


def resolutions(python: str, fixture: pathlib.Path, roots: list, environment: dict, facts: dict, named: list, defined: tuple = ()):
    """What importlib finds, under each order of the roots: each import of the files of `facts`, and each
    module it, a rule (`named`), a decorator or a file's own name names (`resolve.py`'s oracle); with the
    environment, its path read from `fixture`, and whether Python's own standard library has each dotted name of it."""
    path = [os.path.normpath(fixture / entry) for entry in environment["sys_path"]]
    at_roots = [pathlib.Path(os.path.normpath(fixture / root)) for root in roots]
    by_file = {os.path.realpath(file): read for file, read in facts.items()}

    def read_in(order: list) -> Reading:
        found = load("resolve").ask(python, order, path, list(facts), str(fixture), None)["imports"]
        rows = [row for rows in found.values() for row in rows]
        names = {*named, *(row["module"] for row in rows if row["module"]), *(row["submodule"]["module"] for row in rows if row["submodule"])}
        # And what each takes of its module, which may be a module no finder finds.
        names |= {f"{row['module']}.{row['name']}" for row in rows if row["module"] and row["name"] not in (None, "*")}
        # And each module that a file which is one only by the path takes all of.
        held_by = {file: by_the_path(file, [pathlib.Path(entry) for entry in path], environment["extension_suffixes"])
                   for file in facts if module_name(pathlib.Path(file), at_roots)[0] is None}
        stars = {absolute_module(row, *by) for file, by in held_by.items() for row in facts[file]["imports"] if row["level"] and row["name"] == "*"} - {None}
        for file, read in facts.items():
            own, package = module_name(pathlib.Path(file), at_roots)
            names |= {own} if own else set()
            if own is None:
                # A file that is a module only by the path: what its relative imports mean.
                by_path = by_the_path(file, [pathlib.Path(entry) for entry in path], environment["extension_suffixes"])
                for row in read["imports"]:
                    module = absolute_module(row, *by_path) if row["level"] else None
                    names |= {module, *([f"{module}.{row['name']}"] if row["name"] not in (None, "*") else [])} if module else set()
            # What a call may import by the one text it is given.
            names |= {call["text"] for call in read["calls"] if call["text"] and dotted(call["text"]) and call["parts"]
                      and (call["qualified"] or call["parts"][-1]).rpartition(".")[2] in ("import_module", "__import__")}
            # What Python itself puts under a module of its own is in no folder: asked of Python, below.
            names |= {f"{row['module']}.{row['name']}" for row in read["imports"] if row["name"] and row["name"] != "*" and not row["level"]
                      and row["module"].partition(".")[0] in environment["stdlib_module_names"]}
            # Each name of a file: a rule asks what its calls and its reads name, and an import what imports by name.
            for reference in [*read["references"], *(call for call in read["calls"] if call["parts"])]:
                if reference["qualified"]:
                    names.add(reference["qualified"])
                for at in reference["imports"]:
                    module = absolute_module(read["imports"][at], own, package)
                    names |= {".".join(filter(None, [module, read["imports"][at]["name"], *reference["parts"][1:]]))} if module else set()
                names |= {f"{star}.{'.'.join(reference['parts'])}" for row in read["imports"] if row["name"] == "*" and reference["declined"]
                          for star in [absolute_module(row, own, package)] if star}
        # What a `*` import may take of a package: what its `__all__` names, and each module its folder holds.
        inits = {os.path.realpath(file): read for file, read in facts.items()}
        for row in rows:
            if row["name"] == "*" and row["found"] == "file" and row["package"]:
                read = inits.get(os.path.realpath(row["path"]))
                listed = [name for change in read["all"] for name in change["names"] or []] if read else []
                imported = [each["module"][len(row["module"]) + 1:].partition(".")[0] for file, rows_ in found.items()
                            if os.path.realpath(file) == os.path.realpath(row["path"]) for other in rows_ for each in (other, other["submodule"])
                            if each and each["module"] and each["module"].startswith(row["module"] + ".")]
                held = child_names([os.path.dirname(row["path"])], environment["extension_suffixes"])
                names |= {f"{row['module']}.{name}" for name in [*listed, *imported, *held]}
        for star in stars:
            answer = probed({star}, python, order, path, str(fixture))[star]
            folders = answer["portions"] if answer["found"] == "namespace" else [os.path.dirname(answer["path"])] if answer.get("package") else []
            names |= {star, *(f"{star}.{child}" for child in child_names(folders, environment["extension_suffixes"]))}
        # What each module of the project that is found imports, by the name it is found by.
        # By its source, where an extension was built beside it.
        source = lambda at: os.path.realpath(beside(pathlib.Path(at), environment["extension_suffixes"]) or at)  # noqa: E731
        finds, asked_of = probed(names, python, order, path, str(fixture)), set()
        while new := {(answer["module"], answer["path"]) for answer in finds.values()
                      if answer["found"] == "file" and source(answer["path"]) in by_file} - asked_of:
            asked_of |= new
            rows_in = [(module, at, row) for module, at in new for row in by_file[source(at)]["imports"]]
            inside = {name for module, at, row in rows_in for name in inside_names(module, at, row)}
            if inside - set(finds):
                names |= inside
                finds = probed(names, python, order, path, str(fixture))
            # And each module a `*` import there may find loaded.
            for star in {name for module, at, row in rows_in if row["name"] == "*" for name in inside_names(module, at, row)}:
                answer = finds.get(star, {"found": "not-found"})
                folders = answer["portions"] if answer["found"] == "namespace" else [os.path.dirname(answer["path"])] if answer.get("package") else []
                names |= {f"{star}.{child}" for child in child_names(folders, environment["extension_suffixes"])}
            if names - set(finds):
                finds = probed(names, python, order, path, str(fixture))
        zipped = next((at for at, entry in enumerate(path) if os.path.isfile(entry)), None)
        return Reading(found, finds, lambda more: probed(more, python, order, path, str(fixture)), zipped,
                       lambda folder, more: probed(more, python, [*order, folder], path, str(fixture)))

    # Each order asks Python on its own, and four roots come in 24.
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        readings = list(pool.map(read_in, orders_of([str(root) for root in at_roots])))
    dotted_names = sorted({name for name in readings[0].finds if "." in name and name.partition(".")[0] in environment["stdlib_module_names"]})
    taken = sorted({row["module"] + ".*" for read in facts.values() for row in read["imports"] if row["name"] == "*" and not row["level"]
                    and row["module"].partition(".")[0] in environment["stdlib_module_names"]})
    stdlib = json.loads(interpreter(python, STDLIB, json.dumps(dotted_names + taken))) | {"python": python}
    if defined:
        ran = interpreter(python, DEFINED_HERE, repr({"search": [*map(str, at_roots), *path], "names": sorted(defined)}))
        stdlib["defined"] = {name: {"holds": False, "of_an_object": None} for name in defined} | ast.literal_eval(ran.strip().splitlines()[-1])
    return readings, {**environment, "sys_path": path}, stdlib, facts


# Runs in the interpreter being recorded: each import statement of a list executed, as the module that holds
# it, with the roots and the path of a case before Python's own standard library: what it bound, or how it
# raised. Read as a Python literal, for a `json` imported here would answer for the fixture's.
RAN = r"""
import ast, importlib, importlib.machinery as machinery, importlib.util, sys, types, warnings

asked = ast.literal_eval(sys.stdin.read())
warnings.simplefilter("ignore")
sys.dont_write_bytecode = True
sys.path[:] = asked["search"] + [p for p in sys.path if "site-packages" not in p]
keep = set(sys.modules)


def file_of(module):
    # None for a module no file holds: a namespace package, the interpreter's own.
    return getattr(module, "__file__", None)


def run(own, package, statement, module, name, asname):
    for loaded in set(sys.modules) - keep:
        del sys.modules[loaded]
    parent = own if package else own.rpartition(".")[0] if own else ""
    try:
        # A package's own `__init__` is what runs, so it is there and has bound nothing yet.
        around = own.rpartition(".")[0] if package else parent
        if around:
            importlib.import_module(around)
        for ran in [m for m in sys.modules if package and f"{m}.".startswith(own + ".")]:
            del sys.modules[ran]
        if package:
            sys.modules[own] = importlib.util.module_from_spec(importlib.util.find_spec(own))
    except BaseException as error:
        return {"parent": type(error).__name__}
    inside = {"__name__": own or "__main__", "__package__": parent,
              "__spec__": machinery.ModuleSpec(own or "x", None, is_package=package)}
    there = set(sys.modules)
    try:
        exec(statement, inside)
    except (ImportError, AttributeError) as error:
        # A module that was found, and raised as it ran, is not this import's error: the trace enters its file.
        # Nor is an extension that is found and is no library: a fixture's are empty.
        at, mine = error.__traceback__, not str(getattr(error, "path", None)).endswith(tuple(machinery.EXTENSION_SUFFIXES))
        while at:
            mine = mine and at.tb_frame.f_code.co_filename.startswith("<")
            at = at.tb_next
        # Whether the module has no such name and a `__getattr__` of its own, which Python then asked, and which gave none (bug 0935).
        holds = vars(sys.modules[module]) if module in sys.modules else {}
        return {"raised" if mine else "other": type(error).__name__, "asked": name not in holds and callable(holds.get("__getattr__"))}
    except BaseException as error:
        return {"other": type(error).__name__}
    # What the statement took: the module itself, or the one it took a name of. And each package over it, which ran for
    # it, or had run before, for what its own package imports.
    over = [".".join(module.split(".")[:n]) for n in range(1, module.count(".") + 2)]
    over = [each for each in over if not f"{own or ''}.".startswith(each + ".") and hasattr(sys.modules[each], "__path__")]
    ran = [file_of(sys.modules[each]) for each in over if each not in there]
    before = [file_of(sys.modules[each]) for each in over if each in there]
    took = [file_of(sys.modules[module])]
    if name is None:
        return {"bound": {module: file_of(sys.modules[module])}, "took": took + ran, "held": before}
    # A `*` import takes each module its package's scope holds by then: one loaded before it, by another
    # import, is that import's.
    there_as = sys.modules.get(f"{module}.{name}")
    if name != "*" and there_as is not None and inside[asname or name] is there_as:
        return {"bound": {f"{module}.{name}": file_of(there_as)}, "took": [file_of(there_as)] + ran, "held": before}
    bound = [inside[asname or name]] if name != "*" else [
        v for k, v in inside.items() if not k.startswith("__") and getattr(v, "__name__", None) not in there]
    modules = {m.__name__: file_of(m) for m in bound if type(m) is types.ModuleType}
    # And what it takes that another import loaded before it, which may be what it depends on as well.
    held = [file_of(v) for v in inside.values() if name == "*" and type(v) is types.ModuleType and v.__name__.startswith(module + ".")]
    return {"bound": modules, "took": took + ([file for m, file in modules.items() if m.startswith(module + ".")] if name == "*" else []) + ran, "held": held + before}


def more(own, package, statement, named):
    # What a call that imports by name loads beside what its reading names: the modules that are there after the call, as the
    # file writes it, and were not after each module the reading names was imported by its name. What those modules import
    # themselves is there both times, so what is left is what the call alone asked for.
    for loaded in set(sys.modules) - keep:
        del sys.modules[loaded]
    parent = own if package else own.rpartition(".")[0] if own else ""
    try:
        around = own.rpartition(".")[0] if package else parent
        if around:
            importlib.import_module(around)
        for ran in [m for m in sys.modules if package and f"{m}.".startswith(own + ".")]:
            del sys.modules[ran]
        if package:
            sys.modules[own] = importlib.util.module_from_spec(importlib.util.find_spec(own))
    except BaseException:
        # Not asked: the module that makes the call does not load here.
        return None
    for name in named:
        try:
            importlib.import_module(name)
        except BaseException:
            pass
    there = set(sys.modules)
    inside = {"__name__": own or "__main__", "__package__": parent,
              "__spec__": machinery.ModuleSpec(own or "x", None, is_package=package)}
    try:
        exec(statement, inside)
    except BaseException:
        pass
    return {name: file_of(sys.modules[name]) for name in set(sys.modules) - there if sys.modules.get(name) is not None}


# One line, the last: what a module prints as it runs comes before it.
loaded = [more(*job) for job in asked.get("calls", [])]
print("\n" + repr(([run(*job) for job in asked["jobs"]], loaded)))
"""


# Runs in the interpreter being recorded, with the roots and the path of a case: each module of a list imported, with
# nothing of the project loaded before it; and for each that raises for a module only partly run, that module's file. Which that is, Python's
# own error and frames say, never the words of the error: the module the name was asked of, or, where the name is a submodule that was
# running, that one (bug 0884). `lib` is said to have no `db`, in what `lib.db` loads, and what is on a cycle is `lib.db`.
CIRCULAR = r"""
import ast, importlib, sys, types, warnings

asked = ast.literal_eval(sys.stdin.read())
warnings.simplefilter("ignore")
sys.dont_write_bytecode = True
sys.path[:] = asked["search"] + [p for p in sys.path if "site-packages" not in p]
keep, out = set(sys.modules), []
for name in asked["names"]:
    for loaded in set(sys.modules) - keep:
        del sys.modules[loaded]
    try:
        importlib.import_module(name)
    except BaseException as error:
        # Each module that was running, by the frame that ran it, with its file: asked for by its name, its package would run again.
        at, running, last = error.__traceback__, {}, None
        while at:
            last = at.tb_frame.f_code
            if last.co_name == "<module>":
                running[at.tb_frame.f_globals.get("__name__")] = last.co_filename
            at = at.tb_next
        asked_of = error.obj.__name__ if isinstance(error, AttributeError) and isinstance(error.obj, types.ModuleType) else \
            error.name if isinstance(error, ImportError) and not isinstance(error, ModuleNotFoundError) else None
        under = f"{asked_of}.{error.name}" if isinstance(error, AttributeError) else None
        half = next((each for each in (under, asked_of) if each in running), None)
        # A module that takes a name of itself, and has none, is said to be partly run too: no cycle.
        if half and last.co_filename != running[half]:
            out.append((name, half, running[half], half == under))
print("\n" + repr(out))
"""


def fails_as_a_cycle(python: str, project: "Project", order: list, reading: Reading, facts: dict, path: list, outside: dict) -> tuple:
    """Each module that Python does not load for a module only partly run, where this evaluator reads that module to be on
    no cycle, whenever its imports are made. Python's own error says there is one. And how many were asked about: each `half` run, and
    of them each `submodule` that its package has not got yet."""
    cycles, to, any_to = Cycles(project), {}, set()
    # Whenever its imports are made, and a lazy one is made at last.
    cycles.deferred, cycles.minor = False, tuple(project.environment["version_info"][:2])
    for file, read in facts.items():
        own, _ = module_name(pathlib.Path(file), project.roots)
        code = os.path.realpath(file)
        for _, row in [*((None, row) for row in read["imports"]), *project.by_name(file, read, own)]:
            if row is None or row["module"] == "__future__" and not row["level"] or row["type_checking"]:
                any_to |= {code} if row is None else set()
                continue
            named = project.things(project.located(row, file, own), reading, file)
            ways, any_, _ = cycles.one(named, row["name"] == "*", file, "")
            to.setdefault(code, set()).update(*ways)
            # Where a package sets its own path another file may be found first, and the reading says so (bug 0970).
            moved = any(thing.get("replaced") or thing.get("spans") for thing in [named["module"], *named["others"]])
            any_to |= {code} if any_ or moved else set()
        for _, _, doubt, rows in cycles.through_imports(read, file, own):
            for row in rows:
                ways, any_, _ = cycles.one(project.things(row, reading, file), False, file, "")
                to.setdefault(code, set()).update(*ways)
                any_to |= {code} if any_ or doubt else set()
    owns = {module_name(pathlib.Path(file), project.roots)[0] for file in facts} - {None, "__main__"}
    search = [*map(str, order), *path]
    out = interpreter(python, CIRCULAR, repr({"search": search, "names": sorted(owns)}))
    wrong, counted = [], collections.Counter()
    for name, half, at, under in ast.literal_eval(out.strip().splitlines()[-1]):
        real = at and os.path.realpath(at)
        # What is installed is on no cycle of the project's, for it imports none of it.
        if at and project.place(at, False)["owner"] != "project":
            continue
        # A package that adds folders to its own path may load a file of another root, by a name that a module of its own root
        # has too (bug 0746): not read.
        over = reading.find(half.rpartition(".")[0]) if "." in half else {"found": "not-found"}
        if over["found"] == "file" and over["package"] and project.path_use(over, reading.finds) != own_path.READS:
            continue
        # A module a zip archive on the path may hold is declined, a cause, whatever Python finds (bug 0844).
        if reading.find(half)["found"] == "not-found" and "on the path is a file" in (project.why_declined(half, reading.finds) or ""):
            continue
        counted["half"] += 1
        counted["submodule"] += under
        met = closure(to, real) if real in to else {real}
        if real not in met and not (met | {real}) & any_to:
            # What a file that changes itself as it runs leads to is not read (ADR-026): the case set names each such file.
            rewritten = (met | {real}) & set(outside)
            for each in rewritten if len(rewritten) == 1 else ():
                outside[each] += 1
            for each in rewritten if len(rewritten) > 1 else ():
                BESIDE.setdefault(each, set()).update(rewritten - {each})
            if rewritten:
                counted["excused"] += 1
                continue
            wrong.append(f"{name}, the roots {[os.path.basename(root) for root in order]}: Python finds `{half}` only partly run, and no cycle goes through it")
    return wrong, counted


# The files of `rewritten_at_run_time` that each stood beside on the way of a difference, never alone: said where one is not needed.
BESIDE: dict = {}


def call_as_written(file: str, row: dict) -> str:
    """The call of a function that imports by name, as the file writes it, for Python to run: the name, and the package, the `fromlist`
    and the level that Python reads it by, each as its own text in the source, so that Python and not this evaluator says what the call
    imports. What Python does not read the import from (`globals`, `locals`, the package of an absolute name) is given as the module's
    own, or none: a name of the file that is bound nowhere in the run would raise for no reason of the import. Of a `fromlist`, the name
    asked for is then taken of what the call gives, as the statement that the reading stands for takes it. A plugin's module is
    imported as pytest imports it."""
    if "by_pytest" in row:
        return f"import importlib\n_held = importlib.import_module({row['module']!r})"
    line, col, parts, function = row["by"]
    source = pathlib.Path(file).read_text(encoding="utf-8-sig")
    calls = [node for node in ast.walk(ast.parse(source)) if isinstance(node, ast.Call) and (node.lineno, node.col_offset) == (line, col)
             and tuple(dotted_names(node.func) or ()) == parts]
    if len(calls) != 1:
        raise SystemExit(f"{file}:{line}: the call read as an import by name is not found in the source once, so Python cannot run it as written")
    call, parameters = calls[0], ("name", "package") if function == "import_module" else ("name", "globals", "locals", "fromlist", "level")
    named = {keyword.arg: keyword.value for keyword in call.keywords}

    def given(at: int) -> str | None:
        node = call.args[at] if at < len(call.args) else named.get(parameters[at])
        return None if node is None else ast.get_source_segment(source, node)

    def literal(text: str | None, kinds: tuple, otherwise: str) -> str:
        try:
            return text if text is not None and isinstance(ast.literal_eval(text), kinds) else otherwise
        except (ValueError, SyntaxError):
            return otherwise

    if function == "import_module":
        return f"import importlib\n_held = importlib.import_module({given(0)}, {literal(given(1), (str,), 'None')})"
    taken = f"\n{row['name']} = _held.{row['name']}" if row["name"] else ""
    return f"_held = __import__({given(0)}, globals(), locals(), {literal(given(3), (list, tuple), '()')}, {literal(given(4), (int,), '0')}){taken}"


def dotted_names(node) -> list | None:
    """The names of a dotted name, or none."""
    if isinstance(node, ast.Name):
        return [node.id]
    inner = dotted_names(node.value) if isinstance(node, ast.Attribute) else None
    return None if inner is None else [*inner, node.attr]


def ran_as_found(python: str, fixture: pathlib.Path, roots: list, resolved, facts: dict, outside: dict | None = None,
                 refused: list | None = None) -> collections.Counter:
    """Runs every import of the fixture under each order of the roots that loads its file, and stops the
    recording where what Python did is not what this evaluator reads the import as: one that raised is one
    it cannot place, and the module one bound is among what it names. How many `bound` a module or `raised`,
    and how many were `skipped`: what they import raised as it ran, or their own package did.

    `outside`: the files of the fixture that change at run time what an import means, which the case set names
    (`rewritten_at_run_time`), each by its real path with how many differences it alone excused. Every import is compared. The
    source is judged as it is written (ADR-026), so where Python ran an import otherwise than it is read, and such a file
    makes the import, is found as it, lies over it or is one Python ran for it, the difference is what that file does: it
    is counted as `excused`, and no fault. An import that Python ran as it is read is counted as any other.

    `refused`: where a list is given, it takes each module that Python does not load for a module only partly run while the
    evaluator reads no cycle through it, and the recording goes on: code that Python cannot import is not judged (ADR-026),
    and whoever gives the list says how many such projects it lets by. Python's own answer alone puts a module there."""
    outside = {} if outside is None else outside
    readings, environment, _, _ = resolved
    at_roots = [pathlib.Path(os.path.normpath(fixture / root)) for root in roots]
    # The evaluator's reading of what is the project's does not turn on a walk here: each file of a root is, and
    # a project whose root is a link is read from it.
    base = next((fixture / root.split("/")[0] for root in roots if (fixture / root.split("/")[0]).is_symlink()), fixture)
    project = Project(fixture, base, {}, [], [], {"ignored": [], "others": []}, at_roots, resolved)
    counted, wrong = collections.Counter(), []

    def run(order_reading: tuple) -> tuple:
        order, reading = order_reading
        jobs, rows, calls, written_out = [], [], {}, set()
        for file, read in facts.items():
            own, package = module_name(pathlib.Path(file), at_roots)
            if own is None or reading not in project.orders(file, own):
                continue
            for row in [*read["imports"], *(row for _, row in project.by_name(file, read, own) if row)]:
                if row["module"] == "__future__" and not row["level"]:
                    continue
                written_out.update({(file, row["by"])} if "call" in row else ())
                written = call_as_written(file, row) if "call" in row else as_written({**row, "lazy": False})
                answer = reading.answer(row, file)
                if answer["module"] is None or answer["module"].partition(".")[0] == "__main__":
                    continue
                jobs.append((own, package, written, answer["module"], row["name"], row["asname"]))
                rows.append((file, row, answer))
                if "call" in row:
                    # The rows of one call, with each module they name: the module, and of a `fromlist` its module of each name.
                    call = calls.setdefault((file, row["by"]), (own, package, call_as_written(file, {**row, "name": None}), set()))
                    call[3].update({answer["module"]} | ({f"{answer['module']}.{row['name']}"} if row["name"] else set()))
        search = [*map(str, order), *environment["sys_path"]]
        asked_of = [(own, package, written, sorted(named)) for own, package, written, named in calls.values()]
        out = interpreter(python, RAN, repr({"search": search, "jobs": jobs, "calls": asked_of}))
        every_ran, loaded = ast.literal_eval(out.strip().splitlines()[-1])
        called = [(file, by, written, each) for ((file, by), (_, _, written, _)), each in zip(calls.items(), loaded, strict=True)]
        return order, reading, rows, jobs, every_ran, (called, len(written_out))

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        runs = list(pool.map(run, zip(orders_of(at_roots), readings)))
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        for found, how_many in pool.map(lambda ran: fails_as_a_cycle(python, project, ran[0], ran[1], facts, environment["sys_path"], outside), runs):
            if refused is None:
                wrong += found
            else:
                refused += found
            counted += how_many
    for order, reading, rows, jobs, every_ran, (called, written_out) in runs:
        counted["calls written"] += written_out
        # What a call that imports by name loaded of the project, and no row of it names: the reading says too little of it, which
        # Python's run of each row alone cannot show (the last review of #454, its N1b).
        for file, by, written, loaded in called:
            if loaded is None:
                continue
            # Whoever owns it: a module of an installed package that no row names is a miss as one of the project is. But for Python's own:
            # what the standard library loads for itself as a call runs (a codec, `importlib`'s parts) is no import of the call.
            unnamed = sorted(name for name, path in loaded.items() if path and project.place(path, False)["owner"] != "stdlib"
                             and os.path.realpath(path) not in outside and os.path.realpath(file) not in outside)
            counted["calls"] += 1
            if unnamed:
                wrong.append(f"{pathlib.Path(file).relative_to(fixture)}:{by[0]} `{written.splitlines()[-1]}`, the roots "
                             f"{[str(r.relative_to(fixture)) for r in order]}: Python loads {', '.join(unnamed)} for the call, and no row of it names that")
        for (file, row, answer), (own, _, written, *_), ran in zip(rows, jobs, every_ran, strict=True):
            if "parent" in ran or "other" in ran:
                counted["skipped"] += 1
                continue
            named = project.things(row, reading, file)
            things = [named["module"], *named["others"]]
            over = [".".join(answer["module"].split(".")[:n]) for n in range(1, answer["module"].count(".") + 2)]
            above = [".".join(own.split(".")[:n]) for n in range(1, own.count(".") + 1)] if own else []
            through = [file, *(place["file"] for thing in things for place in thing.get("places", [])),
                       *(found["path"] for found in map(reading.find, [*over, *above]) if found["found"] == "file"),
                       *ran.get("took", []), *ran.get("held", []), *ran.get("bound", {}).values()]
            rewritten = {os.path.realpath(each) for each in through if each} & set(outside)

            def differs(file=file, row=row, answer=answer, own=own, written=written, ran=ran, named=named, things=things, over=over) -> list:
                """Where Python ran this import otherwise than it is read, in words."""
                said: list = []
                counted["raised" if "raised" in ran else "bound"] += 1
                # Not known, and said so: what is no module, and what a package that sets its own path may hold.
                open_ = any("places" not in thing or thing["replaced"] for thing in things)
                # What an installed package that extends its path holds elsewhere is not read, which is a limit the plan states.
                over = [reading.find(name) for name in over if name in reading.finds]
                over = [each for each in over if each["found"] == "file" and each["package"]]
                if any(project.place(each["path"], False)["owner"] != "project" and project.path_use(each, reading.finds) != own_path.READS for each in over):
                    counted["skipped"] += 1
                    return said
                at = f"{pathlib.Path(file).relative_to(fixture)}:{row['line']} `{written}`, the roots {[str(r.relative_to(fixture)) for r in order]}"
                if "raised" in ran:
                    # What is not the project's is not read for what it binds.
                    plain = answer["found"] == "file" and not answer["package"] and row["name"] is not None
                    held = project.bound(answer, row["name"], reading, (None, row["line"])) if plain and row["name"] != "*" else None
                    read = project.source_of(answer) if plain else None
                    # What only the module's `__getattr__` may give, as the reading itself was told of it, and as Python then asked it (bug 0935).
                    running = (None if row["function"] else os.path.realpath(file), row["line"])
                    served = plain and ran["asked"] and row["name"] != "*" and project.bound_taken(answer, row["name"], reading, running) in SERVED
                    own = read is not None and any(s["name"] == row["name"] and {"assigned", "imported"} & set(s["flags"]) for s in read["scopes"]["symbols"])
                    holds_none = answer["found"] in ("builtin", "frozen", "stdlib") or (
                        # `*` of a plain module names the module alone: what raises is a name its `__all__` lists and it lacks.
                        # What only a `__getattr__` may give, what a module whose source is not read binds, and what a `*` import gives
                        # it (which a cycle of the imports may not have given yet) are limits the plan states. A name it binds by its own
                        # statements only on some ways, or not known, is read as not known since bugs 0840 and 0841.
                        plain and (row["name"] == "*" or served or held == UNKNOWN and read is None or held == YES and not own
                                   # Only where the `*` source binds it on every way: else it is read as not known (bug 0840).
                                   and project.bound_taken(answer, row["name"], reading, (None, row["line"])) == YES))
                    # A module that takes itself from its package, which has not bound it yet, imports no other.
                    itself = row["name"] == "*" and any(own in thing.get("names", ()) for thing in named["others"])
                    counted["served"] += served
                    if not open_ and not holds_none and not itself:
                        said.append(f"{at}: Python raises {ran['raised']}, and it is read as {things}")
                    return said
                if named["module"].get("empty"):
                    return said
                if "unplaced" in named["module"]:
                    # A package that sets its own path is declined by that name, whatever Python finds there; and one a zip archive on
                    # the path may hold, which eess-py does not read (bug 0844).
                    why = named["module"]["why"]
                    if "its own `__path__`" in why or "on the path is a file" in why:
                        return said
                    # A relative import of a module that sets its own `__package__` is not known, a cause, whatever Python takes (bug 0843).
                    if why.startswith("this module sets its own `__package__`"):
                        return said
                    said.append(f"{at}: Python runs it, and it is read as {named['module']}")
                    return said
                # The module itself is what `import m` binds; a submodule is what a `from` import of one does.
                may = [each for thing in things for each in thing.get("may", [])]
                files = {place["file"] for thing in [*things, *may] for place in thing.get("places", [])}
                under = {name: path for name, path in ran["bound"].items() if row["name"] is None or name.startswith(answer["module"] + ".")}
                # Where a package sets its own path another file may be found first, and the reading says so.
                for name, path in () if any(thing.get("replaced") or thing.get("spans") for thing in things) else under.items():
                    known = {n for thing in [*things, *may] for n in thing.get("names", [])} | {thing["perhaps"] for thing in things if "perhaps" in thing}
                    fixture_file = path and pathlib.Path(path).is_relative_to(fixture)
                    if (fixture_file and os.path.realpath(path) not in files) or name not in known and answer["found"] != "stdlib":
                        said.append(f"{at}: Python binds {name} (`{path}`), and it is read as {things}")
                # What a cycle goes by: the file each import took, and no other that is said to be certain.
                cycles = Cycles(project)
                ways, any_, _ = cycles.one(named, row["name"] == "*", file, as_written(row))
                taken = lambda paths: {cycles.code(place) for path in paths if path for place in [project.place(path, False)] if place["owner"] == "project"}  # noqa: E731
                real, held = taken(ran["took"]), taken(ran.get("held", []))
                sure, may = set.intersection(*ways), set().union(*ways)
                moved = any(thing.get("replaced") or thing.get("spans") for thing in things)
                if not moved and (not any_ and not real <= may or not sure <= real | held):
                    said.append(f"{at}: Python takes {sorted(real)}, and it is read to depend on {sorted(sure)} for certain, and one way or another on {sorted(may)}")
                if named["alone"] and not under and not open_:
                    said.append(f"{at}: Python binds no submodule, and it is read as one alone: {things}")
                return said

            said = differs()
            # The source is judged as it is written: where Python ran an import otherwise and a file that changes itself as it runs is
            # on its way, that is what the file does, and it is counted, not a fault.
            if said and rewritten:
                counted["excused"] += 1
                # An entry is needed where, without it, the difference would have no named file on its way: where it stands alone.
                for each in rewritten if len(rewritten) == 1 else ():
                    outside[each] += 1
                for each in rewritten if len(rewritten) > 1 else ():
                    BESIDE.setdefault(each, set()).update(rewritten - {each})
            else:
                wrong += said
    if wrong:
        raise SystemExit(f"{len(wrong)} imports Python runs otherwise than the evaluator reads them:\n" + "\n".join(wrong))
    return counted


def needs_resolutions(rule) -> bool:
    """Whether a rule asks what an import or a name of a file is."""
    by_name = any(name in (*DEFINED, "beFreeOfCycles", "catchBroadly") for name, _ in rule["steps"])
    return bool(targets_of(rule)) or by_name or rule["subject"] == "variables" and any(name == "haveTypeHints" for name, _ in rule["steps"])


# Runs in the interpreter being recorded, with the roots and the path before its own: a module that calls and reads what
# the names asked for name, every way a module can. Each call is noted by `sys.monitoring`, as Python makes it, with what
# it calls; then every dotted name loaded is, by a copy of each module that hands each value it reads on by way of a
# probe, as `ast` finds it. What is called or read is told by identity, never by its name.
NAMED = r"""
import ast, builtins, importlib, importlib.abc, importlib.machinery, os, sys, warnings
warnings.simplefilter("ignore")
asked = ast.literal_eval(sys.stdin.read())
root = asked["root"]
os.environ["A"] = "a"
sys.path[:] = asked["search"] + [path for path in sys.path if "site-packages" not in path]


def value_of(name):
    parts = name.split(".")
    if len(parts) == 1:
        return getattr(builtins, name)
    for n in range(len(parts) - 1, 0, -1):
        try:
            held = importlib.import_module(".".join(parts[:n]))
        except ImportError:
            continue
        for part in parts[n:]:
            held = getattr(held, part)
        return held


def told(value):
    # A method is told by its function and what it is of: each look at one makes another.
    return (id(getattr(value, "__func__", value)), id(getattr(value, "__self__", None)) if hasattr(value, "__func__") else None)


def forget():
    for name, module in list(sys.modules.items()):
        if (getattr(module, "__file__", None) or "").startswith(root):
            del sys.modules[name]


targets, held = {}, []


def load():
    # The main module, and what each name asked for gives there.
    targets.clear()
    for name in asked["names"]:
        held.append(value_of(name))
        targets.setdefault(told(held[-1]), []).append(name)
    return importlib.import_module(asked["main"])


def named(ran):
    # What each place gave is told once all has run: a module's own top and the body of its classes run while it is loaded, before
    # what is asked for of it is known. Each value is held until then, so that no other is given its place.
    out = {}
    for at, value, first in ran:
        # A method is called by its function, with what it is of first.
        for key in {told(value), (id(value), id(first))}:
            for name in targets.get(key, ()):
                out.setdefault(at, set()).add(name)
    return out


load()
forget()
ran, made, monitoring = [], set(), sys.monitoring


def on_call(code, offset, called, first):
    if not code.co_filename.startswith(root):
        return
    # By where the call ends too: of two that start at one place (`__import__("os").getenv("X")` and its `__import__("os")`),
    # each is its own.
    for at, (line, end_line, col, end_col) in enumerate(code.co_positions()):
        if at == offset // 2:
            made.add((code.co_filename, line, col, end_line, end_col))
            ran.append(((code.co_filename, line, col, end_line, end_col), called, first))


monitoring.use_tool_id(1, "eess")
monitoring.register_callback(1, monitoring.events.CALL, on_call)
monitoring.set_events(1, monitoring.events.CALL)
load().main()
monitoring.set_events(1, 0)
calls = named(ran)
forget()
ran, seen = [], set()


def probe(path, line, col, end_line, end_col, value):
    seen.add((path, line, col, end_line, end_col))
    ran.append(((path, line, col, end_line, end_col), value, None))
    return value


builtins.__eess_read__ = probe


def dotted(expr):
    return isinstance(expr, ast.Name) or isinstance(expr, ast.Attribute) and dotted(expr.value)


class Probes(ast.NodeTransformer):
    def __init__(self, path):
        self.path = path

    def read(self, node, at):
        if isinstance(node, ast.Call):
            # What something is taken of in the call's own expression: the call is no read, and what it holds is read as ever.
            return self.generic_visit(node)
        if isinstance(node, ast.Attribute):
            node.value = self.read(node.value, at)
        where = [ast.Constant(self.path), ast.Constant(at.lineno), ast.Constant(at.col_offset), ast.Constant(at.end_lineno), ast.Constant(at.end_col_offset)]
        return ast.copy_location(ast.Call(ast.Name("__eess_read__", ast.Load()), [*where, node], []), node)

    def visit(self, node):
        chain = node
        while isinstance(chain, ast.Attribute):
            chain = chain.value
        # A dotted name, or what is taken of a call of one in the call's own expression.
        named = isinstance(chain, ast.Name) or isinstance(chain, ast.Call) and chain is not node and dotted(chain.func)
        if isinstance(node, (ast.Name, ast.Attribute)) and isinstance(node.ctx, ast.Load) and named:
            return self.read(node, node)
        # An annotation is compiled where its own rules say, and a pattern holds names and no expression.
        return node if isinstance(node, ast.pattern) else self.generic_visit(node)


class Loader(importlib.machinery.SourceFileLoader):
    def get_code(self, name):
        tree = ast.parse(self.get_data(self.path))
        return compile(ast.fix_missing_locations(Probes(self.path).visit(tree)), self.path, "exec", dont_inherit=True)


sys.path_hooks[:] = [importlib.machinery.FileFinder.path_hook((Loader, [".py"]))] + sys.path_hooks
sys.path_importer_cache.clear()
load().main()
reads = named(ran)
print("\n" + repr({"calls": sorted((at, sorted(names)) for at, names in calls.items()), "made": sorted(made),
                    "reads": sorted((at, sorted(names)) for at, names in reads.items()), "seen": sorted(seen)}))
"""


def ends_of(path: str, calls: bool) -> dict:
    """Where each call of a file ends, or each read of a dotted name and of what is taken of a call, by where it starts: the one
    around first, as the facts have them. A decorator that is a name alone is a call too, of the name with what it decorates:
    Python makes it over the decorator, on each Python that eess-py reads."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        tree = ast.parse(pathlib.Path(path).read_bytes())
    ends, within = collections.defaultdict(list), {id(node.value) for node in ast.walk(tree) if isinstance(node, ast.Attribute)}

    def dotted(expr) -> bool:
        return isinstance(expr, ast.Name) or isinstance(expr, ast.Attribute) and dotted(expr.value)

    decorators = {id(each) for node in ast.walk(tree) for each in getattr(node, "decorator_list", ())}
    for node in ast.walk(tree):
        chain = node
        while isinstance(chain, ast.Attribute):
            chain = chain.value
        # A dotted name, or what is taken of a call of one. A read is the whole of its chain, never a part of it.
        named = (isinstance(node, (ast.Name, ast.Attribute)) and isinstance(node.ctx, ast.Load) and
                 (isinstance(chain, ast.Name) or isinstance(chain, ast.Call) and chain is not node and dotted(chain.func)))
        if isinstance(node, ast.Call) or named and id(node) in decorators if calls else named and id(node) not in within:
            ends[node.lineno, node.col_offset].append((node.end_lineno, node.end_col_offset))
    return {at: sorted(each, reverse=True) for at, each in ends.items()}


def ran_as_named(python: str, fixture: pathlib.Path, runs: dict, environment: dict, facts: dict) -> collections.Counter:
    """Runs a project of the fixture, and stops the recording where what it called or read is not what this evaluator
    says: a call or a read of what is asked for that it does not find, nor says is not known; and one it finds that is of
    something else. `limits` lists what is not followed, which the plan states: each is missed, and nothing else. The files of `wider`,
    which a project made at random may give (`random_names.py`), hold what may be the class's and may be what a scope around gives it,
    where the statement of the class's body that binds the name may not have run (spike 0693)."""
    root, names = fixture / runs["root"], tuple(runs["names"])
    roots, kept = [root], {path: read for path, read in facts.items() if pathlib.Path(path).is_relative_to(root)}
    resolved = resolutions(python, fixture, [str(root.relative_to(fixture))], environment, kept, list(names), names)
    answer = ast.literal_eval(interpreter(python, NAMED, repr({"root": str(root), "search": [str(root), *environment["sys_path"]], "main": runs["main"],
                                                                "names": names})).strip().splitlines()[-1])
    project = Project(fixture, root, {"root": runs["root"]}, [str(pathlib.Path(path).relative_to(root)) for path in kept], [],
                      {"ignored": [], "others": []}, roots, resolved)
    wrong, missed, counted, paired = [], [], collections.Counter(), set()

    def unsaid(each: dict, read: dict, path: str, own) -> bool:
        # What no name says, which a run cannot gainsay; but not what is the module that each call it is given imports (bug 1012).
        held = [row for row in project.held(each.get("held", ()), each["parts"][0], read, path, own) if "doubt" not in row and "not_known" not in row]
        return bool(each.get("opaque")) and not (each.get("held_alone") and held and len(held) == len(each["held"]))

    for kind, ran, done, whole in (("calls", dict(answer["calls"]), set(answer["made"]), False), ("references", dict(answer["reads"]), set(answer["seen"]), True)):
        for path, read in kept.items():
            own, _ = module_name(pathlib.Path(path), roots)
            # Where each ends, by where it starts: of those that start at one place, the facts have the one around first.
            ends, met = ends_of(path, kind == "calls"), collections.Counter()
            for each in read[kind]:
                here = ends.get((each["line"], each["col"]), [])
                same = [other for other in read[kind] if (other["line"], other["col"]) == (each["line"], each["col"])]
                if len(here) != len(same):
                    # Each is paired with Python's own by both ends, or the recording stops: none is asked by where it starts alone.
                    raise SystemExit(f"{path}:{each['line']}:{each['col']}: the facts have {len(same)} {kind} that start here, and Python's tree has {len(here)}")
                at = (path, each["line"], each["col"], *here[met[each["line"], each["col"]]])
                met[each["line"], each["col"]] += 1
                paired.add(at)
                if not each["parts"]:
                    continue
                for name in names:
                    said, _ = project.asks(each, path, own, [name], whole)
                    truly, where = name in ran.get(at, ()), f"{pathlib.Path(path).name}:{each['line']}:{each['col']} {'.'.join(each['parts'])}"
                    counted[kind] += truly
                    if truly and said is False:
                        missed.append(f"{pathlib.Path(path).name}:{each['line']} {'.'.join(each['parts'])} is {name}")
                    elif said is True and at in done and not truly and not unsaid(each, read, path, own) and pathlib.Path(path).stem not in runs.get("wider", ()):
                        wrong.append(f"{where} is not {name}, and it is found")
    counted["missed"] = len(missed)
    # What Python called or read of what is asked for where the facts have nothing: it is compared with nothing, so it stops the recording.
    wrong += [f"{pathlib.Path(at[0]).name}:{at[1]}:{at[2]} is {name}, and the facts have nothing that ends where it does"
              for at, names in [*answer["calls"], *answer["reads"]] if at[0] in kept and at not in paired for name in names]
    wrong += [f"{each}, and it is not found" for each in sorted(set(missed) - set(runs["limits"]))]
    wrong += [f"{each}: a limit that is none" for each in runs["limits"] if each not in missed]
    if wrong:
        raise SystemExit(f"{len(wrong)} names Python gives otherwise than the evaluator reads them:\n" + "\n".join(sorted(wrong)))
    return counted


# Runs in the interpreter being recorded, with the root before its own path: each function of some modules is called with
# one that raises, for each of some exceptions nobody's handler names, and by both values of its flag. Of each handler that
# was entered it says which exceptions brought it there, and what it did as it ran, by the instructions Python ran: whether
# one raised by a statement, one called (but for the making of a class), or one loaded the name of what was caught.
CAUGHT = r"""
import ast, builtins, dis, importlib.util, inspect, sys
asked = ast.literal_eval(sys.stdin.read())
sys.path[:] = asked["search"] + [path for path in sys.path if "site-packages" not in path]
told, where, spans, starts = {}, {}, {}, {}
sys.dont_write_bytecode = True
for name in asked["modules"]:
    file = importlib.util.find_spec(name).origin
    tree = ast.parse(open(file, "rb").read())
    first = lambda stmt: min([stmt.lineno, *(each.lineno for each in getattr(stmt, "decorator_list", []))])
    spans[file] = [(first(node.body[0]), node.body[-1].end_lineno, node.lineno, node.name) for node in ast.walk(tree) if isinstance(node, ast.ExceptHandler)]
monitoring = sys.monitoring


def around(code, offset):
    # The handlers whose bodies an instruction is in, the innermost last. What a function defined in one does, it does later.
    if code not in where:
        later = lambda span: code.co_flags & inspect.CO_OPTIMIZED and code.co_firstlineno >= span[0]
        mine = sorted(span for span in spans.get(code.co_filename, ()) if not later(span))
        lines = [line for line, *_ in code.co_positions()] if mine else []
        where[code] = {ins.offset: ([span for span in mine if (line := lines[ins.offset // 2]) and span[0] <= line <= span[1]], ins)
                       for ins in (dis.get_instructions(code) if mine else ())}
    return where[code].get(offset, ((), None))


def is_entered(code, offset, span):
    # Whether an instruction is the first of a handler's body: past its end the exception around it is the one handled.
    if (code, span) not in starts:
        starts[code, span] = min(at for at, (held, _) in where[code].items() if span in held)
    return offset == starts[code, span]


def of(code, span):
    return told.setdefault((code.co_filename, span[2]), {"caught": set(), "does": set()})


def kinds(error):
    # What was caught: of a group that `except*` made, what is in it.
    return {kind for each in error.exceptions for kind in kinds(each)} if isinstance(error, BaseExceptionGroup) else {type(error).__name__}


def on_instruction(code, offset):
    held, ins = around(code, offset)
    if not held:
        return monitoring.DISABLE
    if is_entered(code, offset, held[-1]):
        of(code, held[-1])["caught"] |= kinds(sys.exception())
    for span in held:
        # Of two names in one instruction, one that stores has the loaded one last.
        names = ins.argval if isinstance(ins.argval, tuple) else (ins.argval,)
        loads = names[ins.opname.startswith("STORE"):] if "LOAD_" in ins.opname and not any(no in ins.opname for no in ("ATTR", "CONST")) else ()
        if ins.opname == "RAISE_VARARGS":
            of(code, span)["does"].add("raises")
        # A name that a function defined there closes over is given it as it is, and not read.
        closes = ins.opname.startswith(("LOAD_CLOSURE", "LOAD_FAST")) and span[3] in code.co_cellvars
        if span[3] is not None and span[3] in loads and not closes:
            of(code, span)["does"].add("uses")


def on_call(code, offset, called, first):
    # The making of a class, and of what an `assert` raises, are calls that nobody wrote.
    for span in around(code, offset)[0] if called not in (builtins.__build_class__, AssertionError) else ():
        of(code, span)["does"].add("calls")


class Ordinary(Exception):
    pass


class Any(BaseException):
    pass


monitoring.use_tool_id(1, "eess")
monitoring.register_callback(1, monitoring.events.CALL, on_call)
monitoring.register_callback(1, monitoring.events.INSTRUCTION, on_instruction)
modules = [importlib.import_module(name) for name in asked["modules"]]
monitoring.set_events(1, monitoring.events.CALL | monitoring.events.INSTRUCTION)
for module in modules:
    for name, function in vars(module).items():
        if not inspect.isfunction(function) or function.__module__ != module.__name__ or list(inspect.signature(function).parameters)[:2] != ["go", "flag"]:
            continue
        for kind in (Ordinary, Any, ValueError, OSError):
            for flag in (True, False):
                def go():
                    raise kind()
                try:
                    function(go, flag)
                except BaseException:
                    pass
monitoring.set_events(1, 0)
print("\n" + repr({at: {what: sorted(held) for what, held in said.items()} for at, said in told.items()}))
"""


def run_from(fixture: pathlib.Path, runs: dict) -> tuple:
    """Where the modules that Python runs are: the project's root, the roots they are found in, `roots` where they are more than
    one, and the project."""
    if "roots" not in runs:
        return fixture / runs["root"], [fixture / runs["root"]], {"root": runs["root"]}
    return fixture, [fixture / root for root in runs["roots"]], {"root": "."}


def ran_as_caught(python: str, fixture: pathlib.Path, runs: dict, environment: dict, facts: dict) -> collections.Counter:
    """Runs the functions of some modules of the fixture, and stops the recording where a handler catches or does otherwise than
    this evaluator says: one that an ordinary exception nobody names brings Python into is broad, and no other is; one is silent
    where Python raised, called and read nothing of it in any run. `limits` lists the handlers that are broad and not said to be (`held`: that may be), and `unknown` those whose source does not say (`either`: those said to be by two names of the builtins, that may be)."""
    root, at_roots, project = run_from(fixture, runs)
    kept = {path: read for path, read in facts.items() if any(pathlib.Path(path).is_relative_to(each) for each in at_roots)}
    resolved = resolutions(python, fixture, runs.get("roots", [runs["root"]]), environment, kept, [])
    answer = ast.literal_eval(interpreter(python, CAUGHT, repr({"search": [*map(str, at_roots), *environment["sys_path"]], "modules": runs["modules"]})).strip().splitlines()[-1])
    project = Project(fixture, root, project, [str(pathlib.Path(path).relative_to(root)) for path in kept], [], {"ignored": [], "others": []}, at_roots, resolved)
    wrong, missed, unknown, counted = [], [], [], collections.Counter()
    for path, read in kept.items():
        own, _ = module_name(pathlib.Path(path), at_roots)
        functions = {each["qualname"] for each in read["defs"] if each["kind"] == "function"}
        for handler in read["handlers"]:
            ran = answer.get((path, handler["line"]))
            where = f"{pathlib.Path(path).name} {handler['within']}"
            at = f"{where}, line {handler['line']}, {written_handler(handler)}"
            said, broad = project.catches_broadly(handler, read, path, own), ran is not None and "Ordinary" in ran["caught"]
            if said not in (True, False) and own in runs["modules"]:
                counted["not known"] += 1
                unknown.append(where)
            if ran is None:
                # Every function was called with an ordinary exception: one that this did not enter is not broad.
                counted["not entered"] += own in runs["modules"]
                if own in runs["modules"] and said is True and handler["within"] in functions:
                    wrong.append(f"{at} catches no ordinary exception, and is said to")
                continue
            counted["broad" if broad else "narrow"] += 1
            if broad and said is False:
                missed.append(where)
            if said is True and not broad:
                wrong.append(f"{at} catches no ordinary exception, and is said to")
            does = {what for what in ("raises", "calls", "uses") if handler[what]}
            counted["silent"] += not ran["does"]
            if does != set(ran["does"]):
                wrong.append(f"{at}: as Python ran it, it {' and '.join(ran['does']) or 'does nothing'}, and it is read to {' and '.join(sorted(does)) or 'do nothing'}")
    counted["missed"] = len(missed)
    # What the source says is never said not to be known: a cause that nobody can waive.
    wrong += [f"{each} is said not to be known, and what it catches is written there" for each in unknown if each not in (*runs["unknown"], *runs.get("either", ()))]
    wrong += [f"{each}: not known, and it is said to be" for each in runs["unknown"] if each not in unknown]
    wrong += [f"{each} catches an ordinary exception, and is not said to" for each in missed if each not in (*runs["limits"], *runs.get("held", ()))]
    wrong += [f"{each}: a limit that is none" for each in runs["limits"] if each not in missed]
    if wrong:
        raise SystemExit(f"{len(wrong)} handlers do otherwise than the evaluator reads them:\n" + "\n".join(sorted(wrong)))
    return counted


# Runs in the interpreter being recorded, with the root before its own path: what some modules and the classes in them have
# once they are imported: the names each has a hint for, as `typing` reads them, whether a class is an enumeration and what
# its members are, and which names of a module hold a type that the module itself declares.
CLASSES_OF = r"""
def classes(held, over):
    for each in vars(held).values():
        # One that a function defines is met where the module holds it.
        if inspect.isclass(each) and each.__qualname__ in (over + each.__name__, f"makes.<locals>.{each.__name__}") and each.__module__ == module.__name__:
            yield each
            yield from classes(each, each.__qualname__ + ".")
"""
HELD = r"""
import ast, enum, importlib, inspect, sys, typing
asked = ast.literal_eval(sys.stdin.read())
sys.dont_write_bytecode = True
sys.path[:] = asked["search"] + [path for path in sys.path if "site-packages" not in path]
KINDS = typing.TypeVar, typing.ParamSpec, typing.TypeVarTuple, typing.NewType, typing.TypeAliasType
out = {}


def hinted(held):
    typing.get_type_hints(held)
    return sorted(inspect.get_annotations(held))

""" + CLASSES_OF + r"""
for name in asked["modules"]:
    module = importlib.import_module(name)
    declares = [each for each, value in vars(module).items() if isinstance(value, KINDS) or inspect.isclass(value) and value.__module__ == name]
    out[name] = {"hinted": hinted(module), "declares": sorted(declares),
                 "classes": {each.__qualname__: {"hinted": hinted(each), "members": sorted(each.__members__) if issubclass(each, enum.Enum) else None}
                             for each in classes(module, "")}}
print("\n" + repr(out))
"""


# Runs in the interpreter being recorded, with the root before its own path: which of some names each class of some modules extends,
# by the order in which Python itself looks a method up in it, where the class is the first.
# `typing` is loaded before the fixture's stand-in for it: what a compiled class of its asks of it is its own.
EXTENDED = r"""
import ast, builtins, importlib, inspect, sys, typing
asked = ast.literal_eval(sys.stdin.read())
sys.dont_write_bytecode = True
sys.path[:] = asked["search"] + [path for path in sys.path if "site-packages" not in path]

""" + CLASSES_OF + r"""
def meant(name):
    over, _, last = name.rpartition(".")
    try:
        return importlib.import_module(name)
    except ModuleNotFoundError:
        return getattr(meant(over) if over else builtins, last)


named = {name: meant(name) for name in asked["names"]}
out = {}
for name in asked["modules"]:
    module = importlib.import_module(name)
    out[name] = {each.__qualname__: [name for name, held in named.items() if held in each.__mro__[1:]] for each in classes(module, "")}
print("\n" + repr(out))
"""


def ran_as_extended(python: str, fixture: pathlib.Path, runs: dict, environment: dict, facts: dict) -> collections.Counter:
    """Imports some modules of the fixture, and stops the recording where a class extends one of some names and this evaluator says it
    does not, or the other way, or that it is not known where `unknown` does not list it (`None`: that is counted alone). `worlds`:
    folders that each hold what no folder here does, another in each. Python is asked once with each: a class that extends the name with
    one and not with another is not known, and needs no list; what is said of any other is so with each."""
    root, at_roots, project = run_from(fixture, runs)
    environment = {**environment, "sys_path": [os.path.normpath(fixture / entry) for entry in runs.get("sys_path", environment["sys_path"])]}
    kept = {path: read for path, read in facts.items() if any(pathlib.Path(path).is_relative_to(each) for each in at_roots)}
    resolved = resolutions(python, fixture, runs.get("roots", [runs["root"]]), environment, kept, [])
    answers = []
    for world in runs.get("worlds", [None]):
        search = [*map(str, at_roots), *environment["sys_path"], *([str(fixture / world)] if world else [])]
        asked = {"search": search, "modules": runs["modules"], "names": runs["names"]}
        answers.append(ast.literal_eval(interpreter(python, EXTENDED, repr(asked)).strip().splitlines()[-1]))
    answer = answers[0]
    project = Project(fixture, root, project, [str(pathlib.Path(path).relative_to(root)) for path in kept], [], {"ignored": [], "others": []}, at_roots, resolved)
    wrong, unknown, counted = [], {name: set() for name in runs["names"]}, collections.Counter()
    for path, read in kept.items():
        own, _ = module_name(pathlib.Path(path), at_roots)
        for name in runs["names"] if own in answer else ():
            by_name = collections.defaultdict(set)
            for at, each in enumerate(read["defs"]):
                if each["kind"] == "class" and each["qualname"] in answer[own]:
                    by_name[each["qualname"]].add(project.heritage((name,)).said[os.path.realpath(path), at])
            for qualname, said in by_name.items():
                each_world = {name in answer[own][qualname] for answer in answers}
                extends, which = True in each_world, f"{own}.{qualname}"
                counted["yes" if extends else "no"] += 1
                if len(said) > 1:
                    # Two of one name: the run holds one, and does not say which.
                    counted["one of several"] += 1
                elif len(each_world) > 1:
                    counted["of two worlds"] += 1
                    wrong += [f"{which} extends `{name}` or not by what is installed, and is said to be known"] if said != {UNKNOWN} else []
                elif said == {UNKNOWN}:
                    unknown[name].add(which)
                elif (said == {YES}) != extends:
                    wrong.append(f"{which} {'extends' if extends else 'does not extend'} `{name}`, and is read otherwise")
    listed = runs.get("unknown", {})
    for name, held in unknown.items() if listed is not None else ():
        wrong += [f"{each}: said not to be known to extend `{name}`, which the set does not list" for each in held - set(listed.get(name, ()))]
        wrong += [f"{each}: whether it extends `{name}` is listed as not known, and is known" for each in set(listed.get(name, ())) - held]
    counted["not known"] = sum(map(len, unknown.values()))
    if wrong:
        raise SystemExit(f"{len(wrong)} classes extend otherwise than the evaluator reads them:\n" + "\n".join(sorted(wrong)))
    return counted


def ran_as_hinted(python: str, fixture: pathlib.Path, runs: dict, environment: dict, facts: dict) -> collections.Counter:
    """Imports some modules of the fixture, and stops the recording where Python has a hint for a name that this evaluator
    says has none, or none for one it says has; where a class is an enumeration and not said to be, but for those that `unknown` lists,
    or the other way, or has no such member; and where a name holds a type its module declares by a call, and is not said to, or the other way."""
    root, at_roots, project = run_from(fixture, runs)
    kept = {path: read for path, read in facts.items() if any(pathlib.Path(path).is_relative_to(each) for each in at_roots)}
    resolved = resolutions(python, fixture, runs.get("roots", [runs["root"]]), environment, kept, [])
    answer = ast.literal_eval(interpreter(python, HELD, repr({"search": [*map(str, at_roots), *environment["sys_path"]], "modules": runs["modules"]})).strip().splitlines()[-1])
    project = Project(fixture, root, project, [str(pathlib.Path(path).relative_to(root)) for path in kept], [], {"ignored": [], "others": []}, at_roots, resolved)
    wrong, unknown, counted = [], [], collections.Counter()
    for path, read in kept.items():
        own, _ = module_name(pathlib.Path(path), at_roots)
        held = answer.get(own)
        if held is None:
            continue
        for at, each in enumerate(read["defs"]):
            real = held["classes"].get(each["qualname"])
            if each["kind"] == "class" and real:
                counted["enumerations"] += real["members"] is not None
                said = project.enumerations([])[os.path.realpath(path), at]
                of_the_name = {project.enumerations([])[os.path.realpath(path), n] for n, other in enumerate(read["defs"])
                               if other["kind"] == "class" and other["qualname"] == each["qualname"]}
                if len(of_the_name) > 1:
                    # One of an `if` and its `else`: the run holds one class of the name, and does not say which.
                    counted["one of several"] += 1
                elif said == UNKNOWN and real["members"] is not None:
                    unknown.append(f"{own}.{each['qualname']}")
                elif (said == YES) != (real["members"] is not None):
                    wrong.append(f"{own}.{each['qualname']}: whether it is an enumeration is read otherwise")
        for variable in read["variables"]:
            of, name = held, variable["name"]
            if variable["class"] is not None:
                over = read["defs"][variable["class"]]
                of, name = held["classes"].get(over["qualname"]), f"_{over['name'].lstrip('_')}{name}" if re.fullmatch(r"__.*[^_]", name) else name
            if of is None:
                continue
            counted["hinted" if variable["annotated"] else "bare"] += 1
            if (name in of["hinted"]) != variable["annotated"]:
                wrong.append(f"{own}:{variable['line']} {variable['qualname']}: whether it is hinted is read otherwise")
            if of.get("members") is not None and name not in of["members"]:
                wrong.append(f"{own}:{variable['line']} {variable['qualname']}: no member of its enumeration")
            declares = bool(variable["made_by"]) and project.asks(read_at(read, variable["made_by"]), path, own, DECLARES, False)[0] is True
            if variable["class"] is None and variable["first"] and variable["made_by"] and declares != (name in held["declares"]):
                wrong.append(f"{own}:{variable['line']} {variable['qualname']}: whether it is a type declared by a call is read otherwise")
            counted["declared"] += declares
    wrong += [f"{each}: an enumeration that is not known to be one, and is not said to be" for each in unknown if each not in runs.get("unknown", ())]
    wrong += [f"{each}: said to be an enumeration that is not known to be one" for each in runs.get("unknown", ()) if each not in unknown]
    if wrong:
        raise SystemExit(f"{len(wrong)} names Python has otherwise than the evaluator reads them:\n" + "\n".join(sorted(wrong)))
    return counted


# The mypy that tries what a finding says of types: run by `uvx`, which only a recording needs.
MYPY = ["uvx", "mypy@2.5.0", "--no-incremental", "--cache-dir=/dev/null", "--config-file="]


def tried(python: str, fixture: pathlib.Path, rules: list, remedies: list, types: bool) -> collections.Counter:
    """Makes each remedy of a set in a copy of the fixture, as a finding says it, and stops the recording where what was changed no
    longer loads in Python, or, where the rule is about types, where mypy refuses it. That it settles the finding, the engine's
    own test says (`what_a_finding_says_to_do_settles_it`)."""
    wrong, counted = [], collections.Counter()
    for remedy in remedies:
        if not remedy.get("runs", True):
            continue
        rule = next(rule for rule in rules if rule["name"] == remedy["rule"])
        with tempfile.TemporaryDirectory(prefix="eess-py-remedy-") as tmp:
            folder = pathlib.Path(tmp) / "fixture"
            shutil.copytree(fixture, folder, symlinks=True)
            root, changed = folder / rule.get("roots", ["."])[0], []
            for path, text in remedy.get("write", {}).items():
                (folder / path).parent.mkdir(parents=True, exist_ok=True)
                (folder / path).write_text(text, encoding="utf-8")
                changed.append(folder / path)
            for path in remedy.get("remove", []):
                (folder / path).unlink()
            for path, old, new in remedy["edits"]:
                text = (folder / path).read_text(encoding="utf-8")
                if text.count(old) != 1:
                    raise SystemExit(f"{remedy['rule']}, {remedy['try']}: {old!r} is in {path} {text.count(old)} times")
                (folder / path).write_text(text.replace(old, new), encoding="utf-8")
                changed.append(folder / path)
            if not changed:
                continue
            # What the project has installed lies on the path that the rule gives, after Python's own.
            installed = [folder / path for path in rule.get("environment", {}).get("sys_path", [])]
            modules = sorted({module_name(path, [root, *installed])[0] for path in changed})
            loads = [f"import sys; sys.path.insert(0, {str(root)!r}); sys.path += {[str(path) for path in installed]!r}", *(f"import {module}" for module in modules), remedy.get("check", "")]
            ran = subprocess.run([python, "-I", "-B", "-c", "\n".join(loads)], capture_output=True, text=True)
            counted["loaded"] += 1
            wrong += [f"{remedy['rule']}, {remedy['try']}: {ran.stderr.strip().splitlines()[-1]}"] if ran.returncode else []
            if types and remedy.get("mypy"):
                said = subprocess.run([*MYPY, *sorted({str(path) for path in changed})], capture_output=True, text=True, cwd=root)
                counted["accepted by mypy"] += 1
                wrong += [f"{remedy['rule']}, {remedy['try']}: mypy: {said.stdout.strip()}"] if said.returncode else []
    if wrong:
        raise SystemExit(f"{len(wrong)} remedies do not hold:\n" + "\n".join(wrong))
    return counted


def decorators(read: dict) -> list:
    """The references a file's decorators are, where each is a name."""
    at = {(name["line"], name["col"]) for each in read["defs"] for name in each["decorator_names"] if name}
    return [reference for reference in read["references"] if (reference["line"], reference["col"]) in at]


def facts_of(python: str, oracle: str, driver: str, paths: list) -> dict:
    """CPython's facts of each file, by `facts.py`'s oracle in one process of the interpreter."""
    with tempfile.TemporaryDirectory(prefix="eess-py-rules-") as tmp:
        into = pathlib.Path(tmp)
        (into / "oracle.py").write_text(oracle, encoding="utf-8")
        (into / "files.txt").write_text("".join(f"{path}\n" for path in paths), encoding="utf-8")
        subprocess.run([python, "-I", "-B", "-c", driver, *(str(into / name) for name in ("oracle.py", "files.txt", "out.jsonl"))],
                       check=True, cwd="/")
        rows = [json.loads(line) for line in (into / "out.jsonl").read_text(encoding="utf-8").splitlines()]
    for row in rows:
        if "defs" not in row["answer"]:
            raise SystemExit(f"{row['file']}: {python} reads it, and its facts are {row['answer']}")
    return {row["file"]: row["answer"] for row in rows}


def main() -> None:
    folder = pathlib.Path(sys.argv[1]).resolve()
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: rules.py <case set> <python> [<python> ...]")
    fixture = folder / "fixture"
    held = json.loads((folder / "rules.json").read_text(encoding="utf-8"))
    rules, runs, catches = held["rules"], held.get("runs"), held.get("catches")
    hinted, extended = held.get("hinted"), held.get("extended")
    twice = sorted({case["name"] for case in rules if sum(other["name"] == case["name"] for other in rules) > 1})
    if twice:
        sys.exit(f"{', '.join(twice)}: two rules of one name, and an answer is kept by its name")
    # A project whose root is a link is read by the link's own path, as the engine is asked to read it.
    linked = {fixture / root for case in rules for root in [case["plan"]["chain"][0]["args"][0]["chain"][0]["args"][0].get("root", ".")]
              if (fixture / root).is_symlink()}
    every = sorted([*python_paths(fixture), *(path for root in linked for path in python_paths(root))])
    answers, full = {}, {}
    # The files that change at run time what an import means, each with what it does: outside what eess-py judges (ADR-026).
    rewritten = held.get("rewritten_at_run_time", {})
    global EXCUSED
    EXCUSED = bool(rewritten)
    took_out, compared, compared_as = set(), False, {}
    missing = sorted(path for path in rewritten if not (fixture / path).is_file())
    if missing:
        sys.exit(f"{', '.join(missing)}: `rewritten_at_run_time` names no file of the fixture")
    defined = tuple(sorted({text for case in rules for text in defined_names(case["plan"])}))
    oracle, driver = load("facts").ORACLE, load("wide").DRIVER
    for python in pythons:
        environment = environment_for(python, defined, any(step["name"] == "extend" for case in rules for step in case["plan"]["chain"]))
        minor = ".".join(map(str, environment["version_info"][:2]))
        full[minor] = ".".join(map(str, environment["version_info"]))
        reads = json.loads(interpreter(python, READER, json.dumps(every)))
        facts = facts_of(python, oracle, driver, [path for path in every if reads[path] == "facts"])
        judged, asked, ran = {}, {}, collections.Counter()
        outside = {os.path.realpath(fixture / path): 0 for path in rewritten}
        for case in rules:
            rule, not_judged = read_rule(case["plan"])
            if rule is not None:
                rule["select"] = case.get("select", False)
            if rule is None:
                judged[case["name"]] = not_judged
                continue
            roots, at = case.get("roots", ["."]), {**environment, **case.get("environment", {})}
            resolved = None
            if needs_resolutions(rule):
                key = json.dumps([roots, at["sys_path"]])
                if key not in asked:
                    named = sorted({text for c in rules for text in named_modules(c["plan"])})
                    asked[key] = resolutions(python, fixture, roots, at, facts, named, defined)
                    ran += ran_as_found(python, fixture, roots, asked[key], facts, outside)
                readings, environment_, stdlib, read = asked[key]
                resolved = readings, {**at, "sys_path": environment_["sys_path"]}, stdlib, read
            judged[case["name"]] = judge(rule, fixture, roots, reads, facts, resolved)
        answers[minor] = {"environment": environment, "rules": judged}
        if runs:
            named = ran_as_named(python, fixture, runs, environment, facts)
            print(f"{folder.name} · {minor}: run by Python as the evaluator names them, {named['calls']} calls and {named['references']} reads of what is "
                  f"asked for, {named['missed']} missed, as the limits say")
            if not named["calls"] or not named["references"]:
                sys.exit(f"{folder.name} · {minor}: nothing that is asked for was called, or was read, so Python said nothing")
        if catches:
            caught = ran_as_caught(python, fixture, catches, environment, facts)
            print(f"{folder.name} · {minor}: run by Python as the evaluator reads them, {caught['broad']} handlers broad and {caught['narrow']} not, {caught['silent']} silent; "
                  f"{caught['not known']} said not to be known, {caught['missed']} missed, as the limits say, {caught['not entered']} not entered")
            if not caught["broad"] or not caught["narrow"] or not caught["silent"]:
                sys.exit(f"{folder.name} · {minor}: Python ran no broad handler, or no other, or none that is silent, and so said nothing")
        if held.get("remedies"):
            of = tried(python, fixture, rules, held["remedies"], python == pythons[0])
            print(f"{folder.name} · {minor}: the remedies made as the findings say them, {of['loaded']} still load and {of['accepted by mypy']} are accepted by mypy")
        if hinted:
            has = ran_as_hinted(python, fixture, hinted, environment, facts)
            print(f"{folder.name} · {minor}: run by Python as the evaluator reads them, {has['hinted']} names hinted and {has['bare']} not, "
                  f"{has['enumerations']} enumerations, {has['declared']} types declared by a call")
            if not all(has[what] for what in ("hinted", "bare", "enumerations", "declared")):
                sys.exit(f"{folder.name} · {minor}: Python has no name of some kind, and so said nothing of it")
        for run in extended or []:
            of = ran_as_extended(python, fixture, run, environment, facts)
            print(f"{folder.name} · {minor}: run by Python as the evaluator reads them, {of['yes']} classes extend a name and {of['no']} do not, "
                  f"{of['not known']} said not to be known, {of['one of several']} of a name that two have, {of['of two worlds']} by what is installed")
            if not of["yes"] or not of["no"]:
                sys.exit(f"{folder.name} · {minor}: no class extends a name, or each does, and so Python said nothing")
        print(f"{folder.name} · {minor}: run by Python as the evaluator reads them, {ran['bound']} imports bound a module, "
              f"{ran['raised']} raised, {ran['skipped']} skipped; {ran['excused']} that Python ran otherwise are excused: a file that changes itself as it runs is on their way; "
              f"{ran['calls']} calls by name asked what they load beside what their rows name")
        compared_as[minor] = {key: ran[key] for key in ("bound", "raised", "skipped", "excused", "calls")}
        # A fixture that writes a call by name whose module the reading names, and none was asked: the comparison said nothing of them.
        if ran["calls written"] and not ran["calls"]:
            sys.exit(f"{folder.name} · {minor}: the fixture writes {ran['calls written']} calls that import by a name written out (each counted under each "
                     "order of the roots), and none was asked what it loads")
        took_out |= {path for path in rewritten if outside[os.path.realpath(fixture / path)]}
        compared = compared or bool(ran)
        if ran and not ran["bound"]:
            sys.exit(f"{folder.name} · {minor}: no import bound a module, so Python said nothing of what the evaluator reads")
    # What one Python runs otherwise, another may not reach: an entry is idle where no Python of the recording needs it.
    idle = sorted(set(rewritten) - took_out)
    if idle and compared and len(pythons) == 1:
        # One Python alone does not say that no other needs it: said, and the recording goes on, for no set is kept from one.
        print(f"{folder.name}: {', '.join(idle)}: excused nothing on this Python; a recording with every Python says whether any needs it")
    elif idle and compared:
        beside = {path: sorted(os.path.relpath(other, fixture) for other in BESIDE.get(os.path.realpath(fixture / path), ())) for path in idle}
        said = "; ".join(path + (f" (only beside {', '.join(others)})" if others else "") for path, others in beside.items())
        sys.exit(f"{folder.name}: {said}: named in `rewritten_at_run_time`, and no import that any Python ran otherwise than it is read has it "
                 "alone on its way, so nothing needs it; take the entry out, or of two that stand together the one that changes nothing")
    for answer in answers.values():
        environment = answer["environment"]
        if "compiled_classes" in environment:
            asked_of = {module: held for module, held in environment["compiled_classes"].items() if module in COMPILED}
            answer["environment"] = {**environment, "compiled_classes": asked_of}
    doc = {
        "schema": "eess-py-rules/1",
        "oracle": "CPython's `compile` of each file's bytes, by each interpreter, for whether each file reads (decision 3's declines on top), and `facts.py`'s oracle for its facts; the rules judged in Python by `record/py/rules.py` (spike 0695)",
        "recorder": "native/conformance/record/py/rules.py",
        "pythons": full,
        "inputs": {"rules.json": sha256((folder / "rules.json").read_bytes()), "fixture": tree_digest(fixture)},
        "rules": [case["name"] for case in rules],
        # How Python's own run of the fixture's imports compared with the reading, on each Python: those that bound a module or raised as
        # read, those not asked, and those that ran otherwise and are excused by a file of `rewritten_at_run_time`.
        "compared": compared_as,
        "answers": answers,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
