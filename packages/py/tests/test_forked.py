"""A rule judged in a worker process, from its parent's side (plan 0686, task 82; bug 0887): what the rule raised comes
out of the worker as it was raised there. Python makes an exception again from what was pickled; where it cannot,
`multiprocessing.Pool` waits for ever and `ProcessPoolExecutor` says that the pool broke. Each parent is a process of its own,
with a bound of time, so one that waits fails here. The runtime and its exceptions are `eess`'s; the file stands with eess-py,
for a worker judges a rule, and `eess` alone has none. CI runs it beside `eess`'s own tests, on each platform they run on."""

from __future__ import annotations

import importlib
import inspect
import json
import os
import pathlib
import pickle
import pkgutil
import subprocess
import sys
import textwrap
from typing import Any

import pytest

from eess_py import ArchRuleError

BOUND = 120

RULES = """
    from eess_py import modules, modules_named, project

    app = modules(project("app"))
    RULES = {
        "fails": app.should().not_import(modules_named("sqlite3")).rule(id="db/one-driver", because="one place opens the database"),
        "refused": app.should().not_import(modules_named("app/infra")).rule(id="db/no-infra"),
        "holds": app.should().not_import(modules_named("unittest")).rule(id="db/no-unittest"),
    }


    def judged(name):
        return RULES[name].violations() if name == "holds" else RULES[name].check()


    def said(error):
        found = [each.data for each in getattr(error, "violations", [])]
        return [type(error).__name__, str(error), getattr(error, "reason", None), found]
"""

PARENT = """
    import concurrent.futures, json, multiprocessing, sys, warnings
    import rules

    def raised(ask):
        try:
            return ask()
        except Exception as error:
            return rules.said(error)

    if __name__ == "__main__":
        warnings.simplefilter("ignore", DeprecationWarning)
        how, start, before = sys.argv[1:]
        here = [raised(lambda: rules.judged(name)) for name in ("fails", "refused")]
        if before == "threads":
            import wide
        start = multiprocessing.get_context(start)
        if how == "pool":
            with start.Pool(1) as pool:
                there = [raised(lambda: pool.apply(rules.judged, (name,))) for name in ("fails", "refused")]
                fine = raised(lambda: pool.apply(rules.judged, ("holds",)))
        else:
            with concurrent.futures.ProcessPoolExecutor(1, start) as pool:
                there = [raised(lambda: pool.submit(rules.judged, name).result()) for name in ("fails", "refused")]
                fine = raised(lambda: pool.submit(rules.judged, "holds").result())
        examined = getattr(fine, "examined", None)
        print(json.dumps({"here": here, "there": there, "fine": [examined, [str(each) for each in fine]]}))
"""

#: The library's threads, started: a corpus of eess-md's that has work for two.
WIDE = """
    import json, eess_binding
    files = [f"d{i}.md" for i in range(64)]
    texts = {file: "# D\\n\\n[next](d1.md)\\n" for file in files}
    asked = {"version": "eess-plan/1", "dialect": "eess-md", "op": "corpus", "cwd": "/", "id": "c", "root": "/t",
             "documents": [[file, False, texts[file]] for file in files], "fileIndex": files, "roots": files, "ignore": [],
             "texts": texts}
    engine = eess_binding.Engine()
    engine.judge(json.dumps(asked))
    chain = [{"name": "links", "args": [{"corpus": "c"}]}, {"name": "should", "args": []}, {"name": "resolve", "args": []}]
    judge = {"version": "eess-plan/1", "dialect": "eess-md", "op": "judge", "kind": "rule", "cwd": "/", "plan": {"chain": chain}}
    assert "stdout" in json.loads(engine.judge(json.dumps(judge)))
    from eess_binding import _native
    assert _native.threads_started()
"""


def parent(folder: pathlib.Path, *how: str) -> dict[str, Any]:
    """What the rules of a rule file raise in a worker, as its parent has it, and what they raise in the parent."""
    (folder / "app").mkdir()
    (folder / "app/api.py").write_text("import sqlite3\n", encoding="utf-8")
    for name, text in {"rules": RULES, "parent": PARENT, "wide": WIDE}.items():
        (folder / f"{name}.py").write_text(textwrap.dedent(text), encoding="utf-8")
    ran = subprocess.run([sys.executable, "parent.py", *how], cwd=folder, capture_output=True, text=True, timeout=BOUND)
    assert ran.returncode == 0, ran.stderr
    said: dict[str, Any] = json.loads(ran.stdout)
    return said


STARTS = [start for start in ("fork", "spawn") if start != "fork" or hasattr(os, "fork")]


@pytest.mark.parametrize("start", STARTS)
@pytest.mark.parametrize("how", ["pool", "executor"])
def test_what_a_rule_raises_in_a_worker_is_what_its_parent_catches(tmp_path: pathlib.Path, how: str, start: str) -> None:
    said = parent(tmp_path, how, start, "nothing")
    failing, refused = said["here"]
    assert failing[0] == "ArchRuleError" and len(failing[3]) == 1, failing
    assert refused[0] == "Refused" and "'app/infra' is none" in refused[1], refused
    assert said["there"] == said["here"]
    assert said["fine"] == [1, []]


@pytest.mark.skipif("fork" not in STARTS, reason="this system has no fork")
@pytest.mark.parametrize("how", ["pool", "executor"])
def test_a_worker_forked_from_eess_s_threads_is_refused_by_name_and_its_parent_catches_it(tmp_path: pathlib.Path, how: str) -> None:
    said = parent(tmp_path, how, "fork", "threads")
    for name, there in zip(["db/one-driver", "db/no-infra"], said["there"], strict=True):
        kind, words, reason, found = there
        assert (kind, reason, found) == ("Refused", "forked-process", []), words
        assert words.startswith(f'eess-native declined rule "{name}" (forked-process): this process was forked'), words


def test_a_suite_that_xdist_runs_is_judged_in_its_workers(tmp_path: pathlib.Path) -> None:
    # What the refusal says to do where a process is forked by `os.fork()`: xdist starts each worker afresh.
    (tmp_path / "app").mkdir()
    (tmp_path / "app/api.py").write_text("import sqlite3\n", encoding="utf-8")
    suite = {
        "rules": RULES,
        "wide": WIDE,
        "conftest": """
            import os
            if "PYTEST_XDIST_WORKER" not in os.environ:
                import wide  # the first process has the library's threads, as one that judged a large corpus
        """,
        "test_rules": """
            import os, pytest, eess_py, rules

            def test_it():
                assert "PYTEST_XDIST_WORKER" in os.environ
                assert rules.judged("holds").examined == 1
                with pytest.raises(eess_py.ArchRuleError):
                    rules.judged("fails")
        """,
    }
    for name, text in suite.items():
        (tmp_path / f"{name}.py").write_text(textwrap.dedent(text), encoding="utf-8")
    ran = subprocess.run([sys.executable, "-m", "pytest", "-q", "-n", "1", "-p", "no:cacheprovider"],
                         cwd=tmp_path, capture_output=True, text=True, timeout=BOUND)
    assert ran.returncode == 0 and "1 passed" in ran.stdout, ran.stdout + ran.stderr


def raised() -> list[type[BaseException]]:
    """Every exception class of eess's own, wherever a package of the family that is installed defines one: `eess`, the engine's
    library and each dialect, whichever they are."""
    found: set[type[BaseException]] = set()
    for package in (importlib.import_module(each.name) for each in pkgutil.iter_modules() if each.ispkg and of_eess(each.name)):
        names = [package.__name__, *(each.name for each in pkgutil.walk_packages(package.__path__, f"{package.__name__}."))]
        for module in (importlib.import_module(name) for name in names if not name.endswith("__main__")):
            found |= {kind for _, kind in inspect.getmembers(module, inspect.isclass)
                      if issubclass(kind, BaseException) and of_eess(kind.__module__)}
    return sorted(found, key=lambda kind: (kind.__module__, kind.__name__))


def of_eess(module: str) -> bool:
    root = module.partition(".")[0]
    return root == "eess" or root.startswith("eess_")


@pytest.mark.parametrize("kind", raised(), ids=lambda kind: kind.__name__)
def test_each_exception_of_eess_is_the_same_after_pickling(kind: type[BaseException]) -> None:
    # A class with no `__init__` of its own takes what its message is made of.
    own = any("__init__" in vars(each) and of_eess(each.__module__) for each in kind.__mro__)
    takes = [name for name, each in inspect.signature(kind).parameters.items() if each.default is each.empty] if own else ["words"]
    made = kind(*(f"its {name}" for name in takes))
    made.add_note("a note")
    for protocol in range(pickle.HIGHEST_PROTOCOL + 1):
        again = pickle.loads(pickle.dumps(made, protocol))
        assert (type(again), again.args, str(again), vars(again)) == (type(made), made.args, str(made), vars(made))


def test_the_exceptions_asked_are_all_of_them() -> None:
    assert {(kind.__module__.partition(".")[0], kind.__name__) for kind in raised()} >= {
        ("eess", "ArchConfigError"), ("eess", "ArchRuleError"), ("eess", "ArchWarning"), ("eess", "EngineFault"), ("eess", "Refused"),
        ("eess_binding", "Declined"),
        ("eess_py", "DeclarationContradicted"), ("eess_py", "EnvironmentNotRead"), ("eess_py", "RootsNotRead")}
    assert issubclass(ArchRuleError, AssertionError)
