"""Records which module each import of the resolution fixture names, as importlib's finders find it
without running anything (plan 0686, tasks 24 to 26; ADR-026 clauses 3 and 4): the built-in and
frozen importers, then `PathFinder._get_spec` over the roots and the fixture's `sys.path`, a
submodule in its parent's locations. Each interpreter's environment (its built-in, frozen and
standard-library names, its extension suffixes) is recorded beside its answers, so the cases replay
with no interpreter.

    python3 -I resolve.py <case set> <python> [<python> ...]

`<case set>` holds `fixture/tree` (`root_a`, `root_b`: the roots; `site`: the only `sys.path`
entry) and `fixture/files.json` (the files whose imports are resolved). The answers are written to
its `cases.json`, keyed by each interpreter's `major.minor`, paths relative to the tree. What is
CPython's answer and what eess-py's classification is in `native/conformance/SCHEMA.md`
(`eess-py-resolve/1`). Never edited, never written from native.
"""

import ast
import json
import os
import pathlib
import subprocess
import sys
import tempfile

# Runs in the interpreter being recorded, reading `{"roots", "sys_path", "files", "cwd",
# "relative_to"}` on standard input: the roots and the `sys.path` searched after them, the files
# (read from `cwd`), and the folder each path is written relative to (`null`: absolute). One line of
# JSON. The fixture's recorder and the wide comparison's (`wide_resolve.py`) are its two callers.
ORACLE = r"""
import ast, _imp, importlib.machinery as machinery, importlib.util, json, os, pathlib, sys

asked = json.load(sys.stdin)
roots = [pathlib.Path(r) for r in asked["roots"]]
search = [str(p) for p in roots] + asked["sys_path"]
# The order the caller gave, by which an entry is named whatever order it is searched in.
GIVEN = list(search)
cwd = pathlib.Path(asked["cwd"])
base = asked["relative_to"]


def place(path):
    # As CPython gives it: a symlink's name, not where it points.
    path = os.path.abspath(path)
    return pathlib.Path(path).relative_to(base).as_posix() if base else path


def path_spec(name, path):
    # `PathFinder._get_spec`, as the plan's oracle: what `find_spec` answers, without the
    # `_NamespacePath` that reads the parent from `sys.modules` (a namespace subpackage of a package
    # not imported). A spec with no loader and no portions is no module.
    spec = machinery.PathFinder._get_spec(name, path)
    if spec is None or spec.loader is None and not spec.submodule_search_locations:
        return None
    return spec


def is_file(spec):
    return spec is not None and spec.loader is not None and not isinstance(spec.loader, machinery.NamespaceLoader)


def entry_of(top):
    # The search entry a top-level module's file is found through: the first whose own finder finds
    # a file of it, as `PathFinder` walks them (a namespace portion before it does not stop it).
    for entry in search:
        if is_file(path_spec(top, [entry])):
            index = GIVEN.index(entry)
            return ("root", index) if index < len(roots) else ("path", index - len(roots))
    return None


def in_roots(top):
    # Whether a root holds a top-level module: its file found through a root, or a portion of its
    # namespace package in one.
    spec = find(top)
    if spec is None or spec.origin in ("built-in", "frozen"):
        return False
    if is_file(spec):
        return entry_of(top)[0] == "root"
    return any(pathlib.Path(os.path.abspath(p)).is_relative_to(root) for p in spec.submodule_search_locations or [] for root in roots)


def owner(path):
    # Whose a found file or folder is, by where it lies and never by its module's name: the longest
    # root or `sys.path` entry that holds the file itself, links followed, else the one that holds it as
    # it is found. A root's is the project's, where both are as long too.
    for at, entries in ((os.path.realpath(path), [os.path.realpath(e) for e in GIVEN]), (os.path.abspath(path), [os.path.abspath(e) for e in GIVEN])):
        held = [(len(pathlib.Path(e).parts), -i) for i, e in enumerate(entries) if pathlib.Path(at).is_relative_to(e)]
        if held:
            index = -max(held)[1]
            if index < len(roots):
                return "project"
            inside = pathlib.Path(at).relative_to(entries[index]).parts
            return "stdlib" if inside and inside[0].split(".")[0] in sys.stdlib_module_names else "third-party"
    return None


def origin_of(found):
    # eess-py's classification of where a module comes from: for a namespace package, its folders'
    # where they are all one's.
    kind = found["found"]
    if kind == "not-found":
        return None
    if kind in ("builtin", "frozen", "stdlib"):
        return "stdlib"
    owners = {owner(p) for p in found["at"]}
    return owners.pop() if len(owners) == 1 else None


FOUND = {}


def find(name):
    # importlib's finders, in `sys.meta_path`'s order, running nothing.
    if name not in FOUND:
        FOUND[name] = finding(name)
    return FOUND[name]


def finding(name):
    if "." not in name:
        spec = machinery.BuiltinImporter.find_spec(name)
        if spec is not None:
            return spec
    spec = machinery.FrozenImporter.find_spec(name)
    if spec is not None:
        return spec
    parent, _, _ = name.rpartition(".")
    if parent:
        parent_spec = find(parent)
        if parent_spec is None or parent_spec.submodule_search_locations is None:
            return None
        return path_spec(name, list(parent_spec.submodule_search_locations))
    return path_spec(name, search)


def answer(name, top_level):
    spec = find(name)
    top = name.split(".")[0]
    if spec is None:
        # eess-py's classification (decision 1): the standard library's by its top-level name, but
        # never a module whose top-level package a root holds.
        stdlib = top in sys.stdlib_module_names and not in_roots(top)
        found = {"found": "stdlib" if stdlib else "not-found"}
    elif spec.origin == "built-in":
        found = {"found": "builtin"}
    elif spec.origin == "frozen":
        found = {"found": "frozen"}
    # `PathFinder` gives a namespace package no loader and no origin, only its portions.
    elif not is_file(spec):
        at = list(spec.submodule_search_locations)
        found = {"found": "namespace", "portions": [place(p) for p in at], "at": at}
    else:
        found = {"found": "file", "path": place(spec.origin), "package": spec.submodule_search_locations is not None, "at": [spec.origin]}
        if top_level:
            found["entry"], found["index"] = entry_of(name)
    origin = origin_of(found)
    found.pop("at", None)
    return {**found, "origin": origin}


def module_of(file):
    # The file's module name, by the longest root that holds it (eess-py's reading, as pytest's):
    # none where no root holds it or a part of its path is not a name.
    path = pathlib.Path(os.path.abspath(cwd / file))
    held = [r for r in roots if path.is_relative_to(r)]
    if not held:
        return None, False
    root = max(held, key=lambda r: len(r.parts))
    parts = list(path.relative_to(root).with_suffix("").parts)
    package = parts[-1] == "__init__"
    if package:
        parts.pop()
    if not parts or not all(part.isidentifier() for part in parts):
        return None, False
    return ".".join(parts), package


def loads(file):
    # Whether the module the file is, found under this order of the roots, is that file.
    own, _ = module_of(file)
    spec = find(own) if own else None
    return spec is not None and is_file(spec) and os.path.abspath(spec.origin) == os.path.abspath(cwd / file)


def resolve(file, level, module, name):
    # A relative import means the package of the module that runs it, so it is asked of the order of the
    # roots that loads this file: the order given, or the file's own root before the others.
    if level and not loads(file):
        held = [str(r) for r in roots if pathlib.Path(os.path.abspath(cwd / file)).is_relative_to(r)]
        given, known = list(search), dict(FOUND)
        FOUND.clear()
        if held:
            own_root = max(held, key=len)
            search[:] = [own_root, *(entry for entry in given if entry != own_root)]
        try:
            if loads(file):
                return resolved(file, level, module, name)
        finally:
            search[:] = given
            FOUND.clear()
            FOUND.update(known)
    return resolved(file, level, module, name)


def resolved(file, level, module, name):
    if level:
        own, package = module_of(file)
        base_name = None if own is None else own if package else own.rpartition(".")[0]
        try:
            absolute = importlib.util.resolve_name("." * level + (module or ""), base_name)
        except (ImportError, ValueError):
            return {"module": None, "found": "not-found", "origin": None, "submodule": None}
    else:
        absolute = module
    out = {"module": absolute, **answer(absolute, "." not in absolute), "submodule": None}
    if name is not None and name != "*":
        spec = find(absolute)
        if spec is not None and spec.submodule_search_locations is not None:
            full = f"{absolute}.{name}"
            sub = machinery.FrozenImporter.find_spec(full) or path_spec(full, list(spec.submodule_search_locations))
            if sub is not None:
                out["submodule"] = {"module": full, **answer(full, False), "submodule": None}
    return out


answers = {}
for file in asked["files"]:
    try:
        tree = ast.parse((cwd / file).read_bytes())
    except (SyntaxError, ValueError) as error:
        answers[file] = {"error": type(error).__name__}
        continue
    rows = []
    for stmt in ast.walk(tree):
        if isinstance(stmt, ast.Import):
            for alias in stmt.names:
                rows.append((alias.lineno, 0, alias.name, None))
        elif isinstance(stmt, ast.ImportFrom):
            for alias in stmt.names:
                rows.append((alias.lineno, stmt.level, stmt.module, alias.name))
    rows.sort(key=lambda row: row[0])
    answers[file] = [
        {"line": line, "level": level, "import": module, "name": name, **resolve(file, level, module, name)}
        for line, level, module, name in rows
    ]
environment = {
    "builtin_module_names": sorted(sys.builtin_module_names),
    "frozen_module_names": sorted(_imp._frozen_module_names()),
    "frozen_package_names": sorted(n for n in _imp._frozen_module_names() if _imp.is_frozen_package(n)),
    "stdlib_module_names": sorted(sys.stdlib_module_names),
    "extension_suffixes": machinery.EXTENSION_SUFFIXES,
}
print(json.dumps({"environment": environment, "imports": answers}))
"""


# Runs in the interpreter being recorded, one process for each import, reading `{"roots",
# "sys_path", "module", "name", "relative_to", "prelude"}` (a Python literal) on standard input,
# `sys.path` the roots and `sys_path`: what `importlib.util.find_spec` answers, which imports the
# module's parents (the executing oracle; a parent that raises answers `error`), after `prelude`, the
# code a project's own run executes before it imports (Django's `setup()`; none for the fixture). The answer is the last line, a
# Python literal: no `json` here, as the fixture's path holds a `json` package and `json` imported
# would be the answer for `import json`; a parent may print as it is imported.
EXECUTING = r"""
import ast, importlib.machinery as machinery, importlib.util, os, pathlib, sys

asked = ast.literal_eval(sys.stdin.read())
roots = [pathlib.Path(r) for r in asked["roots"]]
sys.path[:] = [str(r) for r in roots] + asked["sys_path"]
base = asked["relative_to"]
absolute, name = asked["module"], asked["name"]
if asked.get("prelude"):
    try:
        exec(asked["prelude"], {"MODULE": absolute, "ROOTS": [str(r) for r in roots]})
    except BaseException as error:
        sys.stdout.write("\n" + repr({"module": absolute, "found": "error", "error": "prelude: " + type(error).__name__,
                                      "message": (str(error).splitlines() or [""])[0][:200], "submodule": None}) + "\n")
        sys.exit(0)


def place(path):
    path = os.path.abspath(path)
    return pathlib.Path(path).relative_to(base).as_posix() if base else path


def spec_of(full):
    # `find_spec`, a `ModuleNotFoundError` for the module or a parent of it (a parent that is no
    # package) read as "not found"; one for another module, which a parent imports, is the parent
    # raising.
    try:
        return importlib.util.find_spec(full), None
    except ModuleNotFoundError as error:
        if error.name is not None and (full == error.name or full.startswith(error.name + ".")):
            return None, None
        return None, error
    except BaseException as error:
        return None, error


def answer(full):
    spec, error = spec_of(full)
    if error is not None:
        # The error's class, and its message's first line, which names what raised.
        message = (str(error).splitlines() or [""])[0][:200]
        return {"found": "error", "error": type(error).__name__, "message": message}
    if spec is None:
        # The standard library by its name, but never under a top-level package a root holds.
        top = full.split(".")[0]
        top_spec, _ = spec_of(top)
        rooted = top_spec is not None and top_spec.origin not in (None, "built-in", "frozen") and any(
            pathlib.Path(os.path.abspath(top_spec.origin)).is_relative_to(root) for root in roots)
        return {"found": "stdlib" if top in sys.stdlib_module_names and not rooted else "not-found"}
    if spec.origin == "built-in":
        return {"found": "builtin"}
    if spec.origin == "frozen":
        return {"found": "frozen"}
    if spec.origin is None or isinstance(spec.loader, machinery.NamespaceLoader):
        return {"found": "namespace", "portions": [place(p) for p in spec.submodule_search_locations]}
    origin = os.path.abspath(spec.origin)
    if base and not pathlib.Path(origin).is_relative_to(base):
        # The interpreter's own file: the standard library, which the fixture's path does not hold.
        return {"found": "stdlib"}
    return {"found": "file", "path": place(origin), "package": spec.submodule_search_locations is not None}


out = {"module": absolute, **answer(absolute), "submodule": None}
parent, _ = spec_of(absolute)
if name is not None and name != "*" and parent is not None and parent.submodule_search_locations is not None:
    sub = answer(f"{absolute}.{name}")
    # A submodule whose package raises when imported is that error, not "no submodule".
    if sub["found"] in ("file", "namespace", "frozen", "error"):
        out["submodule"] = {"module": f"{absolute}.{name}", **sub, "submodule": None}
sys.stdout.write("\n" + repr(out) + "\n")
"""


# The executing oracle's environment: these of the operator's, and nothing else, as a parent
# imported reads its environment (a settings module, an API key) and `-I` drops only `PYTHON*`.
CLEAN = {name: os.environ[name] for name in ("PATH", "HOME", "LANG", "LC_ALL", "TMPDIR") if name in os.environ}


def ask(python: str, roots: list[str], sys_path: list[str], files: list[str], cwd: str, relative_to) -> dict:
    """The non-executing oracle's answer for `files`, in `python`, from a folder no import reads."""
    asked = json.dumps({"roots": roots, "sys_path": sys_path, "files": files, "cwd": cwd, "relative_to": relative_to})
    out = subprocess.run([python, "-I", "-B", "-c", ORACLE], input=asked, check=True, capture_output=True,
                         text=True, cwd=tempfile.gettempdir()).stdout
    return json.loads(out)


def ask_executing(python: str, roots: list[str], sys_path: list[str], module: str, name, relative_to,
                  timeout: float | None = None, environ: dict | None = None, prelude: str | None = None) -> dict:
    """The executing oracle's answer for one import, in a process of its own (`-B`: no bytecode
    written beside the files it imports), with `environ` added to its environment variables (a
    project's settings, which its parents read as they are imported)."""
    asked = repr({"roots": roots, "sys_path": sys_path, "module": module, "name": name, "relative_to": relative_to,
                  "prelude": prelude})
    try:
        result = subprocess.run([python, "-I", "-B", "-c", EXECUTING], input=asked, capture_output=True,
                                text=True, cwd=tempfile.gettempdir(), timeout=timeout,
                                env={**CLEAN, **(environ or {})})
    except subprocess.TimeoutExpired:
        return {"module": module, "found": "error", "error": "timeout", "submodule": None}
    lines = result.stdout.strip().splitlines()
    if result.returncode != 0 or not lines:
        return {"module": module, "found": "error", "error": f"exit {result.returncode}", "submodule": None}
    return ast.literal_eval(lines[-1])


def fixture(tree: pathlib.Path) -> tuple[list[str], list[str]]:
    """The fixture's roots and its `sys.path`, whose last entry is inside a root."""
    return [str(tree / "root_a"), str(tree / "root_b")], [str(tree / "site"), str(tree / "site2"), str(tree / "root_a" / "vendored")]


def executing(python: str, tree: pathlib.Path, file: str, row: dict) -> dict:
    if row["module"] is None:
        return {"module": None, "found": "not-found", "submodule": None}
    roots, sys_path = fixture(tree)
    if row["level"]:
        # A relative import runs where its own file was loaded: with its root before the others.
        roots.sort(key=lambda root: not (tree / file).is_relative_to(root))
    return ask_executing(python, roots, sys_path, row["module"], row["name"], str(tree))


def version(python: str) -> tuple[str, str]:
    out = subprocess.run([python, "-I", "-c", "import platform; print(platform.python_version())"],
                         check=True, capture_output=True, text=True).stdout.strip()
    return ".".join(out.split(".")[:2]), out


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: resolve.py <case set> <python> [<python> ...]")
    files = json.loads((folder / "fixture" / "files.json").read_text(encoding="utf-8"))
    answers, full = {}, {}
    for python in pythons:
        minor, full[minor] = version(python)
        tree = (folder / "fixture" / "tree").resolve()
        roots, sys_path = fixture(tree)
        answers[minor] = ask(python, roots, sys_path, files, str(tree), str(tree))
        for file, rows in answers[minor]["imports"].items():
            for row in rows:
                row["executing"] = executing(python, tree, file, row)
    doc = {
        "schema": "eess-py-resolve/1",
        "oracle": "importlib's BuiltinImporter, FrozenImporter and PathFinder._get_spec, running nothing; and importlib.util.find_spec (`executing`), each import in its own process",
        "recorder": "native/conformance/record/py/resolve.py",
        "pythons": full,
        "files": files,
        "answers": answers,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
