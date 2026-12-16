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

What is CPython's answer: whether each file reads (`ast.parse` of its bytes by each interpreter, so its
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
import hashlib
import importlib.util
import itertools
import json
import keyword
import os
import pathlib
import re
import subprocess
import sys
import tempfile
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


own_path = load("own_path")

# eess-py's own steps judged so far, on the subjects they are judged on (plan 0686, tasks 30 and 33 to 37).
JUDGED = {
    "functions": {"resideIn", "doNotResideIn", "arePublic", "areMethods", "areAsync", "haveDecorator",
                  "haveTypeHints", "notHaveTypeHints"},
    "modules": {"resideIn", "doNotResideIn", "notImport", "onlyImport", "expectMissing"},
    "variables": {"resideIn", "doNotResideIn", "arePublic", "areClassFields"},
}
SUBJECTS = ("functions", "modules", "calls", "references", "exceptHandlers", "variables", "comments")
SHARED = {"that", "and", "should", "andShould", "because", "rule", "excluding", "expectEmpty",
          "expectNonEmpty", "expectAllExcluded"}
FILTERS = {"resideIn", "doNotResideIn", "arePublic", "areMethods", "areAsync", "haveDecorator",
           "areClassFields", "catchBroadly", "areTypeIgnores"}

# Runs in the interpreter being recorded: for each file of a list (read from standard input), whether
# it reads, as one line of JSON. Nothing is run. The bytes are CPython's to read (`ast.parse` of the
# bytes: its byte-order mark and its coding cookie), and eess-py's decision 3 is applied on top: a
# file whose bytes are not UTF-8, with no cookie, is declined `not-utf-8`; a cookie naming a codec
# other than UTF-8 declines the file (`encoding`), but for an ASCII cookie over an ASCII body.
READER = r"""
import ast, io, json, re, sys, tokenize
out = {}
for path in json.load(sys.stdin):
    try:
        data = open(path, "rb").read()
    except OSError:
        out[path] = "not-read"
        continue
    try:
        codec, _ = tokenize.detect_encoding(io.BytesIO(data).readline)
    except SyntaxError:
        # With no cookie, bytes that are not UTF-8 on the first two lines fail here: decision 3's
        # `not-utf-8`, as anywhere else in the file.
        # A cookie is what PEP 263 says it is, which is this expression over a comment's line.
        cookie = any(re.match(rb"^[ \t\f]*#.*?coding[:=][ \t]*[-\w.]+", line) for line in data.splitlines()[:2])
        try:
            data.decode("utf-8")
            out[path] = {"syntax": 1}
        except UnicodeDecodeError:
            out[path] = {"syntax": 1} if cookie else "not-utf-8"
        continue
    if codec in ("utf-8", "utf-8-sig"):
        try:
            data.decode(codec)
        except UnicodeDecodeError:
            out[path] = "not-utf-8"
            continue
    elif not (codec == "ascii" and data.isascii()):
        out[path] = "encoding"
        continue
    try:
        ast.parse(data)
        out[path] = "facts"
    except SyntaxError as error:
        out[path] = {"syntax": error.lineno or 1}
    except (RecursionError, MemoryError):
        out[path] = "nested-too-deeply"
print(json.dumps(out))
"""

ENVIRONMENT = r"""
import _imp, importlib.machinery as machinery, json, sys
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
}))
"""


def glob_regex(glob: str, dot: bool = False) -> re.Pattern:
    """A glob as picomatch reads one: `**` any number of whole folders, `*` and `?` within one name,
    neither matching a name that starts with a dot but with `dot`; `{a,b}` alternatives."""
    out, i = "", 0
    name = r"(?!\.{1,2}(?:/|\Z))" if dot else r"(?!\.)"
    while i < len(glob):
        c = glob[i]
        if glob.startswith("**/", i):
            out += rf"(?:{name}[^/]*/)*"
            i += 3
        elif glob.startswith("/**", i) and i + 3 == len(glob):
            out += rf"(?:/{name}[^/]*)*"
            i += 3
        elif glob.startswith("**", i):
            out += rf"(?:{name}[^/]*(?:/{name}[^/]*)*)?"
            i += 2
        elif c == "*":
            # A `*` that begins a name never matches one that starts with a dot.
            out += rf"{name}[^/]*" if i == 0 or glob[i - 1] == "/" else r"[^/]*"
            i += 1
        elif c == "?":
            out += r"[^/]"
            i += 1
        elif c == "{":
            end = glob.index("}", i)
            out += "(?:" + "|".join(re.escape(a) for a in glob[i + 1:end].split(",")) + ")"
            i = end + 1
        else:
            out += re.escape(c)
            i += 1
    return re.compile(out + r"\Z")


def matches(glob: str, path: str) -> bool:
    if glob.startswith("!"):
        return not glob_regex(glob[1:]).match(path)
    return bool(glob_regex(glob).match(path))


def leave_out(folder: pathlib.Path, name: str):
    """Spike 0695 point 3: a folder is left out only by a marker; a package is always walked."""
    if (folder / "__init__.py").is_file() or (folder / "__init__.pyi").is_file():
        return None
    if (folder / "pyvenv.cfg").is_file():
        return "a venv: it holds pyvenv.cfg"
    if name.startswith("."):
        return "a hidden folder"
    if name in ("node_modules", "__pycache__"):
        return f"{name}, which is not the project's source"
    return None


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


def from_cwd(project: dict, path: str) -> str:
    """A path from the project's root written from the working directory, as a refusal names it."""
    root = project.get("root", ".").rstrip("/")
    return path if root in (".", "") else f"{root}/{path}"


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
                    left_out.append({"path": path, "reason": reason, "files": python_files(pathlib.Path(entry.path))})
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
            entry_out["files"] = python_files(target)
        else:
            entry_out["reason"] = f"a symbolic link to `{rel or '.'}`, which the walk enters there"
    for name in named:
        for gone in left_out:
            if name == gone["path"] or name.startswith(gone["path"] + "/"):
                return None, {"refusedFor": "the walk cannot enter it", "path": f"`{from_cwd(project, name)}`"}
    kept, passed, ignored = [], {}, {}
    seen = {"ignored": [], "others": [path for path in files if not path.endswith(".py")], "beside": {}}
    for path in files:
        if not path.endswith(".py"):
            continue
        parent = path.rsplit("/", 1)[0] if "/" in path else ""
        beside = beside_the_way(path)
        if beside is not None:
            ancestor, marker = beside
            reason = (f"{marker}; the walk enters it only toward a folder the rule names" if ancestor == parent
                      else f"in `{ancestor}`, {marker}, which the walk enters only toward a folder the rule names")
            entry = passed.setdefault(parent, {"path": parent, "reason": reason, "files": 0})
            entry["files"] += 1
            seen["beside"].setdefault(parent, []).append(path)
            continue
        glob = next((g for g in ignore if matches(g, path)), None)
        if glob is None:
            kept.append(path)
        else:
            ignored[glob] = ignored.get(glob, 0) + 1
            seen["ignored"].append(path)
    left_out += list(passed.values())
    left_out += [{"path": g, "reason": "the project's ignore", "files": n} for g, n in ignored.items()]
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
            refused = (misread_targets if name in ("notImport", "onlyImport") else misread_options)(name, step["args"])
            if refused:
                return None, refused
            # A name is compared with the project's own, so it is one.
            misnamed = [arg for arg in step["args"] if name in ("haveDecorator", "expectMissing") and not dotted(arg)]
            if misnamed:
                return None, {"refusedFor": "takes dotted names", "path": f'"{misnamed[0]}"'}
            # A condition asserts, so it is written after `.should()`: before it, it is refused.
            if name not in FILTERS and name != "expectMissing" and not asserting:
                return None, {"refusedFor": "written before .should()", "path": f"`{name}()`"}
            rule["steps"].append((name, step["args"]))
        else:
            return None, {"notJudged": f"{name}()"}
    named = {text for kind, texts in targets_of(rule) for text in texts if kind == "modulesNamed"}
    for name, args in rule["steps"]:
        for missing in args if name == "expectMissing" else []:
            if missing not in named:
                return None, {"refusedFor": "declares a name no condition of the rule has", "path": f"expectMissing('{missing}')"}
    return rule, None


def dotted(text) -> bool:
    return isinstance(text, str) and all(part.isidentifier() for part in text.split("."))


def misread_targets(name: str, args: list):
    """Why an import condition's made values are refused, if they are."""
    if not args:
        return {"refusedFor": f"{name}() takes one or more of", "path": "files()"}
    for arg in args:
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


def targets_of(rule) -> list:
    """The made values of the rule's import conditions, each its factory and its texts."""
    return [(arg["chain"][0]["name"], arg["chain"][0]["args"])
            for name, args in rule["steps"] if name in ("notImport", "onlyImport") for arg in args]


def target_said(kind: str, texts: list) -> str:
    quoted = ", ".join(f"'{text}'" for text in texts)
    return {"files": f"files {quoted}", "modulesNamed": f"modules named {quoted}", "stdlib": "the standard library",
            "thirdParty": "third-party modules"}[kind]


# The options each step reads (plan 0686, task 34), in the order a rule's sentence lists them; each is
# true or false, false being the same as leaving it out.
OPTIONS = {"haveTypeHints": ["ignoreStarArgs", "ignoreInitReturn", "refuseAny"]}


def misread_options(name: str, args: list):
    """Why a step given an options object is refused, if it is: an option it does not read, or a value
    the option does not take."""
    for options in args:
        if not isinstance(options, dict):
            continue
        for option, value in options.items():
            if option not in OPTIONS.get(name, []):
                return {"refusedFor": f"{name}()", "path": f"`{option}`"}
            if not isinstance(value, bool):
                return {"refusedFor": "not true or false", "path": f"`{option}`"}
    return None


def given(name: str, args: list) -> set:
    """The options a step was given."""
    return {option for options in args if isinstance(options, dict) for option, value in options.items() if value}


def words(name: str) -> str:
    """A step's name as a rule's sentence reads it: `doNotResideIn` is `do not reside in`."""
    return re.sub("[A-Z]", lambda m: " " + m.group(0).lower(), name)


def sentence(rule) -> str:
    """The rule as one sentence: the subject, its filters after "that", its conditions after "should"."""
    said, asserting = {False: [], True: []}, False
    for name, args in rule["steps"]:
        if name in ("that", "should"):
            asserting = name == "should"
        elif name in ("notImport", "onlyImport"):
            said[asserting].append(f"{words(name)} " + " or ".join(
                target_said(arg["chain"][0]["name"], arg["chain"][0]["args"]) for arg in args))
        elif name != "expectMissing":
            options = [words(o) for o in OPTIONS.get(name, []) if o in given(name, args)] if name in OPTIONS else []
            texts = [f"'{arg}'" for arg in args if isinstance(arg, str)]
            said[asserting].append(" ".join([words(name), *([", ".join(texts)] if texts else []), *([f"({', '.join(options)})"] if options else [])]))
    out = rule["subject"]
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


# What each condition's finding says to do, where the rule gives no suggestion of its own.
FIXES = {
    "haveTypeHints": "Annotate each place named with its type; a function that returns nothing returns `None`.",
    "notHaveTypeHints": "Remove the annotations named.",
    "notImport": "Remove the import, or move what needs it to a module the rule does not select.",
    "onlyImport": "Remove the import, or allow what it names.",
}
FIX_THE_CAUSE = "Fix the cause the message names, so the rule can judge this subject."
# The family's words on a finding nothing suppresses (the kernel's `UNSUPPRESSABLE`).
UNSUPPRESSABLE = (
    "This finding cannot be suppressed: not by .warn(), .asSeverity('warn'), .excluding(), a `// eess-exclude` comment, a baseline, or "
    "diff-aware mode. A preset's overrides: { id: 'off' } does remove it, by deleting the rule entirely — that is not a suppression, it "
    "is a permanent decision that never expires.")

CONDITIONS = {"haveTypeHints": have_type_hints, "notHaveTypeHints": not_have_type_hints}

YES, NO, UNKNOWN = "yes", "no", "unknown"
OWNERS = {"stdlib": "stdlib", "thirdParty": "third-party"}
# What Python gives every module, whatever its source binds (`dir(types.ModuleType)` and what the import
# system sets; a package's `__path__` among it).
OF_EVERY_MODULE = set(dir(types.ModuleType)) | {
    "__name__", "__doc__", "__package__", "__loader__", "__spec__", "__path__", "__file__", "__cached__",
    "__builtins__", "__dict__", "__annotations__", "__annotate__"}
# What the import system may load a module's file by, beside the interpreter's extension suffixes.
SOURCES = (".pyi", ".pyc", ".py")


class Reading:
    """What importlib finds each import and each name asked of it as, under one order of the roots."""

    def __init__(self, found: dict, finds: dict):
        self.finds = finds
        self.rows = {file: {(row["line"], row["level"], row["import"], row["name"]): row for row in rows}
                     for file, rows in found.items()}

    def find(self, name: str) -> dict:
        """What a module is found as; one no import statement can name (a keyword in it) is no module."""
        if name not in self.finds and not any(keyword.iskeyword(part) or not part.isidentifier() for part in name.split(".")):
            raise SystemExit(f"{name}: importlib was not asked of it")
        return self.finds.get(name, {"module": name, "found": "not-found"})


class Project:
    """What the imports of a project name, by importlib's answers under each order of its roots, CPython's
    facts and the files the walk saw. A file is one file by whatever path it is reached: its real path."""

    def __init__(self, cwd: pathlib.Path, root: pathlib.Path, project: dict, kept: list, left_out: list, seen: dict, roots: list, resolved):
        readings, self.environment, self.stdlib, facts = resolved
        self.root, self.real, self.at = root, root.resolve(), project.get("root", ".")
        self.cwd = cwd
        self.roots, self.readings = roots, readings
        self.paths = [pathlib.Path(p) for p in self.environment["sys_path"]]
        self.facts_by_file = {os.path.realpath(path): read for path, read in facts.items()}
        self.kept, self.seen = {}, set(seen["ignored"]) | set(seen["others"])
        self.kept_files, self.path_uses, self.moved = set(kept), {}, {}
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
        # Each link to a folder: where it lies, and the folder it leads to.
        self.links = []
        for left in left_out:
            at = root / left["path"]
            if at.is_symlink() and at.is_dir():
                self.links.append((self.real / left["path"], at.resolve()))
        self.placed, self.named, self.bearers = {}, {}, None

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
        return any((self.real / folder / "pyvenv.cfg").is_file() for path in paths if path is not None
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
                "names": {answer["module"]}.union(*(place["names"] for place in places)), "rivals": [], "replaced": None}

    def imported(self, answer: dict, reading: "Reading", file: str) -> dict:
        """A module an import names, and what may be found in its place: a file of the project that bears its
        name where it is found outside the project, and any other where a package over it sets its own path."""
        module = self.module(answer)
        if module["places"] and all(place["owner"] == "third-party" and not place["paths"] for place in module["places"]):
            module["rivals"] = [rival for rival in self.bearing(answer["module"], file, entries_of(answer))
                                if rival["file"] != os.path.realpath(file) and answer["module"] not in rival["names"]]
        # One that adds to its path has its own module found first, but a folder that is no package gives way
        # to another's that is.
        parent, sets = answer["module"].rpartition(".")[0], {"replaces"} | ({"adds"} if answer["found"] == "namespace" else set())
        while parent and not module["replaced"]:
            over = reading.find(parent)
            sets |= {"adds"} if over["found"] == "namespace" else set()
            if over["found"] == "file" and self.place(over["path"], False)["owner"] == "project" and self.path_use(over, reading.finds) in sets:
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
        """What a package does with its own path (`moves_its_path`), asked once of each under each order of the roots."""
        key = package["module"], package["path"], id(finds)
        if key not in self.moved:
            self.moved[key] = self.moves_its_path(package, finds)
        return self.moved[key]

    def moves_its_path(self, package: dict, finds: dict) -> str:
        """What a package does with its own `__path__` (`own_path.py`). What may change it without naming it only adds
        to it, as far as is known: a module its own folder holds is taken for the one found, which is a limit the plan
        states; and of an installed package it is not asked at all, which is another."""
        path = package["path"]
        if path not in self.path_uses:
            source = beside(pathlib.Path(path), self.environment["extension_suffixes"]) or path
            self.path_uses[path] = own_path.Reading(str(source), self.facts_by_file.get(os.path.realpath(source)))
        read = self.path_uses[path]
        if read.use == own_path.REPLACES or self.is_installed(path):
            return read.use
        given = [self.path_a_star_gives(package, star, finds) for star in read.stars]
        if own_path.REPLACES in given:
            return own_path.REPLACES
        return own_path.ADDS if read.unseen or own_path.ADDS in given else read.use

    @staticmethod
    def module_of_a_list(parts: tuple, facts: dict, module: str, package: bool):
        """The module whose `__all__` a name is, by the one import that binds its first part; none for any other."""
        rows = [row for row in facts["imports"] if (row["asname"] or row["name"] or row["module"].partition(".")[0]) == parts[0]]
        if len(rows) != 1:
            return None
        row, (_, *rest) = rows[0], parts
        base = absolute_module(row, module, package)
        if not rest:
            return base if row["name"] == "__all__" else None
        if base is None or rest[-1] != "__all__":
            return None
        first = f"{base}.{row['name']}" if row["kind"] == "from" else base if row["asname"] else base.partition(".")[0]
        return ".".join([first, *rest[:-1]])

    def may_move_unseen(self, package: dict, finds: dict) -> bool:
        """Whether something in a package may change its path without naming it, so that Python may find what nobody
        reading it would say."""
        self.path_use(package, finds)
        read = self.path_uses[package["path"]]
        return read.unseen or any(self.path_a_star_gives(package, star, finds) == own_path.ADDS for star in read.stars)

    def is_installed(self, path: str) -> bool:
        """Whether a file lies in what is installed, and is none the walk of the project met."""
        real = pathlib.Path(os.path.realpath(path))
        owner = self.holder(real, True) or self.holder(pathlib.Path(os.path.normpath(path)), False)
        return owner in ("third-party", "stdlib") and str(real) not in self.kept and self.inside(real, self.real) not in self.seen

    def path_a_star_gives(self, package: dict, star: tuple, finds: dict) -> str:
        """What `from m import *` does to the path of a package: another one where the `__all__` of `m` lists `__path__`."""
        return self.path_a_list_gives(absolute_module({"level": star[0], "module": star[1]}, package["module"], True), finds, set())

    def path_a_list_gives(self, module, finds: dict, asked: set) -> str:
        """Whether the `__all__` of a module lists `__path__` (`replaces`), does not (`reads`), or is not read (`adds`).
        One put together from the lists of other modules is followed into them. No module of the standard library
        lists it, as each of the four Pythons was asked."""
        if module in asked:
            return own_path.READS
        asked.add(module)
        answer = finds.get(module) if module else None
        if answer is None or answer["found"] in ("not-found", "declined"):
            return own_path.ADDS
        if answer["found"] != "file" or self.place(answer["path"], False)["owner"] == "stdlib":
            return own_path.READS
        source = beside(pathlib.Path(answer["path"]), self.environment["extension_suffixes"]) or pathlib.Path(answer["path"])
        facts = self.facts_by_file.get(os.path.realpath(source))
        if facts is None or binds_all_unread(facts):
            return own_path.ADDS
        texts, named, read = own_path.listed(str(source))
        if "__path__" in texts:
            return own_path.REPLACES
        lists = [self.module_of_a_list(each, facts, module, answer["package"]) for each in named]
        if not read or None in lists:
            return own_path.ADDS
        given = [self.path_a_list_gives(each, finds, asked) for each in lists]
        return own_path.REPLACES if own_path.REPLACES in given else own_path.ADDS if own_path.ADDS in given else own_path.READS

    def why_declined(self, module: str, finds: dict):
        """Why a module importlib's finders do not find is not known to be missing (ADR-026 clause 3)."""
        if module.partition(".")[0] == "__main__":
            return "`__main__` is whichever script runs; import the module by its name, not as `__main__`"
        parent = module.rpartition(".")[0]
        while parent:
            package = finds.get(parent)
            # Any package over it: what lies between them may be another's too.
            if package and package["found"] == "file" and package["package"] and self.path_use(package, finds) != own_path.READS:
                return (f"no folder holds `{module}`, and the package `{parent}` sets, or may set, its own `__path__`; make the package a "
                        "namespace package (no `__init__.py`), or import its submodules by their full names")
            parent = parent.rpartition(".")[0]
        finders, lines = self.environment["meta_path_finders"], self.environment["pth_import_lines"]
        if finders:
            return (f"no folder holds `{module}`, and the environment's own import finder (`{', '.join(finders)}`) may; install the "
                    "project as a plain package, or add the folder the finder serves as a root")
        if lines:
            return (f"no folder holds `{module}`, and what a `.pth` line runs (`{'; '.join(lines)}`) may; leave the `.pth` import "
                    "line out of the environment eess-py reads, or add the folder it serves as a root")
        return None

    def nowhere(self, names: list, finds: dict, absolute: bool) -> dict:
        """A module no folder holds: the names it would have, and why it is not known."""
        declined = self.why_declined(names[0], finds)
        return {"unplaced": names, "missing": absolute and not declined,
                "why": declined or (f"no root and no folder of the environment's path holds `{names[0]}`; correct the name, "
                                    "install it where the rules run, or give the root that holds it")}

    def source_of(self, package: dict):
        """The facts of a package's or module's source; none for one that is not the project's, whose source no
        rule reads, or that has none."""
        place = self.place(package["path"], False)
        ours = place["owner"] == "project" or place["paths"]
        source = beside(pathlib.Path(place["file"]), self.environment["extension_suffixes"])
        return self.facts_by_file.get(str(source) if source else place["file"]) if ours else None

    def source_path(self, module: dict) -> str:
        """The file a module's source is read from: the one beside it for an extension."""
        path = pathlib.Path(self.place(module["path"], False)["file"])
        return str(beside(path, self.environment["extension_suffixes"]) or path)

    def written_in(self, package: dict, row: dict, reading: "Reading") -> dict:
        """What an import written in a module is found as, the module the one it was itself found as."""
        module, *submodule = inside_names(package["module"], package["path"], row) or [None]
        if module is None:
            return {"module": None, "found": "not-found", "submodule": None}
        answer = reading.find(module)
        held = answer["found"] == "namespace" or answer["found"] == "file" and answer["package"]
        found = reading.find(submodule[0]) if submodule and held else None
        return {**answer, "submodule": found if found and found["found"] in ("file", "namespace", "frozen") else None}

    def bound(self, package: dict, name: str, reading: "Reading", running: tuple, seen=()) -> str:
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
        while inner and before is None:
            scope = inner.pop()
            inner += scope["children"]
            others = others or any(s["name"] == name and "declared_global" in s["flags"] and {"assigned", "imported"} & set(s["flags"])
                                   for s in scope["symbols"])
        itself = annotated = False
        for row in above(read["imports"]):
            if row["function"] or row["name"] == "*" or (row["asname"] or row["name"] or row["module"].partition(".")[0]) != name:
                continue
            answer = self.written_in(package, row, reading)
            named = answer["submodule"] if row["name"] else answer if row["asname"] else None
            if named and named["module"] == submodule:
                itself = True
            elif row["name"] == name and answer["module"] == package["module"]:
                # `from . import x`, where there is no `x`: it binds nothing.
                annotated = True
            else:
                others = True
        # An annotation alone (`x: int`) binds nothing.
        annotated = annotated or bool(own) and not others and not itself
        if others or is_bound and not itself and not annotated:
            return YES
        stars = [row for row in above(read["imports"]) if row["name"] == "*" and not row["function"]]
        for row in stars:
            answer = self.written_in(package, row, reading)
            if answer["found"] == "file" and answer["path"] not in seen:
                held = self.star_binds(answer, name, reading, running, (*seen, answer["path"]))
                if held != NO:
                    return held
            elif answer["found"] == "namespace" and self.loaded(answer, name, reading) == UNKNOWN:
                return UNKNOWN
            elif answer["found"] not in ("file", "namespace"):
                return UNKNOWN
        if any(s["name"] == "__getattr__" and {"assigned", "imported"} & set(s["flags"]) for s in top["symbols"]):
            return YES if any(name in (change["names"] or []) for change in read["all"]) else UNKNOWN
        return "itself" if itself else NO

    def star_binds(self, module: dict, name: str, reading: "Reading", running: tuple, seen) -> str:
        """Whether `from module import *` binds a name."""
        held = self.bound(module, name, reading, running, seen)
        read = self.source_of(module)
        if read is None:
            return UNKNOWN
        if binds_all_unread(read):
            return UNKNOWN
        if read["all"]:
            if any(name in (change["names"] or []) for change in read["all"]):
                return YES
            return UNKNOWN if any(change["names"] is None for change in read["all"]) else NO
        if name.startswith("_"):
            return NO
        return YES if held == "itself" else self.loaded(module, name, reading) if held == NO else held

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
        """What an import names under one order of the roots: its module, what else it names, and whether
        that is all it names (`alone`)."""
        answer = reading.rows[file][row["line"], row["level"], row["module"], row["name"]]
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
            modules = [{"module": each, "places": [], "namespace": False, "names": {each}, "rivals": [], "replaced": None} for each in provided]
            out["others"] = modules if name != "*" else [
                {"may": modules, "why": f"a `*` import of `{module}` takes the modules it holds; import each by name"}]
        elif name == "*":
            if package:
                names, any_other = self.starred(answer, reading)
                for each in names:
                    out["others"] += self.named_from(answer, each, reading.find(f"{module}.{each}"), reading, row, file)[0]
                if any_other:
                    read = self.source_of(answer)
                    private = read is None or read["all"]
                    out["others"].append({"may": [self.imported(found, reading, file) for child in self.children(answer)
                                                  if child not in names and (private or not child.startswith("_"))
                                                  for found in [reading.find(f"{module}.{child}")] if found["found"] in ("file", "namespace")],
                                          "why": f"which modules of `{module}` a `*` import takes is not read from its `__init__`; import each by name"})
        elif name and (package or answer["found"] == "namespace"):
            out["others"], out["alone"] = self.named_from(answer, name, answer["submodule"], reading, row, file)
        elif name and answer["found"] == "file":
            # A module that is no package holds no other, so a name it does not bind is nothing's.
            running = (None if row["function"] else os.path.realpath(file), row["line"])
            held, full = self.bound(answer, name, reading, running), f"{module}.{name}"
            rivals = self.bearing(full, file, entries_of(answer))
            if held == NO:
                out["others"] = [self.nowhere([full], finds, not row["level"])]
            elif held == UNKNOWN and rivals:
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

    def named_from(self, package: dict, name: str, submodule, reading: Reading, row: dict, file: str) -> tuple:
        """What `from package import name` names beside the package, and whether it names that alone."""
        full, finds = f"{package['module']}.{name}", reading.finds
        # What a module imports from itself is there only where it bound it before, but in a function's body.
        running = (None if row["function"] else os.path.realpath(file), row["line"])
        if submodule and submodule["found"] not in ("not-found", "stdlib"):
            if package["found"] == "namespace":
                return [self.imported(submodule, reading, file)], True
            held = self.bound(package, name, reading, running)
            return [self.imported(submodule, reading, file)], held in (NO, "itself")
        if package["found"] == "namespace":
            return [self.nowhere([full], finds, not row["level"])], False
        held = self.bound(package, name, reading, running)
        if self.path_use(package, finds) != own_path.READS:
            return [] if held == YES and always_binds(package["path"], name, package["module"]) else [
                {"perhaps": full, "owner": self.owner(package), "why": self.why_declined(full, finds), "in": (file, entries_of(package)),
                 "spans": self.owner(package) != "stdlib"}], False
        if held in (NO, "itself"):
            return [self.nowhere([full], finds, not row["level"])], False
        if held == UNKNOWN:
            return [{"perhaps": full, "owner": self.owner(package), "spans": False, "in": (file, entries_of(package)),
                     "why": f"no folder holds `{full}`, and whether `{package['module']}` binds `{name}` is not read; import it from the module that defines it"}], False
        return [], False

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
            if kind != "modulesNamed":
                return UNKNOWN
            names = thing["unplaced"]
            if names and self.under(names[0], texts):
                return YES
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

    def settles(self, texts: list, first: str, missing: set) -> bool:
        """Whether a name no folder holds, whose first part is `first`, is certainly none of the modules a
        `modulesNamed` names: each of those lies outside the project or is declared missing, and nothing in
        the project's folder, nor in what is named, is called `first`."""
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
        if self.bearers is None:
            self.bearers = importable_stems(self.root, self.environment["extension_suffixes"])
        stems, whole = self.bearers
        return whole and first not in stems

    def known_to_python(self, name: str) -> bool:
        """Whether the standard library has a module of this name that no folder holds (`msvcrt`, `os.path`)."""
        top, dotted, _ = name.partition(".")
        in_path = any(reading.find(name)["found"] == "stdlib" for reading in self.readings)
        return in_path and (not dotted or self.stdlib.get(name) == "provided")

    def shown(self, thing: dict) -> str:
        if "unplaced" in thing:
            return f"`{thing['unplaced'][0]}`"
        if "perhaps" in thing:
            return f"`{thing['perhaps']}`"
        paths = [path for place in thing["places"] for path in place["paths"]]
        return f"`{thing['module']}`" + (f" (`{self.from_cwd(paths[0])}`)" if paths else "")

    def why(self, thing: dict) -> str:
        """Why a thing is not known."""
        if "why" in thing:
            return thing["why"]
        if thing["replaced"]:
            return (f"the package `{thing['replaced']}` sets, or may set, its own `__path__`, so another file may be found as `{thing['module']}` first; make it "
                    "a namespace package (no `__init__.py`), or import the module by the folder it lies in")
        rivals = [path for rival in thing["rivals"] for path in rival["paths"]]
        if rivals:
            return (f"`{thing['module']}` is found outside the project, and the project's `{self.from_cwd(rivals[0])}` is a module of that name too, "
                    "under a root that is not given; give the root that holds it")
        for place in thing["places"]:
            if place["behind"]:
                return (f"`{thing['module']}` is `{self.from_cwd(place['behind'])}`, reached through a link to what the walk does not "
                        "read; set project(root=…) to a folder that holds both")
            if place["unread"]:
                return (f"`{thing['module']}` is `{self.from_cwd(place['unread'])}`, which the walk leaves out and the environment's path "
                        "holds; give its folder as a root, or leave it out of the environment")
        return (f"`{thing['module']}` is a namespace package whose folders are not all the project's, or not all another's; import the "
                "module of it that is meant")

    def import_condition(self, only: bool, targets: list, file: str, facts: dict, own, missing: set):
        """Each import the condition finds wrong, and each it cannot judge: its line, what is said, and
        whether it is a cause."""
        for row in facts["imports"]:
            if row["level"] == 0 and row["module"] == "__future__":
                continue
            said = self.said(only, targets, row, file, own, missing)
            if said:
                yield said
        dynamic = {"importlib.import_module", "importlib.__import__", "__import__", "builtins.__import__"}
        for read in facts["references"]:
            if read["qualified"] is None and read["declined"] is None:
                continue
            if self.named_by(read, facts, file, own, plain=True).asked(dynamic) is not False:
                yield read["line"], (f"what `{read['name']}` imports is not known: it imports a module by name when it runs; "
                                     "write an import statement, or leave this module out of the rule"), True

    def orders(self, file: str, own) -> list:
        """The answers of each order of the roots that loads the module the file is; all of them for a file
        that is no module, and none for one no order loads."""
        if own is None:
            return self.readings
        return [reading for reading in self.readings
                if reading.find(own)["found"] == "file" and os.path.normpath(reading.find(own)["path"]) == os.path.normpath(file)]

    def every_thing(self, row: dict, file: str, own) -> list:
        """What an import names under each order of the roots that can be, each answer once."""
        orders = self.orders(file, own)
        if not orders and row["level"]:
            return [{"module": {"unplaced": [], "missing": False,
                                "why": "no order of the roots loads this file as the module it is, for another of its name is found first; give its "
                                       "package a name of its own, or set project(root=…) to a folder that holds one of them"},
                     "others": [], "alone": False}]
        out, known = [], set()
        for reading in orders or self.readings:
            named = self.things(row, reading, file)
            # A namespace package's folders are the same ones in whichever order.
            same = repr([named["alone"], *(self.which(thing) for thing in (named["module"], *named["others"]))])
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
        written = ("lazy " if row["lazy"] else "") + (
            f"from {'.' * row['level']}{row['module'] or ''} import {row['name']}" if row["kind"] == "from" else f"import {row['module']}")
        written += f" as {row['asname']}" if row["asname"] else ""
        every = self.every_thing(row, file, own)
        answers = [self.one(only, targets, row, written, named, missing) for named in every]
        if all(answer is None for answer in answers):
            return None
        if None not in answers and len({cause for _, _, cause in answers}) == 1:
            return min(answers)
        files = sorted({self.lies(named) for named in every})
        which = (f"what {files[0]} gives by that name turns on which root comes first" if len(files) == 1
                 else f"it is {' or '.join(files)}, by which root comes first" if len(files) <= 4
                 else f"it is {', '.join(files[:3])} or one of {len(files) - 3} others, by which root comes first")
        return row["line"], (f"what `{written}` imports is not known: {which}; give the modules "
                             "names of their own, or set project(root=…) to a folder that holds one"), True

    def lies(self, named: dict) -> str:
        thing = named["others"][0] if named["others"] else named["module"]
        if "places" not in thing:
            return "no module"
        place = thing["places"][0] if thing["places"] else None
        if place is None:
            return f"`{thing['module']}`"
        at = place["paths"][0] if place["paths"] else place["behind"] or place["unread"]
        return f"`{self.from_cwd(at)}`" if at else f"`{thing['module']}`"

    def one(self, only: bool, targets: list, row: dict, written: str, named: dict, missing: set):
        """What the condition says of an import that names one thing certain."""
        open_ = None
        if only:
            for thing in named["others"] if named["alone"] else [named["module"], *named["others"]]:
                answer = self.allows(targets, thing, row["try_import_error"])
                if answer == YES:
                    continue
                if answer == NO:
                    allowed = " or ".join(target_said(*target) for target in targets)
                    return row["line"], f"`{written}` imports {self.shown(thing)}, which is none of what the rule allows: {allowed}", False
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
                        return row["line"], f"`{written}` imports {self.shown(thing)}, which the rule forbids: {target_said(kind, texts)}", False
                    if answer == UNKNOWN:
                        open_ = open_ or thing
        return (row["line"], f"what `{written}` imports is not known: {self.why(open_)}", True) if open_ else None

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
            prefixes = [".".join(parts[:n]) for n in range(len(parts), 0, -1)]
            held = [prefix for prefix in prefixes if self.found(prefix) or self.known_to_python(prefix)]
            out.append(held[0] if held else ".".join(parts[:-1]) or text)
        return out

    def named_by(self, read, facts, file: str, own, plain=False) -> "Names":
        """What a name the module reads may name, and why which of them is not known."""
        written = ".".join(read["parts"])
        package = file.endswith("/__init__.py")
        if read["qualified"] is None and read["declined"] is None:
            # Bound by the module itself: as written, or by each name of the module.
            names = self.module_names_of(file)
            return Names(self, [{written, *(f"{name}.{written}" for name in names)}], None, set(), [])
        orders = self.orders(file, own) or self.readings
        options, why, unnamed, gone = [], None, set(), []
        starred = read["declined"] == "star-import"
        rows = [row for row in facts["imports"] if row["name"] == "*"] if starred else [facts["imports"][at] for at in read["imports"]]
        for reading in orders:
            named, past = {written} if starred else set(), False
            for row in rows:
                module, answer = absolute_module(row, own, package), reading.rows[file][row["line"], row["level"], row["module"], row["name"]]
                if starred:
                    full = [module or "", *read["parts"]]
                elif row["kind"] == "from":
                    full = [module or "", row["name"], *read["parts"][1:]]
                else:
                    full = [module if row["asname"] else module.partition(".")[0], *read["parts"][1:]]
                last = ".".join(full).rpartition(".")[2]
                if module is None:
                    past = True
                    unnamed.add(last)
                    continue
                # Nothing holds the module: it may be one that has another name, and then this is what it defines.
                if not plain:
                    said = self.things(row, reading, file)
                    for thing in [said["module"], *said["others"]]:
                        # One another may be found before, or that stands in for the project's own, is not known either.
                        other = thing.get("replaced") or "places" in thing and thing["rivals"]
                        each = (thing["unplaced"][0], last, thing["missing"], False) if thing.get("unplaced") else (thing["module"], last, False, True) if other else None
                        gone += [each] if each and each not in gone else []
                named.add(".".join(full))
            if read["qualified"] is not None:
                named, why_here = {read["qualified"]}, None
            elif starred:
                why_here = f"a `*` import may bind `{written}`"
            else:
                why_here = (f"`{written}` is imported past the top-level package" if past else
                            f"`{written}` is imported as " + " and ".join(f"`{name}`" for name in sorted(named)) if len(named) > 1 else None)
            why = why or why_here
            options.append(named if plain else set().union(*(self.spelled(name, reading) for name in named)))
        return Names(self, options, why, unnamed, [] if plain else gone)

    def module_names_of(self, file: str) -> set:
        return self.place(file, False)["names"]


class Names:
    """The names a read may have under each order of the roots, and why which is not known."""

    def __init__(self, project: Project, options: list, why, unnamed: set, gone: list):
        self.project, self.options, self.why, self.unnamed, self.gone = project, options, why, unnamed, gone

    def asked(self, texts) -> object:
        """Whether one of `texts` is what is named: true, false, or why it is not known."""
        def plain(name):
            return name.removeprefix("builtins.")

        asked = {plain(name) for text in texts for reading in self.project.readings for name in self.project.spelled(text, reading)}
        held = [any(plain(name) in asked for name in names) for names in self.options]
        lasts = {name.rpartition(".")[2] for name in asked}
        if self.why is not None and (any(held) or lasts & self.unnamed):
            return self.why
        if self.why is None and all(held):
            return True
        if self.why is None and any(held):
            return "which module it comes from turns on which root comes first"
        for module, last, absolute, found in self.gone:
            if last not in {text.rpartition(".")[2] for text in texts}:
                continue
            if not absolute or not self.project.settles(self.project.modules_of_names(texts), module.partition(".")[0], set()):
                return (f"`{module}`, which it comes from, may be another module than the one found" if found else
                        f"`{module}`, which it comes from, is no module eess-py finds")
        return False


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


def always_binds(init: str, name: str, package: str) -> bool:
    """Whether the `__init__` of `package` binds a name by a statement that runs whenever it does: one of the module's
    own body, by Python's parse of it, under no `if`, `try` or other block; and nothing in it may unbind it again. An
    import of the package's own submodule of that name is no other binding: it is the module itself."""
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        body = ast.parse(pathlib.Path(init).read_bytes()).body
    if name in unbound(body):
        return False
    itself = f"{package}.{name}"
    for node in body:
        if isinstance(node, ast.ImportFrom):
            base = absolute_module({"level": node.level, "module": node.module}, package, True)
            bound = [alias.asname or alias.name for alias in node.names if f"{base}.{alias.name}" != itself]
        elif isinstance(node, ast.Import):
            bound = [alias.asname or alias.name.partition(".")[0] for alias in node.names if not (alias.asname and alias.name == itself)]
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            bound = [node.name]
        elif isinstance(node, ast.Assign):
            bound = [each for target in node.targets for each in names_in(target)]
        else:
            bound = names_in(node.target) if isinstance(node, ast.AnnAssign) and node.value else []
        if name in bound:
            return True
    return False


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


def importable_stems(folder: pathlib.Path, suffixes: list) -> tuple:
    """Every name some file or folder under `folder` could be imported by, links by their own names and not
    entered; and whether each folder could be read."""
    stems, whole, inside = set(), True, [folder]
    while inside:
        try:
            entries = list(os.scandir(inside.pop()))
        except OSError:
            whole = False
            continue
        for entry in entries:
            if entry.is_dir(follow_symlinks=False):
                inside.append(entry.path)
                stems.add(entry.name)
            elif entry.is_symlink() or entry.name.endswith((*suffixes, *SOURCES)):
                stems |= {entry.name, entry.name.split(".")[0]}
    return stems, whole


def target_faults(rule, project: Project, cwd: pathlib.Path, root: pathlib.Path, files: list, left_out: list, seen: dict):
    """What is wrong with the rule's targets themselves: the findings' messages and what each says to do, and
    the causes' messages."""
    faults, causes = [], []
    missing = missing_of(rule)
    for kind, texts in targets_of(rule):
        for text in texts:
            if kind == "files":
                if not any(matches(text, path) for path in files):
                    why = diagnose(text, root, rule["project"], files, left_out, seen)
                    faults.append((f"this rule's target files('{text}') names no file: {why}", "Correct the glob."))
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
                                "send the path of the interpreter the rules run in")
                elif project.stdlib[text] != "missing":
                    raise SystemExit(f"{text}: the interpreter has it, and the fixture's standard library does not")
            if known:
                if text in missing:
                    at = [path for a in found[:1] for path in ([a["path"]] if a["found"] == "file" else a.get("portions", []))]
                    shown = [pathlib.Path(p).relative_to(cwd).as_posix() if pathlib.Path(p).is_relative_to(cwd) else p for p in at]
                    is_ = " and ".join(f"`{p}`" for p in shown) or "the standard library's"
                    faults.append((f"this rule's .expectMissing('{text}') has expired: `{text}` is {is_}.", "Remove the declaration."))
            elif text in missing:
                continue
            elif declined:
                causes.append(f"whether the target modulesNamed('{text}') names a module is not known: {declined}, "
                              f"or declare it with .expectMissing('{text}')")
            else:
                folders = [at for at in project.found(text) if project.only_folders(at)]
                at = pathlib.Path(folders[0]["portions"][0]) if folders else None
                why = (f"the folder `{at.relative_to(cwd).as_posix() if at.is_relative_to(cwd) else at}` holds no Python" if at else
                       f"no root and no folder of the environment's path holds `{text}`")
                faults.append((f"this rule's target modulesNamed('{text}') names no module: {why}",
                               f"Correct the name; where no environment is meant to hold it, declare it with .expectMissing('{text}')."))
    return faults, causes


def missing_of(rule) -> set:
    """The names `.expectMissing()` declares."""
    return {name for step, args in rule["steps"] if step == "expectMissing" for name in args}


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
        held = project.named_by(reads[(name["line"], name["col"], tuple(name["parts"]))], facts, file, own).asked(asked)
        if held is True:
            return True
        why_not = why_not or held or None
    return why_not if why_not else False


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
    read = glob_regex(glob)
    ignored = sum(bool(read.match(path)) for path in seen["ignored"])
    if ignored:
        return f"it matches {plural(ignored)} the project's ignore leaves out"
    for left in left_out:
        at, reason = left["path"], left["reason"]
        if "a symbolic link" in reason or reason == "the project's ignore":
            if glob == at or glob.startswith(at + "/"):
                return f"it names `{at}`, {reason}"
            continue
        inside = [p.relative_to(root).as_posix() for p in map(pathlib.Path, python_paths(root / at))]
        matched = sum(bool(read.match(path)) for path in inside)
        if matched:
            return f"it matches {plural(matched)} in `{at}`, which the walk leaves out: {reason}"
    others = [path for path in seen["others"] if read.match(path)]
    if others:
        more = f" and {len(others) - 1} more" if len(others) > 1 else ""
        return f"it matches no Python file, only others (`{others[0]}`{more})"
    folder = glob.rstrip("/")
    if folder and any(path.startswith(folder + "/") for path in files):
        return f"it names a folder, and a glob matches files: write '{folder}/**'"
    hidden = glob_regex(glob, dot=True)
    for path in files:
        if hidden.match(path):
            return f"`*` and `**` pass over a name that starts with a dot (`{path}`): write that name out"
    at = project.get("root", ".").rstrip("/")
    if glob.startswith(at + "/") and any(matches(glob[len(at) + 1:], path) for path in files):
        return f"a glob is read from the project's root `{at}`: write '{glob[len(at) + 1:]}'"
    return "no file under the project's root has such a path: a segment is misspelt, or names what is not there"


def dead_globs(rule, root: pathlib.Path, files: list, left_out: list, seen: dict):
    """The kernel's finding for each glob that leaves nothing out, and the diagnosis of those that select
    nothing."""
    selecting, excluding = [], []
    if not files:
        return selecting, excluding
    project = rule["project"]
    for name, args in rule["steps"]:
        if name not in ("resideIn", "doNotResideIn"):
            continue
        glob = args[0].lstrip("!")
        if any(matches(glob, path) for path in files):
            continue
        why = diagnose(glob, root, project, files, left_out, seen)
        negated = (len(args[0]) - len(glob)) % 2 == 1
        if (name == "resideIn") != negated:
            selecting.append(f"{name}('{args[0]}') matches no file: {why}")
        else:
            excluding.append(f"{name}('{args[0]}') matches no file, so it leaves nothing out — {why}")
    for glob in project.get("ignore", []):
        if not any(matches(glob, path) for path in files + seen["ignored"]):
            why = diagnose(glob, root, project, files, left_out, seen)
            excluding.append(f"project({{ ignore }}) glob '{glob}' matches no file, so it leaves nothing out — {why}")
    return selecting, excluding


def admitted_path(rule, path: str) -> bool:
    return all(
        matches(args[0], path) if name == "resideIn" else not matches(args[0], path)
        for name, args in rule["steps"]
        if name in ("resideIn", "doNotResideIn")
    )


# Why a file has no facts, as its cause says it; of a syntax error only that it is one: its words are the
# parser's, which the runner does not compare.
NO_FACTS = {
    "not-utf-8": "its bytes are not UTF-8 (convert it, or leave it out of the project's files)",
    "encoding": "its cookie names a codec other than UTF-8 (convert it, or leave it out of the project's files)",
    "nested-too-deeply": "nested too deeply (simplify the nesting, or leave the file out of the project's files)",
    "not-read": "it cannot be read",
}


def no_facts(file: str, read) -> dict:
    """The cause a file with no facts is: every subject in it is undecided (ADR-021)."""
    syntax = isinstance(read, dict)
    why = "a syntax error" if syntax else NO_FACTS[read]
    return {"file": file, "element": file, "line": read["syntax"] if syntax else 1, "message": f"`{file}` has no facts: {why}"}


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
    selected, undecided, causes = [], [], []
    root = pathlib.Path(os.path.normpath(root))
    at_roots = [pathlib.Path(os.path.normpath(fixture / r)) for r in roots]
    imports = Project(fixture, root, project, files, left_out, seen, at_roots, resolved) if resolved and files else None
    for path in files:
        if not admitted_path(rule, path):
            continue
        if reads[str(root / path)] != "facts":
            undecided.append(no_facts(from_cwd(project, path), reads[str(root / path)]))
            continue
        read = facts[str(root / path)]
        if rule["subject"] == "functions":
            elements = [d for d in read["defs"] if d["kind"] == "function"]
        elif rule["subject"] == "variables":
            elements = read["variables"]
        else:
            elements = [None]
        own, _ = module_name(root / path, at_roots)
        for element in elements:
            holds = admitted(rule, element, read, imports, str(root / path), own)
            if holds is True:
                selected.append((path, read, element))
            elif holds is not False:
                asked = next(args for name, args in rule["steps"] if name == "haveDecorator")
                undecided.append({
                    "file": from_cwd(project, path), "element": element["qualname"], "line": element["first_line"],
                    "message": f"whether a decorator of `{element['qualname']}` is {' or '.join(f'`{a}`' for a in asked)} is not known: {holds}"})
    outcome, findings, examined = [], [], len(selected)
    source_empty = not files
    selecting, excluding = dead_globs(rule, root, files, left_out, seen)
    asserts_nothing = bool(selected) and rule["expect"] is None and (not conditions or misplaced)
    faults = []
    if files and targets_of(rule):
        faults, open_ = target_faults(rule, imports, fixture, root, files, left_out, seen)
        causes += [{"file": "", "element": rule["id"] or sentence(rule), "line": 0, "message": message} for message in open_]
    said = sentence(rule)
    meant = {"because": rule["because"], "docs": rule["docs"]}
    if not asserts_nothing and conditions:
        for name, args in conditions:
            for path, read, element in selected:
                file = from_cwd(project, path)
                if name in CONDITIONS:
                    found = [(element["qualname"], element["first_line"], message, False)
                             for message in CONDITIONS[name](element, read, given(name, args))]
                else:
                    own, _ = module_name(root / path, at_roots)
                    targets = [(arg["chain"][0]["name"], arg["chain"][0]["args"]) for arg in args]
                    found = [(own or file, *answer) for answer in
                             imports.import_condition(name == "onlyImport", targets, str(root / path), read, own, missing_of(rule))]
                for element_name, line, message, cause in found:
                    if cause:
                        causes.append({"file": file, "element": element_name, "line": line, "message": message})
                        continue
                    findings.append({"rule": said, "ruleId": rule["id"], "file": file, "element": element_name, "line": line,
                                     "message": message, **meant, "suggestion": rule["suggestion"] or FIXES[name]})
    if rule["select"]:
        return select(rule, selected, undecided, selecting, excluding, project, root, at_roots, files, left_out)
    findings += [{"rule": said, "ruleId": rule["id"], "file": "", "element": rule["id"] or said, "line": 0, "message": fault,
                  **meant, "suggestion": f"{fix} {UNSUPPRESSABLE}", "unsuppressable": True} for fault, fix in faults]
    # One finding for each cause, whatever asks it twice; those of subjects are what is counted.
    told = {}
    for cause in undecided + causes:
        told.setdefault((cause["file"], cause["line"], cause["message"]),
                        {"rule": said, "ruleId": rule["id"], **cause, **meant, "suggestion": f"{FIX_THE_CAUSE} {UNSUPPRESSABLE}",
                         "unsuppressable": True})
    counted = {(cause["file"], cause["line"], cause["message"]) for cause in undecided}
    findings += told.values()
    if examined == 0:
        if source_empty:
            outcome.append("zero-loaded")
        elif rule["expect"] == "expectNonEmpty":
            outcome.append("unmet-expect-non-empty")
        elif rule["expect"] is None and selecting and not selected:
            outcome.append("dead-glob: " + "; ".join(selecting))
        elif rule["expect"] is None and not counted:
            outcome.append("zero-examined")
    elif asserts_nothing:
        outcome.append("asserts-nothing: " + ("misplaced" if misplaced else "no condition" if should else "no should"))
    elif rule["expect"] == "expectEmpty":
        outcome.append("expired-expect-empty")
    outcome += [f"dead-exclusion: {site}" for site in excluding]
    return {"examined": examined, "sourceEmpty": source_empty, "undecided": len(counted), "kernel": outcome,
            "findings": findings, "red": bool(outcome or findings), "leftOut": left_out}


def select(rule, selected, undecided, selecting, excluding, project, root, at_roots, files, left_out):
    """What `.select()` hands back: the elements the filters hold of, or why it cannot: it reports no
    finding, so it refuses what a rule would report (ADR-021 clause 6)."""
    if undecided:
        return {"refusedFor": "select() cannot answer: a predicate cannot judge a subject", "path": undecided[0]["message"]}
    dead = excluding + ([] if rule["expect"] == "expectEmpty" else selecting)
    if dead:
        return {"refusedFor": "select() cannot answer: a glob of the rule matches no file", "path": dead[0].replace(" matches no file, so it leaves nothing out — ", " matches no file: ")}
    elements = []
    for path, _, element in selected:
        file = from_cwd(project, path)
        if rule["subject"] == "modules":
            elements.append({"element": module_name(root / path, at_roots)[0] or file, "file": file, "line": 1})
        else:
            elements.append({"element": element["qualname"], "file": file, "line": element.get("first_line", element["line"])})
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
    return names + [text for step in plan["chain"][1:] if step["name"] == "haveDecorator" for text in step["args"] if dotted(text)]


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


def resolutions(python: str, fixture: pathlib.Path, roots: list, environment: dict, facts: dict, named: list):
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
        for file, read in facts.items():
            own, package = module_name(pathlib.Path(file), at_roots)
            names |= {own} if own else set()
            # What Python itself puts under a module of its own is in no folder: asked of Python, below.
            names |= {f"{row['module']}.{row['name']}" for row in read["imports"] if row["name"] and row["name"] != "*" and not row["level"]
                      and row["module"].partition(".")[0] in environment["stdlib_module_names"]}
            for reference in decorators(read):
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
        return Reading(found, finds)

    # Each order asks Python on its own, and four roots come in 24.
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        readings = list(pool.map(read_in, orders_of([str(root) for root in at_roots])))
    dotted_names = sorted({name for name in readings[0].finds if "." in name and name.partition(".")[0] in environment["stdlib_module_names"]})
    taken = sorted({row["module"] + ".*" for read in facts.values() for row in read["imports"] if row["name"] == "*" and not row["level"]
                    and row["module"].partition(".")[0] in environment["stdlib_module_names"]})
    stdlib = json.loads(interpreter(python, STDLIB, json.dumps(dotted_names + taken)))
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
        return {"raised" if mine else "other": type(error).__name__}
    except BaseException as error:
        return {"other": type(error).__name__}
    if name is None:
        return {"bound": {module: file_of(sys.modules[module])}}
    # A `*` import takes each module its package's scope holds by then: one loaded before it, by another
    # import, is that import's.
    there_as = sys.modules.get(f"{module}.{name}")
    if name != "*" and there_as is not None and inside[asname or name] is there_as:
        return {"bound": {f"{module}.{name}": file_of(there_as)}}
    bound = [inside[asname or name]] if name != "*" else [
        v for k, v in inside.items() if not k.startswith("__") and getattr(v, "__name__", None) not in there]
    return {"bound": {m.__name__: file_of(m) for m in bound if type(m) is types.ModuleType}}


print("\n" + repr([run(*job) for job in asked["jobs"]]))
"""


def ran_as_found(python: str, fixture: pathlib.Path, roots: list, resolved, facts: dict) -> collections.Counter:
    """Runs every import of the fixture under each order of the roots that loads its file, and stops the
    recording where what Python did is not what this evaluator reads the import as: one that raised is one
    it cannot place, and the module one bound is among what it names. How many `bound` a module or `raised`,
    and how many were `skipped`: what they import raised as it ran, or their own package did."""
    readings, environment, _, _ = resolved
    at_roots = [pathlib.Path(os.path.normpath(fixture / root)) for root in roots]
    # The evaluator's reading of what is the project's does not turn on a walk here: each file of a root is, and
    # a project whose root is a link is read from it.
    base = next((fixture / root.split("/")[0] for root in roots if (fixture / root.split("/")[0]).is_symlink()), fixture)
    project = Project(fixture, base, {}, [], [], {"ignored": [], "others": []}, at_roots, resolved)
    counted, wrong = collections.Counter(), []

    def run(order_reading: tuple) -> tuple:
        order, reading = order_reading
        jobs, rows = [], []
        for file, read in facts.items():
            own, package = module_name(pathlib.Path(file), at_roots)
            if own is None or reading not in project.orders(file, own):
                continue
            for row in read["imports"]:
                if row["module"] == "__future__" and not row["level"]:
                    continue
                written = f"from {'.' * row['level']}{row['module'] or ''} import {row['name']}" if row["kind"] == "from" else f"import {row['module']}"
                answer = reading.rows[file][row["line"], row["level"], row["module"], row["name"]]
                if answer["module"] is None or answer["module"].partition(".")[0] == "__main__":
                    continue
                jobs.append((own, package, written + (f" as {row['asname']}" if row["asname"] else ""), answer["module"], row["name"], row["asname"]))
                rows.append((file, row, answer))
        search = [*map(str, order), *environment["sys_path"]]
        out = interpreter(python, RAN, repr({"search": search, "jobs": jobs}))
        return order, reading, rows, jobs, ast.literal_eval(out.strip().splitlines()[-1])

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        runs = list(pool.map(run, zip(orders_of(at_roots), readings)))
    for order, reading, rows, jobs, every_ran in runs:
        for (file, row, answer), (own, _, written, *_), ran in zip(rows, jobs, every_ran, strict=True):
            if "parent" in ran or "other" in ran:
                counted["skipped"] += 1
                continue
            counted["raised" if "raised" in ran else "bound"] += 1
            named = project.things(row, reading, file)
            things = [named["module"], *named["others"]]
            # Not known, and said so: what is no module, and what a package that sets its own path may hold.
            open_ = any("places" not in thing or thing["replaced"] for thing in things)
            # What an installed package does with its own path is not read, which is a limit the plan states.
            over = [".".join(answer["module"].split(".")[:n]) for n in range(1, answer["module"].count(".") + 2)]
            over = [reading.find(name) for name in over if name in reading.finds]
            # Nor is what any package does to it without naming it, which is another.
            over = [each for each in over if each["found"] == "file" and each["package"]]
            if any(project.place(each["path"], False)["owner"] != "project" and project.path_use(each, reading.finds) != own_path.READS
                   or project.may_move_unseen(each, reading.finds) for each in over):
                counted["skipped"] += 1
                continue
            at = f"{pathlib.Path(file).relative_to(fixture)}:{row['line']} `{written}`, the roots {[str(r.relative_to(fixture)) for r in order]}"
            if "raised" in ran:
                # What is not the project's is not read for what it binds.
                holds_none = answer["found"] in ("builtin", "frozen", "stdlib") or (
                    # `*` of a plain module names the module alone: what raises is a name its `__all__` lists and it lacks.
                    answer["found"] == "file" and not answer["package"] and row["name"] is not None
                    # And a name bound by a statement that may not run is read as bound, which is a limit the plan states.
                    and (row["name"] == "*" or project.bound(answer, row["name"], reading, (None, row["line"])) == UNKNOWN
                         or project.source_of(answer) is not None and not always_binds(project.source_path(answer), row["name"], answer["module"].rpartition(".")[0])
                         and project.bound(answer, row["name"], reading, (None, row["line"])) == YES))
                # A module that takes itself from its package, which has not bound it yet, imports no other.
                itself = row["name"] == "*" and any(own in thing.get("names", ()) for thing in named["others"])
                if not open_ and not holds_none and not itself:
                    wrong.append(f"{at}: Python raises {ran['raised']}, and it is read as {things}")
                continue
            if named["module"].get("empty"):
                continue
            if "unplaced" in named["module"]:
                # A package that sets its own path is declined by that name, whatever Python finds there.
                if "sets, or may set, its own `__path__`" in named["module"]["why"]:
                    continue
                wrong.append(f"{at}: Python runs it, and it is read as {named['module']}")
                continue
            # The module itself is what `import m` binds; a submodule is what a `from` import of one does.
            may = [each for thing in things for each in thing.get("may", [])]
            files = {place["file"] for thing in [*things, *may] for place in thing.get("places", [])}
            under = {name: path for name, path in ran["bound"].items() if row["name"] is None or name.startswith(answer["module"] + ".")}
            # Where a package sets its own path another file may be found first, and the reading says so.
            for name, path in () if any(thing.get("replaced") or thing.get("spans") for thing in things) else under.items():
                known = {n for thing in [*things, *may] for n in thing.get("names", [])} | {thing["perhaps"] for thing in things if "perhaps" in thing}
                fixture_file = path and pathlib.Path(path).is_relative_to(fixture)
                if (fixture_file and os.path.realpath(path) not in files) or name not in known and answer["found"] != "stdlib":
                    wrong.append(f"{at}: Python binds {name} (`{path}`), and it is read as {things}")
            if named["alone"] and not under and not open_:
                wrong.append(f"{at}: Python binds no submodule, and it is read as one alone: {things}")
    if wrong:
        raise SystemExit(f"{len(wrong)} imports Python runs otherwise than the evaluator reads them:\n" + "\n".join(wrong))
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
    rules = json.loads((folder / "rules.json").read_text(encoding="utf-8"))["rules"]
    twice = sorted({case["name"] for case in rules if sum(other["name"] == case["name"] for other in rules) > 1})
    if twice:
        sys.exit(f"{', '.join(twice)}: two rules of one name, and an answer is kept by its name")
    # A project whose root is a link is read by the link's own path, as the engine is asked to read it.
    linked = {fixture / root for case in rules for root in [case["plan"]["chain"][0]["args"][0]["chain"][0]["args"][0].get("root", ".")]
              if (fixture / root).is_symlink()}
    every = sorted([*python_paths(fixture), *(path for root in linked for path in python_paths(root))])
    answers, full = {}, {}
    oracle, driver = load("facts").ORACLE, load("wide").DRIVER
    for python in pythons:
        environment = json.loads(interpreter(python, ENVIRONMENT))
        minor = ".".join(map(str, environment["version_info"][:2]))
        full[minor] = ".".join(map(str, environment["version_info"]))
        reads = json.loads(interpreter(python, READER, json.dumps(every)))
        facts = facts_of(python, oracle, driver, [path for path in every if reads[path] == "facts"])
        judged, asked, ran = {}, {}, collections.Counter()
        for case in rules:
            rule, not_judged = read_rule(case["plan"])
            if rule is not None:
                rule["select"] = case.get("select", False)
            if rule is None:
                judged[case["name"]] = not_judged
                continue
            roots, at = case.get("roots", ["."]), {**environment, **case.get("environment", {})}
            resolved = None
            if targets_of(rule) or any(name == "haveDecorator" for name, _ in rule["steps"]):
                key = json.dumps([roots, at["sys_path"]])
                if key not in asked:
                    named = sorted({text for c in rules for text in named_modules(c["plan"])})
                    asked[key] = resolutions(python, fixture, roots, at, facts, named)
                    ran += ran_as_found(python, fixture, roots, asked[key], facts)
                readings, environment_, stdlib, read = asked[key]
                resolved = readings, {**at, "sys_path": environment_["sys_path"]}, stdlib, read
            judged[case["name"]] = judge(rule, fixture, roots, reads, facts, resolved)
        answers[minor] = {"environment": environment, "rules": judged}
        print(f"{folder.name} · {minor}: run by Python as the evaluator reads them, {ran['bound']} imports bound a module, "
              f"{ran['raised']} raised, {ran['skipped']} skipped")
        if ran and not ran["bound"]:
            sys.exit(f"{folder.name} · {minor}: no import bound a module, so Python said nothing of what the evaluator reads")
    doc = {
        "schema": "eess-py-rules/1",
        "oracle": "CPython's `ast.parse` of each file's bytes, by each interpreter, for whether each file reads (decision 3's declines on top), and `facts.py`'s oracle for its facts; the rules judged in Python by `record/py/rules.py` (spike 0695)",
        "recorder": "native/conformance/record/py/rules.py",
        "pythons": full,
        "inputs": {"rules.json": sha256((folder / "rules.json").read_bytes()), "fixture": tree_digest(fixture)},
        "rules": [case["name"] for case in rules],
        "answers": answers,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
