"""The import cycles Python itself has on the projects of the wide job (plan 0686, task 38): each package is loaded by
the interpreter of its venv, every module of it, and what each import statement takes as the modules load is noted by
the statement that takes it; the statements that lead back to their own module are compared with what
`beFreeOfCycles({ ignoring: "deferred-imports" })` finds, statement by statement. Nothing of eess-py's reading of an
import is shared: not which module it names, nor whether it takes the package or its module, nor when it runs.

`wide_rules.py` runs it, on its first interpreter. An import under `TYPE_CHECKING` never runs, so each is taken out of
a copy that both read. A module that does not load (GeoDjango's, without its libraries) is counted, and what it would
take after it failed is not seen: a statement found only by the engine is checked against those, by name.
"""

import ast
import collections
import json
import pathlib
import shutil
import subprocess
import tempfile

# Runs in the interpreter of the venv: loads each module of a package, and writes each import made while a module was
# loading, by its file, its line and the file of the module it took; and the modules that did not load.
LOADS = r'''
import builtins, importlib, json, os, sys, warnings
warnings.simplefilter("ignore")
root, package, prelude, out = sys.argv[1:]
sys.path.insert(0, root)
taken, made = set(), builtins.__import__


def file_of(module):
    path = getattr(module, "__file__", None)
    return path if path and path.startswith(root + os.sep) else None


def note(name, globals=None, locals=None, fromlist=(), level=0):
    frame = sys._getframe(1)
    module = made(name, globals, locals, fromlist, level)
    # A module's own code, and a class's in it; not a function's.
    while frame.f_code.co_name != "<module>" and not frame.f_code.co_flags & 2:
        frame = frame.f_back
    if frame.f_code.co_name != "<module>" or not frame.f_code.co_filename.startswith(root + os.sep):
        return module
    took = []
    for each in fromlist or ():
        inner = sys.modules.get(f"{module.__name__}.{each}")
        took.append(inner if inner is not None and getattr(module, each, inner) is inner else module)
    if not fromlist:
        took = [sys.modules.get(name) if not level else module]
    # And each package over it, which Python runs before it goes on, but for one that is the importing module or over it:
    # that one is running already.
    own, whole = frame.f_globals["__name__"], name if not level and not fromlist else module.__name__
    over = [".".join(whole.split(".")[:n]) for n in range(1, whole.count(".") + 2)]
    took += [sys.modules.get(each) for each in over if not f"{own}.".startswith(each + ".") and hasattr(sys.modules.get(each), "__path__")]
    for each in took:
        if file_of(each):
            taken.add((frame.f_code.co_filename, sys._getframe(1).f_lineno, file_of(each)))
    return module


# What the prelude loads is loaded too, so it is noted.
builtins.__import__, failed = note, []
exec(prelude)
for folder, folders, files in os.walk(os.path.join(root, package)):
    folders[:] = sorted(each for each in folders if each.isidentifier())
    for file in sorted(files):
        name = os.path.relpath(os.path.join(folder, file), root)[:-3].replace(os.sep, ".").removesuffix(".__init__")
        if file.endswith(".py") and not name.endswith("__main__"):
            try:
                importlib.import_module(name)
            except BaseException as error:
                failed.append([name, type(error).__name__])
with open(out, "w") as at:
    json.dump({"taken": sorted(taken), "failed": failed}, at)
os._exit(0)
'''

# The package of each project, and what loads before it.
PACKAGES = {
    "attrs": ("src/attr", "pass"), "fastapi": ("fastapi", "pass"), "pydantic": ("pydantic", "pass"),
    "langchain/core": ("langchain_core", "pass"),
    "django": ("django", "import django.conf; django.conf.settings.configure(INSTALLED_APPS=["
                         + ", ".join(f"'django.contrib.{app}'" for app in ("auth", "contenttypes", "sites", "sessions", "admin", "messages", "flatpages",
                                                                          "redirects")) + "]); import django; django.setup()"),
}


def on_a_cycle(taken: list) -> set:
    """The statements, each by its file and line, that lead back to their own file."""
    to = {}
    for file, _, other in taken:
        to.setdefault(file, set()).add(other)

    def leads(start: str) -> set:
        met, todo = set(), [start]
        while todo:
            new = to.get(todo.pop(), set()) - met
            met |= new
            todo += new
        return met

    reached = {file: leads(file) for file in to}
    return {(file, line) for file, line, other in taken if file != other and file in reached.get(other, ())}


def statements(root: pathlib.Path, places: set) -> dict:
    """Each place as the import statement it is in, by its file and first line (the engine names the line of the name), and how many
    names that statement has."""
    out = {}
    for file in {file for file, _ in places}:
        nodes = [node for node in ast.walk(ast.parse((root / file).read_text(encoding="utf-8"))) if isinstance(node, (ast.Import, ast.ImportFrom))]
        out |= {(at, line): ((at, node.lineno), len(node.names)) for node in nodes for at, line in places if at == file and node.lineno <= line <= node.end_lineno}
    return out


def compare(project: str, where: pathlib.Path, venv: str, environment: dict, judge, plan: dict) -> tuple:
    """How many statements of a project's package are on a cycle as Python loads it, how many of all of them the engine says it
    does not know, and the places where its answer to `plan` is another.

    What the engine does not know is a cause where the import stands that is not known, and not where another leads to it. So
    a statement that is on a cycle only by way of such imports has no finding of its own: it is counted (`by one not known`), and not
    wrong. One that is on a cycle without them has to be found, and one that is on none must not be. A statement of several names is
    left out only where none of them is known."""
    package, prelude = PACKAGES[project]
    with tempfile.TemporaryDirectory(prefix="eess-py-loads-") as tmp:
        root = pathlib.Path(tmp).resolve() / "copy"
        name = package.rpartition("/")[2]
        shutil.copytree(where / package, root / name, ignore=shutil.ignore_patterns("__pycache__"))
        out = pathlib.Path(tmp) / "taken.json"
        ran = subprocess.run([venv, "-I", "-B", "-c", LOADS, str(root), name, prelude, str(out)], capture_output=True, text=True)
        if not out.exists():
            raise SystemExit(f"{project}: {venv} did not load it:\n{ran.stderr[-2000:]}")
        answer = json.loads(out.read_text(encoding="utf-8"))
        said = judge([{"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(root), "plan": plan, "environment": environment,
                       "roots": [{"path": ".", "reason": "wide"}]}])[0]
        found = [(finding["file"], finding["line"], finding["message"], bool(finding.get("bypassFilters"))) for finding in said["findings"]]
        taken = {(str(pathlib.Path(file).relative_to(root)), line, str(pathlib.Path(other).relative_to(root))) for file, line, other in answer["taken"]}
        of = statements(root, {(file, line) for file, line, *_ in [*found, *taken]})
        ours = {of[file, line][0] for file, line, _, cause in found if not cause}
        # Each name of a statement that is not known has a cause of its own, which opens with the import of that name.
        causes = collections.Counter(each for each, _ in {(of[file, line], message.split("`")[1]) for file, line, message, cause in found if cause})
        unknown, wholly = {at for at, _ in causes}, {at for (at, names), count in causes.items() if count >= names}
        taken = {(*of[file, line][0], other) for file, line, other in taken}
        theirs = on_a_cycle(taken)
        known = on_a_cycle({each for each in taken if each[:2] not in wholly})
        by_unknown = theirs - ours - unknown - known
    return ({"imports as it loads": len(answer["taken"]), "on a cycle": len(theirs), "modules that do not load": len(answer["failed"]),
             "not known": len(unknown), "by one not known": len(by_unknown)}, sorted((theirs ^ ours) - unknown - by_unknown))
