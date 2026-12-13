"""eess-py's requests reach its engine through the Python extension's `judge` (plan 0686, task 23),
with the environment read from the interpreter that runs this test, as eess-py's builder reads it
(ADR-026 clause 1). Run with the wheel installed:

    python native/crates/eess-seam-python/tests/test_py.py
"""
import _imp
import importlib.machinery
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import load  # noqa: E402

TREE = pathlib.Path(__file__).resolve().parents[3] / "conformance/cases/py-resolve/fixture/tree"


def environment():
    return {
        "version_info": list(sys.version_info[:3]),
        "sys_path": ["site", "site2"],
        "builtin_module_names": sorted(sys.builtin_module_names),
        "frozen_module_names": sorted(_imp._frozen_module_names()),
        "frozen_package_names": sorted(n for n in _imp._frozen_module_names() if _imp.is_frozen_package(n)),
        "stdlib_module_names": sorted(sys.stdlib_module_names),
        "extension_suffixes": importlib.machinery.EXTENSION_SUFFIXES,
        "meta_path_finders": [],
        "pth_import_lines": [],
    }


def check(holds, what):
    """An assertion `python -O` keeps."""
    if not holds:
        raise SystemExit(f"eess-py through Python: {what}")


def said(request):
    answer = json.loads(load.judge(json.dumps({"version": "eess-plan/1", "dialect": "eess-py", "cwd": str(TREE), **request})))
    check("stdout" in answer, f"not judged: {answer}")
    return json.loads(answer["stdout"])


def main():
    check(load.available, load.why)
    facts = said({"op": "facts", "environment": environment(), "files": ["root_a/app/core.py"]})
    check(facts["files"][0]["facts"]["variables"][0]["name"] == "VALUE", facts)
    roots = [{"path": "root_a", "reason": "given"}, {"path": "root_b", "reason": "given"}]
    resolved = said({"op": "resolve", "environment": environment(), "roots": roots, "files": ["root_a/app/sub/leaf.py"]})
    leaf = resolved["files"][0]
    check(leaf["module"] == "app.sub.leaf", resolved)
    check(leaf["imports"][0]["resolved"]["submodule"]["module"] == "app.sub.sibling", resolved)
    print(f"eess-py through Python {sys.version.split()[0]}: facts and resolution answered")


if __name__ == "__main__":
    main()
