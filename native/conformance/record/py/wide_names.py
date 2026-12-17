"""Whether a name that a rule asks for is said to be nothing only where it is nothing (plan 0686, task 39; the enforcement
review of tasks 38 and 39): every name that each module of the standard library has, as the interpreter imports it, asked of
the engine by `references().notRead`, with one name of each module that it has not. A real name said to name nothing, or not to be
known, is a false finding; the other, passed over, is a misspelt name that a rule would pass on for ever.

`wide_rules.py` runs it, on each interpreter it is given. A module that cannot be imported here is asked too: another platform's,
whose names are nothing here. Not asked: what runs a program, or a window, as it is imported.
"""

import importlib.util
import json
import pathlib
import tempfile

# Each module of the standard library, a package's own among them, with the names it has; `null` where it cannot be imported.
MODULES = r"""
import contextlib, importlib, io, json, os, pkgutil, sys, warnings
warnings.simplefilter("ignore")
LEFT_OUT = {"this", "antigravity", "idlelib", "test", "turtledemo", "__phello__", "__hello__", "lib2to3", "ensurepip"}
out, broad, real = {}, [], sys.stdout


def add(name):
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            module = importlib.import_module(name)
    except BaseException:
        out[name] = None
        return
    out[name] = sorted(each for each in dir(module) if each.isidentifier())
    # What a `*` import takes of it: what it lists, or else what starts with no underscore.
    taken = getattr(module, "__all__", None) or [each for each in dir(module) if not each.startswith("_")]
    broad.extend([name] if {"Exception", "BaseException"} & set(taken) else [])
    for inner in pkgutil.iter_modules(getattr(module, "__path__", [])):
        if inner.name not in ("__main__", "tests", "test", "idle_test"):
            add(f"{name}.{inner.name}")


for top in sorted(sys.stdlib_module_names - LEFT_OUT):
    add(top)
real.write(json.dumps([out, broad]) + "\n")
real.flush()
os._exit(0)
"""
NO_NAME = "no_name_of_it"


def compare(python: str, rules, judge) -> tuple:
    """How many names of how many modules were asked, and what was said wrongly of which."""
    modules, broad = json.loads(rules.interpreter(python, MODULES).strip().splitlines()[-1])
    asked = {module: [*(names or ()), NO_NAME] for module, names in modules.items()}
    environment = rules.environment_for(python, [f"{module}.{name}" for module, names in asked.items() for name in names])
    sent = environment.pop("named_stdlib_modules")
    path = [path for path in json.loads(rules.interpreter(python, "import json, sys; print(json.dumps(sys.path))")) if path]
    with tempfile.TemporaryDirectory(prefix="eess-py-names-") as tmp:
        (pathlib.Path(tmp) / "one.py").write_text("one\n", encoding="utf-8")
        requests = []
        for module, names in asked.items():
            over = [".".join(module.split(".")[:n]) for n in range(1, module.count(".") + 2)]
            of_it = {each: held for each, held in sent.items() if each in over or each.startswith(module + ".")}
            chain = [{"name": "references", "args": [{"chain": [{"name": "project", "args": [{"root": "."}]}]}]}, {"name": "should", "args": []},
                     {"name": "notRead", "args": [f"{module}.{name}" for name in names]}]
            requests.append({"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": tmp, "plan": {"chain": chain},
                             "environment": {**environment, "sys_path": path, "named_stdlib_modules": of_it}, "roots": [{"path": ".", "reason": "wide"}]})
        answers = judge(requests)
    # What the engine takes for granted of a `*` import (`OF_BUILTINS_ALONE` in `names.rs`).
    wrong = [f"{module} gives `Exception` or `BaseException` to a `*` import" for module in broad if module != "builtins"]
    wrong += [] if "builtins" in broad else ["builtins is not seen to give `Exception` to a `*` import"]
    for module, said in zip(asked, answers):
        if not said["judged"]:
            wrong.append(f"{module}: {said}")
            continue
        messages = [finding["message"] for finding in said["findings"]]
        wrong += [message for message in messages if NO_NAME not in message]
        if not any(NO_NAME in message and "names nothing" in message for message in messages):
            wrong.append(f"{module}.{NO_NAME} is passed over")
    held = {"modules": len(modules), "not importable here": sum(names is None for names in modules.values()), "names": sum(len(names or ()) for names in modules.values())}
    return held, wrong


if __name__ == "__main__":
    import sys

    def load(name):
        spec = importlib.util.spec_from_file_location(name, pathlib.Path(__file__).with_name(f"{name}.py"))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    for each in sys.argv[1:]:
        counted, wrongly = compare(each, load("rules"), load("wide_resolve").native)
        print(each.rpartition("/")[2], counted, f"{len(wrongly)} said wrongly", *wrongly[:12], sep="\n  ")
