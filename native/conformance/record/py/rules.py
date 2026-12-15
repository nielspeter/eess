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
import hashlib
import importlib.util
import json
import keyword
import os
import pathlib
import re
import subprocess
import sys
import tempfile

# `facts.py` and `wide.py` are loaded from here, for CPython's facts: no bytecode written beside them.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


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
import ast, io, json, sys, tokenize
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
        cookie = b"coding" in b"\n".join(data.splitlines()[:2])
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
OPTIONS = {"haveTypeHints": ["ignoreStarArgs", "ignoreInitReturn", "refuseAny", "publicOnly"]}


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
    """What the function lacks; `None` where the condition does not judge it."""
    if "publicOnly" in options and not is_public(function["qualname"]):
        return None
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


class Project:
    """What the imports of a project name, by importlib's answers and the files the walk kept."""

    def __init__(self, root: pathlib.Path, at: str, files: list, roots: list, found: dict, finds: dict, environment: dict):
        self.root, self.real, self.at = root, root.resolve(), at
        self.roots, self.found, self.finds, self.environment = roots, found, finds, environment
        self.kept = set(files)
        self.folders = {"/".join(path.split("/")[:n]) for path in files for n in range(1, path.count("/") + 1)}

    def from_cwd(self, path: str) -> str:
        return path if self.at in (".", "") else f"{self.at.rstrip('/')}/{path}"

    def in_project(self, path: str, origin):
        """The project's files a found path is, from the root, and whether it lies behind a link to what the
        walk did not read."""
        written = pathlib.Path(path)
        real = written.resolve()
        rel = written.relative_to(self.root).as_posix() if written.is_relative_to(self.root) else None
        real_rel = real.relative_to(self.real).as_posix() if real.is_relative_to(self.real) else None
        read = [at for at in dict.fromkeys((rel, real_rel)) if at in self.kept or at in self.folders]
        if read or rel is None or origin != "project":
            return read, None
        return ([rel], None) if rel == real_rel else ([], rel)

    def every_name(self, path: str, folder: bool) -> set:
        """The names the project's roots give a found file, as the import reaches it and as the file it is."""
        written = pathlib.Path(path)
        real = written.resolve()
        real = self.root / real.relative_to(self.real) if real.is_relative_to(self.real) else real
        files = [at / "__init__.py" if folder else at for at in (written, real)]
        return {name for file in files for root in self.roots for name in [module_name(file, [root])[0]] if name}

    def why_declined(self, module: str):
        """Why a module importlib's finders do not find is not known to be missing (ADR-026 clause 3)."""
        if module.partition(".")[0] == "__main__":
            return "`__main__` is whichever script runs; import the module by its name, not as `__main__`"
        parent = module.rpartition(".")[0]
        while parent:
            package = self.finds.get(parent)
            if package and package["found"] == "file":
                if package["package"] and "__path__" in pathlib.Path(package["path"]).read_text(encoding="utf-8"):
                    return (f"no folder holds `{module}`, and the package `{parent}` sets its own `__path__`; make the package a "
                            "namespace package (no `__init__.py`), or import its submodules by their full names")
                break
            parent = parent.rpartition(".")[0]
        finders, lines = self.environment["meta_path_finders"], self.environment["pth_import_lines"]
        if finders:
            return (f"no folder holds `{module}`, and the environment's own import finder (`{', '.join(finders)}`) may; install the "
                    "project as a plain package, or add the folder the finder serves as a root")
        if lines:
            return (f"no folder holds `{module}`, and what a `.pth` line runs (`{'; '.join(lines)}`) may; leave the `.pth` import "
                    "line out of the environment eess-py reads, or add the folder it serves as a root")
        return None

    def thing(self, answer: dict, submodule=None) -> dict:
        """A module an import names, or the names one that is not placed would have and why it is not."""
        module = answer["module"]
        if module is None:
            return {"unplaced": [], "why": "it goes past the top-level package, or its file is no module of a root; write the module's full name"}
        declined = self.why_declined(module) if answer["found"] == "not-found" or module == "__main__" else None
        if declined or answer["found"] == "not-found":
            return {"unplaced": [module] + ([f"{module}.{submodule}"] if submodule else []),
                    "why": declined or (f"no root and no folder of the environment's path holds `{module}`; correct the name, "
                                        "install it where the rules run, or give the root that holds it")}
        paths, names, behind = [], {module}, None
        for path in [answer["path"]] if answer["found"] == "file" else answer.get("portions", []):
            at, hidden = self.in_project(path, answer["origin"])
            paths += at
            behind = behind or hidden
            names |= self.every_name(path, answer["found"] == "namespace")
        return {"module": module, "names": names, "origin": answer["origin"], "paths": paths, "behind": behind}

    def asked(self, texts: list) -> set:
        """The names the modules of a `modulesNamed` have."""
        out = set(texts)
        for name in texts:
            answer = self.finds[name]
            if answer["found"] in ("file", "namespace"):
                out |= self.thing(answer)["names"]
        return out

    def holds(self, kind: str, texts: list, thing: dict, only: bool, optional: bool) -> str:
        """Whether a target names a thing, or that this is not known."""
        def under(name):
            return any(name == asked or name.startswith(asked + ".") for asked in self.asked(texts))

        if "perhaps" in thing:
            # `x` of `from m import x`, a submodule no folder holds or an attribute of `m`.
            if kind == "modulesNamed":
                return NO if not under(thing["perhaps"]) else YES if only else UNKNOWN
            if kind == "files":
                return UNKNOWN if thing["origin"] == "project" else NO
            return YES if thing["origin"] == {"stdlib": "stdlib", "thirdParty": "third-party"}[kind] else NO
        if "unplaced" in thing:
            if kind == "modulesNamed":
                names = thing["unplaced"]
                if names and under(names[0]):
                    return YES
                return NO if optional and names and not any(map(under, names)) else UNKNOWN
            return NO if kind == "stdlib" and optional else UNKNOWN
        if kind in ("stdlib", "thirdParty"):
            # What the walk read is the project's, whichever path the interpreter found it by.
            return YES if thing["origin"] == {"stdlib": "stdlib", "thirdParty": "third-party"}[kind] and not thing["paths"] else NO
        if kind == "modulesNamed":
            if any(map(under, thing["names"])):
                return YES
        else:
            matched = [any(matches(glob, path) for glob in texts) for path in thing["paths"]]
            if matched and (all(matched) and not thing["behind"] if only else any(matched)):
                return YES
        return UNKNOWN if thing["behind"] else NO

    def shown(self, thing: dict) -> str:
        if "unplaced" in thing:
            return f"`{thing['unplaced'][0]}`"
        if "perhaps" in thing:
            return f"`{thing['perhaps']}`"
        return f"`{thing['module']}`" + (f" (`{self.from_cwd(thing['paths'][0])}`)" if thing["paths"] else "")

    def import_condition(self, only: bool, targets: list, file: str, facts: dict, own, package):
        """Each import the condition finds wrong, and each it cannot judge: its line, what is said, and
        whether it is a cause."""
        answers = {(row["line"], row["level"], row["import"], row["name"]): row for row in self.found[file]}
        for row in facts["imports"]:
            if row["level"] == 0 and row["module"] == "__future__":
                continue
            answer = answers[(row["line"], row["level"], row["module"], row["name"])]
            name = row["name"] if row["name"] != "*" else None
            things = [self.thing(answer, name)]
            submodule = answer["submodule"]
            if submodule is None and name and answer["found"] == "file" and answer["package"] \
                    and "__path__" in pathlib.Path(answer["path"]).read_text(encoding="utf-8"):
                full = f"{answer['module']}.{name}"
                things.append({"perhaps": full, "origin": answer["origin"], "why": self.why_declined(full)})
            if submodule:
                things.append(self.thing(submodule))
            yield from self.said(only, targets, row, things)
        for read in facts["references"]:
            if read["qualified"] is None and read["declined"] is None:
                continue
            names, why, past = named_by(read, facts, own, package)
            if {"importlib.import_module", "__import__", "builtins.__import__"} & names or past:
                yield read["line"], (f"what `{read['name']}` imports is not known: it imports a module by name when it runs; "
                                     "write an import statement, or leave this module out of the rule"), True

    def said(self, only: bool, targets: list, row: dict, things: list):
        written = ("lazy " if row["lazy"] else "") + (
            f"from {'.' * row['level']}{row['module'] or ''} import {row['name']}" if row["kind"] == "from" else f"import {row['module']}")
        written += f" as {row['asname']}" if row["asname"] else ""
        optional, open_ = row["try_import_error"], None
        for thing in things if only else reversed(things):
            answers = [self.holds(kind, texts, thing, only, optional) for kind, texts in targets]
            if only:
                broken = "unplaced" in thing and not optional
                if YES in answers and not broken:
                    continue
                if not broken and UNKNOWN not in answers:
                    allowed = " or ".join(target_said(*target) for target in targets)
                    yield row["line"], f"`{written}` imports {self.shown(thing)}, which is none of what the rule allows: {allowed}", False
                    return
            elif YES in answers:
                forbidden = target_said(*targets[answers.index(YES)])
                yield row["line"], f"`{written}` imports {self.shown(thing)}, which the rule forbids: {forbidden}", False
                return
            elif UNKNOWN not in answers:
                continue
            open_ = open_ or thing
        if open_:
            why = open_.get("why") or (f"`{open_['module']}` is `{self.from_cwd(open_['behind'])}`, reached through a link to what "
                                       "the walk does not read; set project(root=…) to a folder that holds both")
            yield row["line"], f"what `{written}` imports is not known: {why}", True


def target_faults(rule, project: Project, cwd: pathlib.Path, root: pathlib.Path, files: list, left_out: list, seen: dict):
    """What is wrong with the rule's targets themselves: the findings' messages and what each says to do, and
    the causes' messages."""
    faults, causes = [], []
    missing = {name for step, args in rule["steps"] if step == "expectMissing" for name in args}
    for kind, texts in targets_of(rule):
        for text in texts:
            if kind == "files":
                if not any(matches(text, path) for path in files):
                    why = diagnose(text, root, rule["project"], files, left_out, seen)
                    faults.append((f"this rule's target files('{text}') names no file: {why}", "Correct the glob."))
                continue
            answer = project.finds[text]
            declined = project.why_declined(text) if answer["found"] == "not-found" or text == "__main__" else None
            if answer["found"] != "not-found" and not declined:
                if text in missing:
                    at = {"file": lambda: [answer["path"]], "namespace": lambda: answer["portions"]}.get(answer["found"], list)()
                    shown = [pathlib.Path(p).relative_to(cwd).as_posix() if pathlib.Path(p).is_relative_to(cwd) else p for p in at]
                    is_ = " and ".join(f"`{p}`" for p in shown) or "the standard library's"
                    faults.append((f"this rule's .expectMissing('{text}') has expired: `{text}` is {is_}. Remove the declaration.", "Remove the declaration."))
            elif text in missing:
                continue
            elif declined:
                causes.append(f"whether the target modulesNamed('{text}') names a module is not known: {declined}, "
                              f"or declare it with .expectMissing('{text}')")
            else:
                faults.append((f"this rule's target modulesNamed('{text}') names no module: no root and no folder of the "
                               f"environment's path holds `{text}`",
                               f"Correct the name; where no environment is meant to hold it, declare it with .expectMissing('{text}')."))
    return faults, causes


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


def named_by(read, facts, own, package):
    """What a name the module reads may name: the names, and why which of them is not known (none where it
    is known)."""
    written = ".".join(read["parts"])
    if read["qualified"] is not None:
        return {read["qualified"]}, None, False
    if read["declined"] is None:
        # Bound by the module itself: as written, or by the module's name.
        return {written, f"{own}.{written}"}, None, False
    if read["declined"] == "star-import":
        stars = [absolute_module(row, own, package) for row in facts["imports"] if row["name"] == "*"]
        return {written, *(f"{star}.{written}" for star in stars if star)}, f"a `*` import may bind `{written}`", False
    names, past = set(), False
    for row in (facts["imports"][at] for at in read["imports"]):
        module = absolute_module(row, own, package)
        if module is None:
            past = True
            continue
        if row["kind"] == "from":
            module += "." + row["name"]
        elif row["asname"] is None:
            module = module.partition(".")[0]
        names.add(".".join([module, *read["parts"][1:]]))
    if past:
        return names, f"`{written}` is imported past the top-level package", True
    if len(names) > 1:
        return names, f"`{written}` is imported as " + " and ".join(f"`{name}`" for name in sorted(names)), False
    return names, None, False


def have_decorator(function, facts, asked, own, package):
    """Whether one of the function's decorators is one of `asked`: true, false, or why it is not known."""
    def plain(name):
        return name.removeprefix("builtins.")

    asked, why_not = {plain(name) for name in asked}, None
    reads = {(read["line"], read["col"], tuple(read["parts"])): read for read in facts["references"]}
    for name, written in zip(function["decorator_names"], function["decorators"]):
        if name is None:
            why_not = why_not or f"`@{written}` is no name"
            continue
        names, why, past = named_by(reads[(name["line"], name["col"], tuple(name["parts"]))], facts, own, package)
        named = any(plain(candidate) in asked for candidate in names)
        if named and why is None:
            return True
        if why is not None and (named or past):
            why_not = why_not or why
    return why_not if why_not else False


def admitted(rule, element, facts, own, package):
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
            holds = have_decorator(element, facts, args, own, package)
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
        own, package = module_name(root / path, at_roots)
        for element in elements:
            holds = admitted(rule, element, read, own, package)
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
    imports, faults = None, []
    if files and targets_of(rule):
        imports = Project(root, project.get("root", "."), files, at_roots, *resolved)
        faults, open_ = target_faults(rule, imports, fixture, root, files, left_out, seen)
        causes += [{"file": "", "element": rule["id"] or sentence(rule), "line": 0, "message": message} for message in open_]
    said = sentence(rule)
    meant = {"because": rule["because"], "docs": rule["docs"]}
    if not asserts_nothing and conditions:
        judged = set()
        for name, args in conditions:
            for at, (path, read, element) in enumerate(selected):
                file = from_cwd(project, path)
                if name in CONDITIONS:
                    messages = CONDITIONS[name](element, read, given(name, args))
                    if messages is None:
                        continue
                    found = [(element["qualname"], element["first_line"], message, False) for message in messages]
                else:
                    own, package = module_name(root / path, at_roots)
                    targets = [(arg["chain"][0]["name"], arg["chain"][0]["args"]) for arg in args]
                    found = [(own or file, *answer) for answer in
                             imports.import_condition(name == "onlyImport", targets, str(root / path), read, own, package)]
                # What a condition judged is what was examined: an element each of them passes over is not.
                judged.add(at)
                for element_name, line, message, cause in found:
                    if cause:
                        causes.append({"file": file, "element": element_name, "line": line, "message": message})
                        continue
                    findings.append({"rule": said, "ruleId": rule["id"], "file": file, "element": element_name, "line": line,
                                     "message": message, **meant, "suggestion": rule["suggestion"] or FIXES[name]})
        examined = len(judged)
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
    """The modules a plan's `modulesNamed` and their parents name, for importlib to find."""
    names = [text for step in plan["chain"][1:] for arg in step["args"] if isinstance(arg, dict) for call in arg.get("chain", [])
             if call["name"] == "modulesNamed" for text in call["args"] if dotted(text)]
    return [".".join(name.split(".")[:n]) for name in names for n in range(1, name.count(".") + 2)]


def resolutions(python: str, fixture: pathlib.Path, roots: list, sys_path: list, files: list, named: list):
    """What importlib finds each import of `files` as, and each module of `named` and of an import's
    parents, as `resolve.py`'s oracle answers it."""
    at = [os.path.normpath(fixture / root) for root in roots]
    path = [os.path.normpath(fixture / entry) for entry in sys_path]
    ask = load("resolve").ask
    found = ask(python, at, path, files, str(fixture), None)["imports"]
    modules = {row["module"] for rows in found.values() for row in rows if row["module"]}
    modules |= {row["submodule"]["module"] for rows in found.values() for row in rows if row["submodule"]}
    every = sorted({*named, *(".".join(m.split(".")[:n]) for m in modules for n in range(1, m.count(".") + 2))})
    # Asked by an `import` statement of each, which a name with a keyword in it (`locale.is`) cannot be.
    every = [name for name in every if not any(keyword.iskeyword(part) for part in name.split("."))]
    with tempfile.TemporaryDirectory(prefix="eess-py-rules-") as tmp:
        probe = pathlib.Path(tmp).resolve() / "probe.py"
        probe.write_text("".join(f"import {name}\n" for name in every), encoding="utf-8")
        rows = ask(python, at, path, [str(probe)], str(fixture), None)["imports"][str(probe)]
    return found, {row["module"]: row for row in rows}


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
    every = sorted(python_paths(fixture))
    answers, full = {}, {}
    oracle, driver = load("facts").ORACLE, load("wide").DRIVER
    for python in pythons:
        environment = json.loads(interpreter(python, ENVIRONMENT))
        minor = ".".join(map(str, environment["version_info"][:2]))
        full[minor] = ".".join(map(str, environment["version_info"]))
        reads = json.loads(interpreter(python, READER, json.dumps(every)))
        facts = facts_of(python, oracle, driver, [path for path in every if reads[path] == "facts"])
        judged, asked = {}, {}
        for case in rules:
            rule, not_judged = read_rule(case["plan"])
            if rule is not None:
                rule["select"] = case.get("select", False)
            if rule is None:
                judged[case["name"]] = not_judged
                continue
            roots, at = case.get("roots", ["."]), {**environment, **case.get("environment", {})}
            resolved = None
            if targets_of(rule):
                key = json.dumps([roots, at["sys_path"]])
                if key not in asked:
                    named = sorted({text for c in rules for text in named_modules(c["plan"])})
                    asked[key] = resolutions(python, fixture, roots, at["sys_path"], list(facts), named)
                resolved = (*asked[key], at)
            judged[case["name"]] = judge(rule, fixture, roots, reads, facts, resolved)
        answers[minor] = {"environment": environment, "rules": judged}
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
