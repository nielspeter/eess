"""The wide comparison's rules (plan 0686, task 34 on): rules of eess-py judged over the pinned projects
by the engine, through the seam's own `judge`, and by the reference evaluator (`rules.py`) over
CPython's facts of the same files, each receipt compared whole. The projects and their venvs are
`wide_resolve.py`'s; nothing is committed but the counts.

    python3 -I wide_rules.py compare <python> [<python> ...] [--jobs <n>] [--update] [--only <project>]

It prints, for each project and rule, what was examined, the findings, how many differ, and how long
the engine took, and holds the counts to `wide-expected.json`'s `rules`: any change is red until
`--update` records it on purpose. It ends 1 where the engine and the evaluator differ (a rule's receipt, what Python
loads, a name of the standard library), whatever the counts say; 3 where they agree and only a recorded count differs,
which another machine's venvs can do alone (bugs 1021 and 1022); 0 where neither. A file CPython refuses has no facts: a cause of a rule that selects it, on
both sides. `--only` is for iterating: it holds nothing, and is refused where `CI` is set. What a rule cannot judge (an import no folder of the
venv holds, a call of `import_module`) is counted apart, as its causes. Beside them, each package the projects install is judged as
the project itself, by the engine alone, for how many causes it gives. `cargo` must be on the PATH.

Each pair of a Python and a project is a job of its own, in a process of its own with its own temporary folders, `--jobs` of them
side by side, those of the most files first; what is printed and held is in one order however many run, but for the times.
"""

import argparse
import collections
import concurrent.futures
import importlib.util
import json
import os
import pathlib
import shutil
import sys
import tempfile
import time

# The other recorders are loaded from here: no bytecode written beside them.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
EXPECTED = HERE / "wide-expected.json"


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


wide, wide_resolve, wide_loads, wide_names, rules = load("wide"), load("wide_resolve"), load("wide_loads"), load("wide_names"), load("rules")


def chain(subject: str, *steps: tuple) -> dict:
    """A plan as the host's builder writes one, over the project as a whole."""
    project = {"chain": [{"name": "project", "args": [{}]}]}
    return {"chain": [{"name": subject, "args": [project]}, *({"name": name, "args": list(args)} for name, *args in steps)]}


def hints(glob: str, **options) -> dict:
    """The functions under `glob` are hinted, as the options read that."""
    return chain("functions", ("that",), ("resideIn", glob), ("should",), ("haveTypeHints", *([options] if options else [])))


def hinted_where(glob: str, *filters: tuple) -> dict:
    """The functions under `glob` that each of `filters` holds of are hinted."""
    return chain("functions", ("that",), ("resideIn", glob), *filters, ("should",), ("haveTypeHints",))


def made(name: str, *args: str) -> dict:
    """A target of an import condition."""
    return {"chain": [{"name": name, "args": list(args)}]}


def imports(glob: str, condition: str, *targets: dict, but: tuple = ()) -> dict:
    """What the modules under `glob`, but those under `but`, import."""
    return chain("modules", ("that",), ("resideIn", glob), *(("doNotResideIn", out) for out in but), ("should",), (condition, *targets))


def cycles(glob: str) -> dict:
    """The modules under `glob` are on no import cycle, with the imports made only later counted and left out (task 38)."""
    over = lambda *options: chain("modules", ("that",), ("resideIn", glob), ("should",), ("beFreeOfCycles", *options))  # noqa: E731
    return {"no import cycle": over(), "no import cycle, deferred imports left out": over({"ignoring": "deferred-imports"})}


# A name of more parts than a loop's is followed for: what `node = node.parent` leaves out may be none of it (the re-check of task 39).
LONG = "xml.dom.minidom.Document.documentElement.firstChild.nextSibling"


def names(glob: str) -> dict:
    """What the calls and the reads under `glob` name, followed through the project and what it installs (task 39)."""
    def forbids(subject, condition, *names):
        return chain(subject, ("that",), ("resideIn", glob), ("should",), (condition, *names))
    return {"no environment read by a call": forbids("calls", "notCall", "os.getenv", "os.environ.get", "os.environ.setdefault", "os.putenv"),
            "no environment read": forbids("references", "notRead", "os.environ"),
            "no print, open or eval": forbids("calls", "notCall", "print", "open", "builtins.eval", "exec"),
            "no Any, argv or warning": forbids("references", "notRead", "typing.Any", "sys.argv", "warnings.warn"),
            "no name of seven parts": forbids("references", "notRead", LONG),
            # And by the filter that keeps the calls of what is named (task 105).
            "of the calls that read a variable or print, none prints": chain(
                "calls", ("that",), ("resideIn", glob), ("call", "os.getenv", "os.environ.get", "print"), ("should",), ("notCall", "print"))}


def elements(glob: str, own: str = "abc.ABC") -> dict:
    """What the handlers, the variables, the comments and the classes under `glob` are asked (tasks 40 and 41; plan 1235, tasks 4 to 7);
    `own`: a class of the project's that others extend."""
    def over(subject, *filters, should):
        return chain(subject, ("that",), ("resideIn", glob), *filters, ("should",), should)
    return {"no silent broad handler": over("exceptHandlers", ("catchBroadly",), should=("notBeSilent",)),
            "no silent handler": over("exceptHandlers", should=("notBeSilent",)),
            "public fields hinted": over("variables", ("areClassFields",), ("arePublic",), should=("haveTypeHints",)),
            "every variable hinted, Any refused": over("variables", should=("haveTypeHints", {"refuseAny": True})),
            "a type ignore says why": over("comments", ("areTypeIgnores",), should=("haveAReason",)),
            "no class of a name in Error": over("classes", ("haveNameMatching", {"regex": "Error$", "flags": ""}), should=("notExist",)),
            "no class under one of the project's": over("classes", ("extend", own), should=("notExist",)),
            "no class under one of Python's": over("classes", ("extend", "abc.ABC", "enum.Enum"), should=("notExist",)),
            "no class under a builtin": over("classes", ("extend", "Exception"), should=("notExist",))}


# project: {rule: its plan}. Task 34's are the plan's "with and without" the options, on pydantic; each
# project's package is its own source, its tests and docs left out.
RULES = {
    "pydantic": {
        "hints": hints("pydantic/**"),
        "hints, star args ignored": hints("pydantic/**", ignoreStarArgs=True),
        "hints, __init__'s return ignored": hints("pydantic/**", ignoreInitReturn=True),
        "hints, Any refused": hints("pydantic/**", refuseAny=True),
        "hints, public functions": hinted_where("pydantic/**", ("arePublic",)),
        "hints, public functions, the three options": chain(
            "functions", ("that",), ("resideIn", "pydantic/**"), ("arePublic",), ("should",),
            ("haveTypeHints", {"ignoreStarArgs": True, "ignoreInitReturn": True, "refuseAny": True})),
        # Task 36 and 37's, the shapes of the plan's rules 2, 3 and 7: what each package imports.
        "the package imports no test": imports("pydantic/**", "notImport", made("files", "tests/**")),
        "pydantic-core has one reader": imports("pydantic/**", "notImport", made("modulesNamed", "pydantic_core"),
                                                but=("pydantic/_internal/**",)),
        "only the package and what it installs": imports(
            "pydantic/**", "onlyImport", made("stdlib"), made("files", "pydantic/**"),
            made("modulesNamed", "pydantic_core", "typing_extensions", "annotated_types", "typing_inspection")),
        **cycles("pydantic/**"), **names("pydantic/**"), **elements("pydantic/**", "pydantic.main.BaseModel"),
        "no hints in the tests": chain("functions", ("that",), ("resideIn", "tests/**"), ("should",), ("notHaveTypeHints",)),
    },
    # Task 35's filters, on projects that use what they ask for.
    "django": {
        "hints": hints("django/**"),
        "cached properties hinted": hinted_where(
            "django/**", ("haveDecorator", "django.utils.functional.cached_property", "functools.cached_property")),
        "public async methods hinted": hinted_where("django/**", ("arePublic",), ("areAsync",), ("areMethods",)),
        "the drivers stay in their backends": imports(
            "django/**", "notImport", made("modulesNamed", "psycopg", "psycopg2", "MySQLdb", "oracledb", "sqlite3"),
            but=("django/db/backends/**", "django/contrib/gis/db/backends/**")),
        "the package imports no test": imports("django/**", "notImport", made("files", "tests/**")),
        **cycles("django/**"), **names("django/**"), **elements("django/**", "django.db.models.fields.Field"),
        "no user read by name": chain("references", ("that",), ("resideIn", "django/**"), ("should",), ("notRead", "django.contrib.auth.models.User.objects")),
        "no raw query": chain("calls", ("that",), ("resideIn", "django/**"), ("should",), ("notCall", "django.db.models.query.QuerySet.raw")),
    },
    "attrs": {"only the standard library and itself": imports("src/**", "onlyImport", made("stdlib"), made("files", "src/**")), **cycles("src/**"), **names("src/**"), **elements("src/**", "attr.exceptions.FrozenError")},
    "fastapi": {
        "the package imports no example": imports("fastapi/**", "notImport", made("files", "docs_src/**", "tests/**")),
        "nothing third-party but its own": imports("fastapi/openapi/**", "notImport", made("thirdParty")),
        **cycles("fastapi/**"), **names("fastapi/**"), **elements("fastapi/**", "fastapi.params.Param"),
    },
    "langchain/core": {
        "no partner imported": imports("langchain_core/**", "notImport", made("modulesNamed", "langchain", "langsmith")),
        **cycles("langchain_core/**"), **names("langchain_core/**"), **elements("langchain_core/**", "langchain_core.runnables.base.Runnable"),
        "abstract methods hinted": hinted_where("langchain_core/**", ("haveDecorator", "abc.abstractmethod")),
        "deprecated functions hinted": hinted_where(
            "langchain_core/**", ("haveDecorator", "langchain_core._api.deprecation.deprecated", "langchain_core._api.deprecated")),
    },
}


def named_as_installed(where: pathlib.Path, environment: dict) -> dict:
    """A rule for each module of a project named as a package or a module installed beside it (`proj/celery.py`):
    nothing in the folder that holds it imports it. Whether an import of that name means it or the installed one is the question no other rule
    here asks (the third look at plan 0686's tasks 33 to 37)."""
    installed = set()
    for folder in {where.parent / entry for entry in environment["sys_path"] if entry.endswith("site-packages")}:
        for entry in folder.iterdir() if folder.is_dir() else ():
            installed |= {entry.name} if (entry / "__init__.py").is_file() else {entry.stem} if entry.suffix == ".py" else set()
    out = {}
    for path in sorted(os.path.relpath(path, where) for path in rules.python_paths(where)):
        parts = path.removesuffix(".py").removesuffix("/__init__").split("/")
        if len(parts) > 1 and parts[-1] in installed:
            beside = os.path.dirname(path.removesuffix("/__init__.py")) or "."
            out[f"nothing beside it imports {path}"] = imports(f"{beside}/**", "notImport", made("files", path))
    return out


def not_the_kernels(findings: list) -> list:
    """The findings that are eess-py's own: what the kernel says of a rule's shape, the evaluator says by its kind."""
    return [f for f in findings if f["file"] or f["message"].startswith(("this rule's target", "this rule's .expect", "whether"))]


def view(findings: list) -> collections.Counter:
    """Findings as the rule cases' runner identifies them, however the host's object is written: the words of a
    syntax error are the parser's."""
    return collections.Counter(
        (f["rule"], f.get("ruleId"), f["file"], f["element"], f["line"], f["message"].partition(", which runs these rules")[0],
         bool(f.get("bypassFilters") or f.get("unsuppressable")), f.get("suggestion"))
        for f in findings)


def project_at(cache: pathlib.Path, python: str, minor: str, project: str, spec: tuple) -> dict:
    """A project's folder, roots, environment, and CPython's facts of its files."""
    corpus, folder, roots, _ = spec
    where = (cache / corpus / folder).resolve()
    venv = wide_resolve.python_of(wide_resolve.venv_of(cache, project, minor))
    every = sorted(rules.python_paths(where))
    reads = json.loads(rules.interpreter(python, rules.READER, json.dumps(every)))
    with tempfile.TemporaryDirectory(prefix="eess-py-wide-rules-") as tmp:
        facts = wide.record(python, [path for path in every if reads[path] == "facts"], pathlib.Path(tmp))
    # With the builtins' names, the standard library's modules that the names its rules ask for lie in (task 39), and what the
    # interpreter says of the classes that no source does (plan 1235, task 7).
    held = {key: value for key, value in rules.environment_for(venv, wanted_by(list(RULES[project].values())), classes=True).items()
            if key in ("builtin_names", "named_stdlib_modules", "compiled_classes")}
    return {"python": venv, "where": where, "roots": roots, "environment": {**wide_resolve.environment_of(venv), **held},
            "reads": reads, "facts": facts}


# The most files of a package that is judged as a project: the few larger ones take as long as the others together.
LARGEST = 500


def packages_as_projects(cache: pathlib.Path, python: str, minor: str) -> dict:
    """What the engine alone says of each package the projects install, taken as the project itself, with what is
    installed beside it: that nothing in it imports a file nobody imports. Each is somebody's project, and written
    as the five are not: 45 of them gained 20,753 false causes that the five did not show (the fourth look at plan
    0686's tasks 33 to 37). How many causes each gives, and how many of those speak of a `__path__`."""
    installed = {}
    for folder in sorted((cache / "venvs").glob(f"*/lib/python{minor}/site-packages")):
        for entry in sorted(folder.iterdir()):
            if entry.name.isidentifier() and (entry / "__init__.py").is_file():
                installed.setdefault(entry.name, folder)
    # The interpreter's own path beside them: the recorder's environment has none, for a case gives its own.
    environment = {**rules.environment_for(python, (LONG,)), "sys_path": wide_resolve.environment_of(python)["sys_path"]}
    library = [entry for entry in environment["sys_path"] if not entry.endswith("site-packages")]
    requests, packages = [], []
    with tempfile.TemporaryDirectory(prefix="as-projects-", dir=cache) as tmp:
        for name, folder in installed.items():
            # As it is installed: what an interpreter compiled there says nothing of its size.
            if sum(len(files) for at, _, files in os.walk(folder / name) if not at.endswith("__pycache__")) > LARGEST:
                continue
            project, beside = pathlib.Path(tmp) / name / "project", pathlib.Path(tmp) / name / "site"
            beside.mkdir(parents=True)
            # Linked as files, not copied: each is read where it stands, and is no symbolic link.
            shutil.copytree(folder / name, project / name, copy_function=os.link, ignore=shutil.ignore_patterns("__pycache__"))
            (project / "nobody_imports.py").touch()
            for entry in folder.iterdir():
                if entry.name != name:
                    (beside / entry.name).symlink_to(entry)
            packages.append(name)
            requests.append({"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(project),
                             "plan": imports(f"{name}/**", "notImport", made("files", "nobody_imports.py")),
                             "environment": {**environment, "sys_path": [str(beside), *library]}, "roots": [{"path": ".", "reason": rules.ROOT_REASON}]})
        more = cycles("**")["no import cycle, deferred imports left out"], names("**")["no name of seven parts"], elements("**")["no silent broad handler"]
        answers = wide_resolve.native([{**request, "plan": plan or request["plan"]} for plan in (None, *more) for request in requests])
        answers, of_cycles, of_long, of_handlers = (answers[at:at + len(requests)] for at in range(0, len(answers), len(requests)))
    out = {"judged": len(packages), "larger, not judged": len(installed) - len(packages), "refused": 0, "causes": 0, "of a path": {}}
    for name, said in zip(packages, answers):
        if not said["judged"]:
            out["refused"] += 1
            continue
        causes = [finding["message"] for finding in said["findings"] if finding.get("bypassFilters")]
        of_a_path = sum("its own `__path__`" in message for message in causes)
        out["causes"] += len(causes)
        out["of a path"].update({name: of_a_path} if of_a_path else {})
    # And what is not known of their cycles, as they load, of what they read, where a long name is asked for, and of what
    # their silent handlers catch.
    for key, answers in (("causes of cycles", of_cycles), ("causes of a long name", of_long), ("causes of handlers", of_handlers)):
        open_ = {name: sum(bool(finding.get("bypassFilters") and finding["file"]) for finding in said["findings"]) for name, said in zip(packages, answers) if said["judged"]}
        out[key] = {name: causes for name, causes in open_.items() if causes}
    return out


def wanted_by(plans: list) -> tuple:
    """The dotted names that the steps of some rules ask for."""
    steps = [step for plan in plans for step in plan["chain"] if step["name"] in rules.DEFINED]
    return tuple(sorted({name for step in steps for name in step["args"]}))


def judged(cache: pathlib.Path, python: str, minor: str, project: str, spec: tuple, loaded: bool) -> dict:
    """One job: a project's rules on one Python, by the engine and by the evaluator, and, where it is `loaded`, what Python has
    on a cycle as it loads the project. What it says of each, its counts, whether any differ, and the seconds its facts took."""
    started = time.time()
    at = project_at(cache, python, minor, project, spec)
    out = {"facts": time.time() - started, "lines": [], "counts": {}, "failed": False}
    say, resolutions = out["lines"].append, {}
    for name, plan in {**RULES[project], **named_as_installed(at["where"], at["environment"])}.items():
        request = {"version": "eess-plan/1", "dialect": "eess-py", "op": "rule", "cwd": str(at["where"]), "plan": plan,
                   "environment": at["environment"], "roots": [{"path": r, "reason": rules.ROOT_REASON} for r in at["roots"]]}
        started = time.time()
        said = wide_resolve.native([request])[0]
        took = time.time() - started
        rule, refused = rules.read_rule(plan)
        resolved = None
        # The names the project's rules ask for, of which Python says whether each is there: asked once for them all.
        wanted = wanted_by(list(RULES[project].values()))
        if rule and (rules.targets_of(rule) or wanted or any(name == "beFreeOfCycles" for name, _ in rule["steps"])):
            facts = {path: at["facts"][path] for path, read in at["reads"].items() if read == "facts"}
            # What importlib finds turns on the names a rule gives, not on its files: asked once for each.
            asked = tuple(rules.named_modules(plan))
            if asked not in resolutions:
                resolutions[asked] = rules.resolutions(at["python"], at["where"], at["roots"], at["environment"], facts, asked, wanted)
            resolved = resolutions[asked]
        want = refused or rules.judge(rule, at["where"], at["roots"], at["reads"], at["facts"], resolved)
        if "refusedFor" in want or "notJudged" in want or not said["judged"]:
            say(f"  {project}, {name}: the evaluator {json.dumps(want)[:200]}, the engine {json.dumps(said)[:200]}")
            out["failed"] = True
            continue
        own = not_the_kernels(said["findings"])
        mine, theirs = view(own), view(want["findings"])
        # A rule that examines nothing says so, for both.
        same = mine == theirs and said["examined"] == want["examined"] and bool(want["kernel"]) == (len(own) < len(said["findings"]))
        causes = sum(bool(finding.get("bypassFilters")) for finding in own)
        out["counts"][name] = {"examined": said["examined"], "findings": sum(mine.values()) - causes, **({"causes": causes} if causes else {})}
        say(f"  {project:10} {name[-58:]:58} {said['examined']:6} examined {sum(mine.values()) - causes:6} findings {causes:5} causes"
            f"  {'agree' if same else 'DIFFER'}  {took:5.1f} s")
        if not same:
            out["failed"] = True
            for side, rows in (("the evaluator's alone", theirs - mine), ("the engine's alone", mine - theirs)):
                for row in list(rows)[:3]:
                    say(f"      {side}: {row[2]}:{row[4]} {row[5]}")
    if loaded:
        out["loads"], differ = wide_loads.compare(project, at["where"], at["python"], at["environment"], wide_resolve.native,
                                                  cycles("**")["no import cycle, deferred imports left out"])
        out["loaded"] = f"  {project:10} loaded by Python: {out['loads']}  {'agree' if not differ else 'DIFFER ' + str(differ[:5])}"
        out["failed"] = out["failed"] or bool(differ)
    return out


def each_judged(cache: pathlib.Path, pythons: list, minors: dict, only: list, jobs: int):
    """Each Python with what `judged` says of each project on it, as the last of them ends: `jobs` side by side, those of the most
    files first."""
    specs = {project: spec for project, spec in wide_resolve.projects(cache).items() if project in RULES and (not only or project in only)}
    files = {project: sum(1 for _ in rules.python_paths((cache / corpus / folder).resolve())) for project, (corpus, folder, _, _) in specs.items()}
    # The engine is built once, before the jobs that would each wait for it.
    wide_resolve.native([])
    # A process for each job: its memory is given back as it ends.
    pool = concurrent.futures.ProcessPoolExecutor(jobs, max_tasks_per_child=1)
    try:
        # What Python has on a cycle as it loads each, on the first interpreter: the others' venvs hold less of what a package
        # needs to load.
        started = {(python, project): pool.submit(judged, cache, python, minors[python], project, specs[project], python == pythons[0])
                   for project in sorted(specs, key=lambda project: -files[project]) for python in pythons}
        for python in pythons:
            yield python, {project: started[python, project].result() for project in specs}
    finally:
        pool.shutdown(cancel_futures=True)


def compare(cache: pathlib.Path, pythons: list, update: bool, only: list, jobs: int) -> int:
    wide.check_pins(cache)
    unknown = sorted(set(only) - set(RULES))
    if unknown:
        sys.exit(f"no rule is judged over {', '.join(unknown)}: the projects are {', '.join(RULES)}")
    expected = json.loads(EXPECTED.read_text(encoding="utf-8"))
    # Two things are compared, and each has its flag: the engine against the evaluator, and both against what was recorded.
    differ, stale = False, False
    minors = {python: ".".join(wide.interpreter_version(python).split(".")[:2]) for python in pythons}
    for python, found in each_judged(cache, pythons, minors, only, jobs):
        minor = minors[python]
        print(f"\nCPython {minor}: {len(found)} projects' facts recorded in {sum(job['facts'] for job in found.values()):.0f} s, {jobs} jobs side by side")
        print("\n".join(line for job in found.values() for line in job["lines"]), flush=True)
        differ = differ or any(job["failed"] for job in found.values())
        now = {project: job["counts"] for project, job in found.items() if job["counts"]}
        if python == pythons[0]:
            loads = {project: job["loads"] for project, job in found.items()}
            print("\n".join(job["loaded"] for job in found.values()))
            if update and not only:
                expected["loads"] = loads
            elif not only and expected.get("loads") != loads:
                print(f"  what loads differs from {EXPECTED.name}: recorded {json.dumps(expected.get('loads'))}")
                stale = True
        # On the first interpreter alone: what another reads of them is the same source.
        if not only and python == pythons[0]:
            started = time.time()
            said, was = packages_as_projects(cache, python, minor), expected.get("packages")
            print(f"  each installed package as the project: {said['judged']} judged, {said['causes']} causes, {sum(said['of a path'].values())} of a "
                  f"`__path__` in {len(said['of a path'])} packages  {time.time() - started:.0f} s")
            if update:
                expected["packages"] = said
            elif was != said:
                print(f"  the packages differ from {EXPECTED.name}:\n    recorded {json.dumps(was)}\n    now      {json.dumps(said)}")
                stale = True
        # And whether the names a rule may ask for of the standard library are said to be there.
        if not only:
            asked, wrongly = wide_names.compare(python, rules, wide_resolve.native)
            print(f"  the standard library's names: {asked}  {'each there, and no other' if not wrongly else 'WRONGLY ' + str(wrongly[:5])}")
            differ = differ or bool(wrongly)
            if update:
                expected.setdefault("names", {})[minor] = asked
            elif expected.get("names", {}).get(minor) != asked:
                print(f"  the names asked differ from {EXPECTED.name}: recorded {json.dumps(expected.get('names', {}).get(minor))}")
                stale = True
        held = expected.setdefault("rules", {})
        if only:
            print("  not every project: the counts are not held")
        elif update:
            held[minor] = now
        elif held.get(minor) != now:
            print(f"  the counts differ from {EXPECTED.name}:\n    recorded {json.dumps(held.get(minor))}\n    now      {json.dumps(now)}")
            stale = True
    if update and not differ:
        EXPECTED.write_text(json.dumps(expected, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(f"\n{EXPECTED.name} written")
    return 1 if differ else 3 if stale else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cache", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "eess-py-wide")
    parser.add_argument("command", choices=["compare"])
    parser.add_argument("pythons", nargs="+")
    parser.add_argument("--update", action="store_true", help="record the counts in wide-expected.json")
    parser.add_argument("--jobs", type=int, default=4, help="how many pairs of a Python and a project are judged side by side (4); one took 2.4 GB at the most, four together 4.6 GB")
    parser.add_argument("--only", action="append", default=[], help="while iterating: this project only (repeatable), nothing held")
    args = parser.parse_args()
    if args.only and (args.update or os.environ.get("CI")):
        parser.error("--only holds nothing: not with --update, nor where CI is set")
    return compare(args.cache, args.pythons, args.update, args.only, args.jobs)


if __name__ == "__main__":
    sys.exit(main())
