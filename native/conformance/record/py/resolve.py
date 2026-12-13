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
    doc = {
        "schema": "eess-py-resolve/1",
        "oracle": "importlib's BuiltinImporter, FrozenImporter and PathFinder._get_spec, running nothing",
        "recorder": "native/conformance/record/py/resolve.py",
        "pythons": full,
        "files": files,
        "answers": answers,
    }
    (folder / "cases.json").write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
