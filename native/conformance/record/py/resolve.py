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
import pathlib
import subprocess
import sys

# Runs in the interpreter being recorded, from the tree: one line of JSON.
ORACLE = r"""
import ast, _imp, importlib.machinery as machinery, importlib.util, json, os, pathlib, sys

tree = pathlib.Path(sys.argv[1]).resolve()
files = json.loads(sys.argv[2])
roots = [tree / "root_a", tree / "root_b"]
site = [tree / "site", tree / "site2"]
search = [str(p) for p in roots + site]


def rel(path):
    # As CPython gives it: a symlink's name, not where it points.
    return pathlib.Path(os.path.abspath(path)).relative_to(tree).as_posix()


def in_roots(spec):
    # Whether a root holds a top-level module's spec (eess-py's "the project's").
    if spec is None or spec.origin in ("built-in", "frozen"):
        return False
    places = list(spec.submodule_search_locations or []) if spec.origin is None or spec.loader is None else [spec.origin]
    return any(pathlib.Path(os.path.abspath(p)).is_relative_to(root) for p in places for root in roots)


def origin_of(name, found):
    # eess-py's classification of where a module comes from.
    if found in ("not-found",):
        return None
    if found in ("builtin", "frozen", "stdlib"):
        return "stdlib"
    top = name.split(".")[0]
    if in_roots(find(top)):
        return "project"
    return "stdlib" if top in sys.stdlib_module_names else "third-party"


def path_spec(name, path):
    # `PathFinder._get_spec`, as the plan's oracle: what `find_spec` answers, without the
    # `_NamespacePath` that reads the parent from `sys.modules` (a namespace subpackage of a package
    # not imported). A spec with no loader and no portions is no module.
    spec = machinery.PathFinder._get_spec(name, path)
    if spec is None or spec.loader is None and not spec.submodule_search_locations:
        return None
    return spec


def find(name):
    # importlib's finders, in `sys.meta_path`'s order, running nothing.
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
        stdlib = top in sys.stdlib_module_names and not in_roots(find(top))
        found = {"found": "stdlib" if stdlib else "not-found"}
    elif spec.origin == "built-in":
        found = {"found": "builtin"}
    elif spec.origin == "frozen":
        found = {"found": "frozen"}
    # `PathFinder` gives a namespace package no loader and no origin, only its portions.
    elif spec.loader is None or isinstance(spec.loader, machinery.NamespaceLoader):
        found = {"found": "namespace", "portions": [rel(p) for p in spec.submodule_search_locations]}
    else:
        found = {"found": "file", "path": rel(spec.origin), "package": spec.submodule_search_locations is not None}
        if top_level:
            # The search entry that holds it, in the search's order.
            origin = pathlib.Path(os.path.abspath(spec.origin))
            for index, entry in enumerate(search):
                if origin.is_relative_to(entry):
                    kind = "root" if index < len(roots) else "path"
                    found["entry"], found["index"] = kind, index if kind == "root" else index - len(roots)
                    break
    return {**found, "origin": origin_of(name, found["found"])}


def module_of(file):
    # The file's module name, by the longest root that holds it (eess-py's reading, as pytest's).
    path = (tree / file).resolve()
    root = max((r for r in roots if path.is_relative_to(r)), key=lambda r: len(r.parts))
    parts = list(path.relative_to(root).with_suffix("").parts)
    package = parts[-1] == "__init__"
    if package:
        parts.pop()
    return ".".join(parts), package


def resolve(file, level, module, name):
    if level:
        own, package = module_of(file)
        base = own if package else own.rpartition(".")[0]
        try:
            absolute = importlib.util.resolve_name("." * level + (module or ""), base)
        except ImportError:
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
for file in files:
    tree_source = (tree / file).read_bytes()
    rows = []
    for stmt in ast.walk(ast.parse(tree_source)):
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


# Runs in the interpreter being recorded, one process for each import, `sys.path` the roots and the
# fixture's: what `importlib.util.find_spec` answers, which imports the module's parent packages
# (the executing oracle; a parent that raises answers `error`). One line of JSON.
EXECUTING = r"""
# No `json` here: the fixture's path holds a `json` package, and `json` imported would be the
# answer for `import json`. The answer is a Python literal.
import ast, importlib.machinery as machinery, importlib.util, os, pathlib, sys

tree = pathlib.Path(sys.argv[1]).resolve()
sys.path[:] = [str(tree / "root_a"), str(tree / "root_b"), str(tree / "site"), str(tree / "site2")]
roots = [tree / "root_a", tree / "root_b"]
absolute, name = ast.literal_eval(sys.argv[2])


def spec_of(full):
    # `find_spec`, a `ModuleNotFoundError` (a parent that is no package) read as "not found".
    try:
        return importlib.util.find_spec(full), None
    except ModuleNotFoundError:
        return None, None
    except Exception as error:
        return None, type(error).__name__


def answer(full):
    spec, error = spec_of(full)
    if error is not None:
        return {"found": "error", "error": error}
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
        return {"found": "namespace", "portions": [pathlib.Path(os.path.abspath(p)).relative_to(tree).as_posix() for p in spec.submodule_search_locations]}
    origin = pathlib.Path(os.path.abspath(spec.origin))
    if not origin.is_relative_to(tree):
        # The interpreter's own file: the standard library, which the fixture's path does not hold.
        return {"found": "stdlib"}
    return {"found": "file", "path": origin.relative_to(tree).as_posix(), "package": spec.submodule_search_locations is not None}


out = {"module": absolute, **answer(absolute), "submodule": None}
parent, _ = spec_of(absolute)
if name is not None and name != "*" and parent is not None and parent.submodule_search_locations is not None:
    sub = answer(f"{absolute}.{name}")
    if sub["found"] in ("file", "namespace", "frozen"):
        out["submodule"] = {"module": f"{absolute}.{name}", **sub, "submodule": None}
print(repr(out))
"""


def executing(python: str, tree: pathlib.Path, row: dict) -> dict:
    if row["module"] is None:
        return {"module": None, "found": "not-found", "submodule": None}
    # `-B`: no bytecode written into the fixture.
    out = subprocess.run([python, "-I", "-B", "-c", EXECUTING, str(tree), repr([row["module"], row["name"]])],
                         check=True, capture_output=True, text=True, cwd=tree.parent).stdout
    return ast.literal_eval(out)


def version(python: str) -> tuple[str, str]:
    out = subprocess.run([python, "-I", "-c", "import platform; print(platform.python_version())"],
                         check=True, capture_output=True, text=True).stdout.strip()
    return ".".join(out.split(".")[:2]), out


def main() -> None:
    folder = pathlib.Path(sys.argv[1])
    pythons = sys.argv[2:]
    if not pythons:
        sys.exit("usage: resolve.py <case set> <python> [<python> ...]")
    fixture = folder / "fixture"
    files = json.loads((fixture / "files.json").read_text(encoding="utf-8"))
    answers, full = {}, {}
    for python in pythons:
        minor, full[minor] = version(python)
        out = subprocess.run([python, "-I", "-c", ORACLE, str((fixture / "tree").resolve()), json.dumps(files)],
                             check=True, capture_output=True, text=True, cwd=fixture).stdout
        answers[minor] = json.loads(out)
        tree = (fixture / "tree").resolve()
        for rows in answers[minor]["imports"].values():
            for row in rows:
                row["executing"] = executing(python, tree, row)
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
