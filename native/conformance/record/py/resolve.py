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

import json
import pathlib
import subprocess
import sys

# Runs in the interpreter being recorded, from the tree: one line of JSON.
ORACLE = r"""
import ast, _imp, importlib.machinery as machinery, importlib.util, json, pathlib, sys

tree = pathlib.Path(sys.argv[1]).resolve()
files = json.loads(sys.argv[2])
roots = [tree / "root_a", tree / "root_b"]
site = [tree / "site"]
search = [str(p) for p in roots + site]


def rel(path):
    return pathlib.Path(path).resolve().relative_to(tree).as_posix()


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
    if spec is None:
        # eess-py's classification (decision 1): the standard library's by its top-level name.
        return {"found": "stdlib" if name.split(".")[0] in sys.stdlib_module_names else "not-found"}
    if spec.origin == "built-in":
        return {"found": "builtin"}
    if spec.origin == "frozen":
        return {"found": "frozen"}
    # `PathFinder` gives a namespace package no loader and no origin, only its portions.
    if spec.loader is None or isinstance(spec.loader, machinery.NamespaceLoader):
        return {"found": "namespace", "portions": [rel(p) for p in spec.submodule_search_locations]}
    out = {"found": "file", "path": rel(spec.origin), "package": spec.submodule_search_locations is not None}
    if top_level:
        origin = pathlib.Path(spec.origin).resolve()
        for index, root in enumerate(roots):
            if origin.is_relative_to(root):
                out["entry"], out["index"] = "root", index
                break
        else:
            out["entry"], out["index"] = "path", 0
    return out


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
            return {"module": None, "found": "not-found", "submodule": None}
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
import importlib.machinery as machinery, importlib.util, json, pathlib, sys

tree = pathlib.Path(sys.argv[1]).resolve()
sys.path[:] = [str(tree / "root_a"), str(tree / "root_b"), str(tree / "site")]
absolute, name = json.loads(sys.argv[2])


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
        return {"found": "stdlib" if full.split(".")[0] in sys.stdlib_module_names else "not-found"}
    if spec.origin == "built-in":
        return {"found": "builtin"}
    if spec.origin == "frozen":
        return {"found": "frozen"}
    if spec.origin is None or isinstance(spec.loader, machinery.NamespaceLoader):
        return {"found": "namespace", "portions": [pathlib.Path(p).resolve().relative_to(tree).as_posix() for p in spec.submodule_search_locations]}
    origin = pathlib.Path(spec.origin).resolve()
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
print(json.dumps(out))
"""


def executing(python: str, tree: pathlib.Path, row: dict) -> dict:
    if row["module"] is None:
        return {"module": None, "found": "not-found", "submodule": None}
    out = subprocess.run([python, "-I", "-c", EXECUTING, str(tree), json.dumps([row["module"], row["name"]])],
                         check=True, capture_output=True, text=True, cwd=tree.parent).stdout
    return json.loads(out)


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
