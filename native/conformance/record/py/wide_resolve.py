"""The wide comparison's resolution (plan 0686, task 28): what each import of each file of the pinned
projects names, as eess-py resolves it through the seam's own `judge`, against both of importlib's
answers in the project's own venv: the finders running nothing (`PathFinder._get_spec`, as
`resolve.py` records the fixture's), and `importlib.util.find_spec`, which imports each module's
parents (the executing oracle). The projects are `wide.py`'s, cloned by `wide.py clone`; nothing is
committed.

    python3 -I wide_resolve.py venvs <python> [<python> ...]
    python3 -I wide_resolve.py compare <python> [<python> ...] [--update]

`venvs` makes each project's venv for each interpreter, under `<cache>/venvs`: `uv sync --frozen`
where the project has a lock, else the project installed editable (Django). A lock that does not
install on an interpreter (a compiled dependency with no wheel for it yet, which does not build)
leaves the project a bare venv, the interpreter alone, with the cause: it is still resolved, where
no dependency is found, and the executing oracle's raising parents there are named apart.
Django's venv also holds the optional drivers its tests list, each installed on its own (task 29;
those that do not build are named), and its executing oracle runs as its test runner imports: with
`DJANGO_SETTINGS_MODULE=test_sqlite`, and `django.setup()` with the test package installed as an
app before a test package is imported (finding 4135).
The oracles are `resolve.py`'s, the fixture's recorder's, over absolute paths. `compare` reads each
venv's environment as eess-py's host does (ADR-026 clause 1: `sys.path` as `python -I` gives it,
the module names, the finders and `.pth` lines that run code), resolves every import with both
oracles and with eess-py (`cargo run --profile quick --example judge` in `eess-seam`), and holds the
counts, each kind of difference among them, to `wide-expected.json`'s `resolve`: any change is red
until `--update` records it on purpose. eess-py must answer as the non-executing oracle does but
where it declines by name; where the executing oracle answers otherwise, the difference is a named
cause or red. `uv` and `cargo` must be on the PATH.

Ruff's test resources are lint fixtures, not a project: their imports name nothing on purpose, so
they are not resolved, and counted; so are a corpus's files no project holds.
Each venv carries its fingerprint (the interpreter, uv, the lock or the requirements and the date
they are resolved as of, the pinned commit): `compare` refuses one made from other inputs.
`--no-executing` and `--only` are for iterating: they hold nothing, write their report apart, and
are refused where `CI` is set.
"""

import argparse
import ast
import collections
import concurrent.futures
import importlib.util
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import time

# `wide.py` and `facts.py` are loaded from here: no bytecode written beside them.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
NATIVE = HERE.parents[2]
EXPECTED = HERE / "wide-expected.json"


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


wide = load("wide")
# The oracles are the fixture recorder's, over the venv's path and absolute paths.
resolve = load("resolve")

# name: (corpus, project folder, roots in it, how its venv is made). The roots are this job's own
# choice, each the folder a test run puts on `sys.path` (the derivation is section E's).
PROJECTS = {
    "fastapi": ("fastapi", ".", ["."], "sync"),
    "pydantic": ("pydantic", ".", ["."], "sync"),
    "attrs": ("attrs", ".", ["src", "."], "sync"),
    # Django's tests run from `tests/` (`runtests.py` puts it first), and it has no lock.
    "django": ("django", ".", [".", "tests"], "editable"),
}
# What a project's own test run gives its imports beyond its lock (task 29; finding 4135): Django's
# tests run with their settings module, and its optional drivers, each requirement installed on its
# own, so one that does not build (a system library it needs) leaves the others.
EXTRAS = {"django": ["tests/requirements/py3.txt", "tests/requirements/postgres.txt",
                     "tests/requirements/mysql.txt", "tests/requirements/oracle.txt"]}
SETTINGS = {"django": {"DJANGO_SETTINGS_MODULE": "test_sqlite"}}
# What Django's runner does before it imports a test package (`tests/runtests.py` at the pinned
# commit: `ALWAYS_INSTALLED_APPS`, `CONTRIB_TESTS_TO_APPS`, then the test package as an app, then
# `django.setup()`), run before each import of one: a test package's models are imported only so.
# Django's own modules are imported without it, as before any setup (each setup costs a process
# about 0.1 s of the oracle's time).
DJANGO_SETUP = """
import os

# Imports nothing unless it sets up: a module the prelude imported would answer from `sys.modules`
# (Django imports `collections.abc`, which 3.15's `find_spec` then gives as frozen).
app = MODULE.split(".")[0]
if os.path.isdir(os.path.join(ROOTS[1], app)):
    import django
    from django.conf import settings

    installed = [
        "django.contrib.contenttypes",
        "django.contrib.auth",
        "django.contrib.sites",
        "django.contrib.sessions",
        "django.contrib.messages",
        "django.contrib.admin.apps.SimpleAdminConfig",
        "django.contrib.staticfiles",
    ]
    contrib = {
        "deprecation": ["django.contrib.flatpages", "django.contrib.redirects"],
        "flatpages_tests": ["django.contrib.flatpages"],
        "redirects_tests": ["django.contrib.redirects"],
    }
    settings.INSTALLED_APPS = installed + contrib.get(app, []) + [app]
    django.setup()
"""
PRELUDE = {"django": DJANGO_SETUP}
# The requirements of `EXTRAS` that did not install, one a line, in the venv.
MISSING = ".eess-wide-missing"
# The corpora no project of which is resolved, and why: their files are counted apart.
NOT_RESOLVED = {"ruff": "Ruff's lint fixtures"}
# Django and its extras are resolved as PyPI stood on this date (`uv --exclude-newer`): the
# projects with a lock are pinned by it, and this pins the one without.
EXCLUDE_NEWER = "2026-12-14T00:00:00Z"


def projects(cache: pathlib.Path) -> dict:
    """`PROJECTS`, and each LangChain library that carries its own lock, as its own project."""
    found = dict(PROJECTS)
    libs = cache / "langchain" / "libs"
    for lock in sorted(libs.rglob("uv.lock")):
        folder = lock.parent.relative_to(cache / "langchain").as_posix()
        found["langchain/" + lock.parent.relative_to(libs).as_posix()] = ("langchain", folder, ["."], "sync")
    return found


def venv_of(cache: pathlib.Path, project: str, minor: str) -> pathlib.Path:
    return cache / "venvs" / f"{project.replace('/', '-')}-{minor}"


# Written in a venv once made, as JSON: its fingerprint, and `bare`, null where the install
# succeeded, else why the venv was made bare (the interpreter alone) in place of the one a failed
# install left half made.
MADE = ".eess-wide-made"
# What uv says when a lock cannot install on this Python: a dependency with no wheel for it that
# does not build. Any other failure (the network, the disk) stops `venvs`.
CANNOT_INSTALL = ("Failed to build", "doesn't have a source distribution or wheel")


def fingerprint(cache: pathlib.Path, project: str, spec: tuple, python: str) -> dict:
    """What a venv is made from: a venv made from anything else is not compared."""
    import hashlib
    corpus, folder, _, how = spec
    where = cache / corpus / folder
    sources = [where / "uv.lock"] if how == "sync" else [where / "pyproject.toml", *(where / f for f in EXTRAS.get(project, []))]
    digest = hashlib.sha256()
    for source in sources:
        digest.update(source.read_bytes())
    uv = subprocess.run(["uv", "--version"], check=True, capture_output=True, text=True).stdout.strip()
    return {"python": wide.interpreter_version(python), "uv": uv, "inputs": digest.hexdigest(),
            "commit": wide.CORPORA[corpus][2], "exclude-newer": None if how == "sync" else EXCLUDE_NEWER}


def make_venv(cache: pathlib.Path, project: str, spec: tuple, python: str, minor: str) -> tuple[str, float, str]:
    corpus, folder, _, how = spec
    where = cache / corpus / folder
    venv = venv_of(cache, project, minor)
    started = time.time()
    env = {**os.environ, "UV_PROJECT_ENVIRONMENT": str(venv)}
    if how == "sync":
        command = ["uv", "sync", "-q", "--frozen", "--project", str(where), "--python", python]
    else:
        subprocess.run(["uv", "venv", "-q", "--clear", "--python", python, str(venv)], check=True, env=env)
        command = ["uv", "pip", "install", "-q", "--exclude-newer", EXCLUDE_NEWER,
                   "--python", str(venv / "bin" / "python"), "-e", str(where)]
    (venv / MADE).unlink(missing_ok=True)
    made = fingerprint(cache, project, spec, python)
    result = subprocess.run(command, env=env, capture_output=True, text=True)
    if result.returncode == 0:
        missing = extras(where, venv, project, env)
        (venv / MADE).write_text(json.dumps({"fingerprint": made, "bare": None}), encoding="utf-8")
        outcome = "ok" + (f" (did not install: {', '.join(missing)})" if missing else "")
    elif not any(cause in result.stderr for cause in CANNOT_INSTALL):
        outcome = "failed: " + result.stderr.strip()[-300:]
    else:
        # A lock that does not install on this Python (a compiled dependency with no wheel for it
        # yet): the project is still resolved, in a bare venv, where no dependency is found.
        causes = [line.strip() for line in result.stderr.splitlines() if "error" in line.lower() or "failed" in line.lower()]
        cause = " | ".join(causes[:2])[:300]
        subprocess.run(["uv", "venv", "-q", "--clear", "--python", python, str(venv)], check=True, env=env)
        (venv / MADE).write_text(json.dumps({"fingerprint": made, "bare": cause}), encoding="utf-8")
        outcome = "bare: " + cause
    return project, time.time() - started, outcome


def extras(where: pathlib.Path, venv: pathlib.Path, project: str, env: dict) -> list[str]:
    """`EXTRAS`' requirements, each on its own; those that did not install, written to `MISSING`."""
    missing = []
    for listed in EXTRAS.get(project, []):
        for line in (where / listed).read_text(encoding="utf-8").splitlines():
            requirement = line.split("#")[0].strip()
            if not requirement:
                continue
            done = subprocess.run(["uv", "pip", "install", "-q", "--exclude-newer", EXCLUDE_NEWER,
                                   "--python", str(venv / "bin" / "python"), requirement],
                                  env=env, capture_output=True, text=True)
            if done.returncode != 0:
                missing.append(requirement.split(";")[0].strip())
    (venv / MISSING).write_text("".join(f"{m}\n" for m in missing), encoding="utf-8")
    return missing


def venvs(cache: pathlib.Path, pythons: list[str]) -> int:
    wide.check_pins(cache)
    failed = 0
    for python in pythons:
        minor = ".".join(wide.interpreter_version(python).split(".")[:2])
        found = projects(cache)
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            done = pool.map(lambda item: make_venv(cache, item[0], item[1], python, minor), found.items())
            for project, took, outcome in done:
                print(f"{minor} {project:36} {took:6.1f} s  {outcome}")
                # A bare venv is held by name in `wide-expected.json`, so `compare` judges it.
                failed += outcome.startswith("failed")
    return 1 if failed else 0


# Runs in the venv's interpreter, `-I`: what eess-py's host reads of it (ADR-026 clause 1).
ENVIRONMENT = r"""
import _imp, importlib.machinery as machinery, json, os, site, sys

own = ("_frozen_importlib", "_frozen_importlib_external")
finders = []
for finder in sys.meta_path:
    kind = finder if isinstance(finder, type) else type(finder)
    if kind.__module__ not in own:
        finders.append(f"{kind.__module__}.{kind.__qualname__}")
lines = []
for folder in site.getsitepackages():
    if os.path.isdir(folder):
        for name in sorted(os.listdir(folder)):
            if name.endswith(".pth"):
                with open(os.path.join(folder, name), encoding="utf-8", errors="replace") as pth:
                    lines += [line.rstrip("\n") for line in pth if line.startswith(("import ", "import\t"))]
print(json.dumps({
    "version_info": list(sys.version_info[:3]),
    "sys_path": sys.path,
    "builtin_module_names": sorted(sys.builtin_module_names),
    "frozen_module_names": sorted(_imp._frozen_module_names()),
    "frozen_package_names": sorted(n for n in _imp._frozen_module_names() if _imp.is_frozen_package(n)),
    "stdlib_module_names": sorted(sys.stdlib_module_names),
    "extension_suffixes": machinery.EXTENSION_SUFFIXES,
    "meta_path_finders": finders,
    "pth_import_lines": lines,
}))
"""

# How long one executing answer may take: a parent that waits on the network or a terminal is a
# cause, named, never a hang of the job.
TIMEOUT = 60

# The differences whose cause is named, each with where it is decided. The executing oracle imports
# a module's parents: where one raises, it answers nothing past it (finding 4135).
RAISES = "a parent raises when imported, which the executing oracle cannot answer past (finding 4135)"
KNOWN = {
    "executing oracle: GeoDjango, without the GDAL and GEOS libraries":
        "`django.contrib.gis` raises `ImproperlyConfigured` where the system has no GDAL or GEOS library, which no venv installs",
    "executing oracle: a parent raises ModuleNotFoundError":
        "a parent imports a dependency the venv does not hold (LangChain's optional integrations); " + RAISES,
    "executing oracle: a parent raises ImportError": RAISES,
    "executing oracle: a parent raises Exception": RAISES,
    "executing oracle: os.path, which os puts in sys.modules":
        "the module a standard-library parent puts in sys.modules, the standard library's by its name (decision 1)",
    "not UTF-8 (task 8)": "an encoding other than UTF-8, declined until task 8 reads it",
}
for _kind in list(KNOWN):
    if _kind.startswith("executing oracle: a parent raises"):
        KNOWN["bare venv: " + _kind] = "the lock does not install on this Python, so no dependency is found; " + RAISES


def python_of(venv: pathlib.Path) -> str:
    return str(venv / "bin" / "python")


def environment_of(python: str) -> dict:
    out = subprocess.run([python, "-I", "-c", ENVIRONMENT], check=True, capture_output=True, text=True,
                         cwd=tempfile.gettempdir()).stdout
    return json.loads(out)


def files_of(cache: pathlib.Path, spec: tuple, nested: list[pathlib.Path]) -> list[str]:
    corpus, folder, _, _ = spec
    where = (cache / corpus / folder).resolve()
    found = []
    for path in where.rglob("*"):
        if path.suffix not in (".py", ".pyi") or ".git" in path.parts or not path.is_file():
            continue
        if any(path.is_relative_to(other) for other in nested if other != where and other.is_relative_to(where)):
            continue
        found.append(str(path))
    return sorted(found)


def oracle(python: str, roots: list[str], environment: dict, files: list[str]) -> dict:
    return resolve.ask(python, roots, environment["sys_path"], files, "/", None)["imports"]


def executing(python: str, roots: list[str], environment: dict, module: str, name, project: str) -> dict:
    return resolve.ask_executing(python, roots, environment["sys_path"], module, name, None, TIMEOUT,
                                 SETTINGS.get(project), PRELUDE.get(project))


def as_the_report_writes(answer: dict, cwd: str) -> dict:
    """`answer` with each finding's file written from the working directory `cwd`, as the kernel's report writes it, once
    it is seen to be absolute and normal (no `.` or `..` part), as the kernel's diff filter compares it string to string
    (the review of bug 0788, its F3): a finding names its file by its absolute path, as eess-ts's and eess-md's do (bug 0788), and
    the evaluator names it from the working directory, as a person reads it. A finding of no file names none."""
    for finding in answer.get("findings", []):
        file = finding.get("file")
        if file:
            if not os.path.isabs(file) or file != os.path.normpath(file):
                sys.exit(f"a finding names its file by its absolute path, normal (bug 0788): {finding}")
            finding["file"] = os.path.relpath(file, cwd).replace(os.sep, "/")
    return answer


def native(requests: list[dict], kept: bool = False) -> list[dict]:
    """Each request's answer, each on a fresh handle; or, `kept`, on one handle per project folder that every
    request of that folder is asked on, as `eess check` and pytest ask a project's rules (plan 0795)."""
    result = subprocess.run(
        ["cargo", "run", "-q", "--profile", "quick", "--offline", "--locked", "-p", "eess-seam",
         "--no-default-features", "--features", "py", "--example", "judge", *(["--", "--kept"] if kept else [])],
        cwd=NATIVE, input="".join(json.dumps(r) + "\n" for r in requests), capture_output=True, text=True,
    )
    if result.returncode != 0:
        sys.exit("the native example stopped:\n" + result.stderr[-2000:])
    answers = []
    for request, line in zip(requests, filter(None, result.stdout.split("\n")), strict=True):
        answer = json.loads(line)
        if "stdout" not in answer:
            sys.exit(f"eess-py did not judge a request: {line[:2000]}")
        answers.append(as_the_report_writes(json.loads(answer["stdout"]), request["cwd"]))
    return answers


def utf8(file: str) -> bool:
    try:
        pathlib.Path(file).read_bytes().decode("utf-8")
        return True
    except UnicodeDecodeError:
        return False


# GeoDjango's error without its system libraries, by the first line of its message.
GEODJANGO = ("Could not find the GDAL library", "Could not find the GEOS library")


def executing_kind(key: tuple, theirs: dict, resolved: dict) -> tuple[str, dict | None]:
    """What kind of difference the executing oracle's answer is, and the error it names. An error
    is the cause only where the parts it left answered agree with eess-py: a module the oracle
    answered otherwise is a difference, whatever its submodule raised."""
    sub = theirs.get("submodule") or {}
    error = theirs if theirs["found"] == "error" else sub if sub.get("found") == "error" else None
    if error is sub and projected({**theirs, "submodule": None}) != projected({**resolved, "submodule": None}):
        error = None
    if key[1] == "os.path" and theirs["found"] == "frozen" and resolved["found"] == "stdlib":
        return "executing oracle: os.path, which os puts in sys.modules", None
    if error is None:
        return f"executing oracle: {theirs['found']} where eess-py {resolved['found']}", None
    if error["error"] == "ImproperlyConfigured" and error.get("message", "").startswith(GEODJANGO):
        return "executing oracle: GeoDjango, without the GDAL and GEOS libraries", error
    return f"executing oracle: a parent raises {error['error']}", error


def projected(row: dict) -> dict:
    """What both oracles answer of an import: as `tests/resolve_cases.rs` projects it."""
    out = {key: row[key] for key in ("module", "found", "path", "package", "portions") if key in row}
    out["submodule"] = None if row.get("submodule") is None else projected(row["submodule"])
    return out


def key_of(row: dict) -> tuple:
    return row["line"], row["level"], row["import"] or "", row["name"] or ""


def compare(cache: pathlib.Path, pythons: list[str], update: bool, run_executing: bool = True,
            only: list[str] | None = None) -> int:
    wide.check_pins(cache)
    every = projects(cache)
    unknown = sorted(set(only or []) - set(every))
    if unknown:
        sys.exit(f"no project {', '.join(unknown)}: the projects are {', '.join(every)}")
    found = {name: spec for name, spec in every.items() if not only or name in only}
    folders = [(cache / c / f).resolve() for c, f, _, _ in every.values()]
    expected = json.loads(EXPECTED.read_text(encoding="utf-8")) if EXPECTED.exists() else {}
    failed = False
    for python in pythons:
        minor = ".".join(wide.interpreter_version(python).split(".")[:2])
        started = time.time()
        plans, bare, missing = {}, [], {}
        for project, spec in found.items():
            venv = venv_of(cache, project, minor)
            if not venv.exists():
                sys.exit(f"{project}: no venv for {minor}: run `wide_resolve.py venvs`")
            if not (venv / MADE).exists():
                sys.exit(f"{project}: its {minor} venv is half made: run `wide_resolve.py venvs`")
            made = json.loads((venv / MADE).read_text(encoding="utf-8"))
            if made["fingerprint"] != fingerprint(cache, project, spec, python):
                sys.exit(f"{project}: its {minor} venv was made from other inputs ({made['fingerprint']}): "
                         "run `wide_resolve.py venvs`")
            if made["bare"]:
                bare.append(project)
            if (venv / MISSING).exists():
                missing[project] = (venv / MISSING).read_text(encoding="utf-8").split()
            corpus, folder, roots, _ = spec
            where = (cache / corpus / folder).resolve()
            plans[project] = {
                "python": python_of(venv), "where": where, "roots": [str(where / r) for r in roots],
                "environment": environment_of(python_of(venv)), "files": files_of(cache, spec, folders),
            }
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count() or 1) as pool:
            oracles = dict(zip(plans, pool.map(
                lambda p: oracle(p["python"], p["roots"], p["environment"], p["files"]), plans.values())))
        recorded = time.time() - started
        started = time.time()
        requests = [{"version": "eess-plan/1", "dialect": "eess-py", "op": "resolve", "cwd": str(p["where"]),
                     "environment": p["environment"], "roots": [{"path": r, "reason": "wide"} for r in p["roots"]],
                     "files": p["files"]} for p in plans.values()]
        ours = dict(zip(plans, native(requests)))
        read = time.time() - started
        kinds = collections.defaultdict(list)
        counts = collections.Counter()
        asks = {}
        if not only:
            held_files = {file for plan in plans.values() for file in plan["files"]}
            for path in wide.files(cache):
                if path not in held_files:
                    corpus = pathlib.Path(path).relative_to(cache).parts[0]
                    counts[f"files not resolved ({NOT_RESOLVED[corpus]})" if corpus in NOT_RESOLVED
                           else "files in no project"] += 1
        for project, plan in plans.items():
            by_file = {answer["file"]: answer for answer in ours[project]["files"]}
            for file in plan["files"]:
                want, got = oracles[project][file], by_file[file]
                if isinstance(want, dict) or "imports" not in got:
                    counts["files not parsed by both"] += isinstance(want, dict) and "imports" not in got
                    if isinstance(want, dict) != ("imports" not in got):
                        kinds["not UTF-8 (task 8)" if got.get("declined") == "not-utf-8" and not utf8(file) else "parsed by one only"].append((file, f"CPython {want if isinstance(want, dict) else 'parsed'}, eess-py {dict((k, v) for k, v in got.items() if k != 'file')}"))
                    continue
                counts["files"] += 1
                counts["files no root names (a part of the path is not a name)"] += got["module"] is None
                mine = sorted(({**{k: v for k, v in row.items() if k != "resolved"}, **row["resolved"]}
                               for row in got["imports"]), key=key_of)
                theirs = sorted(want, key=key_of)
                if [key_of(r) for r in mine] != [key_of(r) for r in theirs]:
                    kinds["the imports read differ"].append((file, ""))
                    continue
                for resolved, oracle_said in zip(mine, theirs):
                    counts["imports"] += 1
                    counts["relative imports that name no module"] += resolved["level"] > 0 and resolved["module"] is None
                    where = f"{file}:{resolved['line']}"
                    declined = resolved if resolved["found"] == "declined" else resolved.get("submodule") or {}
                    if declined.get("found") == "declined":
                        # Declined by name (ADR-026): counted by its reason, and never where the
                        # finders the data shows find a file.
                        counts[f"declined: {declined['reason']}" + (" (a submodule)" if declined is not resolved else "")] += 1
                        said = oracle_said if declined is resolved else oracle_said.get("submodule") or {"found": "not-found"}
                        if declined["reason"] in ("meta-path-finder", "pth-import") and said["found"] != "not-found":
                            kinds["declined where importlib finds it"].append((where, json.dumps(said)))
                        if declined is resolved:
                            continue
                        # The rest is compared; the submodule eess-py declined is not the executing
                        # oracle's to judge either.
                        resolved = {**resolved, "submodule": oracle_said.get("submodule"), "submodule declined": True}
                        oracle_said = {**oracle_said, "submodule declined": True}
                    if resolved != oracle_said:
                        fields = sorted(k for k in set(resolved) | set(oracle_said) if resolved.get(k) != oracle_said.get(k))
                        kinds[f"non-executing oracle: {', '.join(fields)}"].append(
                            (where, f"CPython {json.dumps(oracle_said)[:300]}, eess-py {json.dumps(resolved)[:300]}"))
                        continue
                    if resolved["module"] is not None:
                        asks.setdefault((project, resolved["module"], resolved["name"]), []).append((where, resolved))
        started = time.time()
        if not run_executing:
            asks = {}
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count() or 1) as pool:
            said = dict(zip(asks, pool.map(
                lambda key: executing(plans[key[0]]["python"], plans[key[0]]["roots"], plans[key[0]]["environment"],
                                      key[1], key[2], key[0]), asks)))
        ran = time.time() - started
        for key, places in asks.items():
            theirs = said[key]
            for where, resolved in places:
                counts["imports asked of the executing oracle"] += 1
                if resolved.get("submodule declined"):
                    theirs, resolved = {**theirs, "submodule": None}, {**resolved, "submodule": None}
                if projected(theirs) != projected(resolved):
                    kind, error = executing_kind(key, theirs, resolved)
                    if key[0] in bare and error:
                        kind = "bare venv: " + kind
                    kinds[kind].append((where, f"executing {json.dumps(projected(theirs))[:300]}, eess-py {json.dumps(projected(resolved))[:300]}"))
        differ = sum(len(v) for k, v in kinds.items() if k not in KNOWN)
        print(f"\nCPython {minor}: {len(plans)} projects, {counts['files']} files, {counts['imports']} imports"
              f" ({len(asks)} distinct for the executing oracle); recorded in {recorded:.0f} s, eess-py in {read:.0f} s,"
              f" executed in {ran:.0f} s")
        counts["projects in a bare venv (their lock does not install)"] = len(bare)
        partial = not run_executing or bool(only)
        if bare:
            print(f"  in a bare venv on {minor}, as their locks do not install: {', '.join(bare)}")
        for what, count in sorted(counts.items()):
            print(f"  {count:7}  {what}")
        for kind, where in sorted(kinds.items(), key=lambda item: -len(item[1])):
            print(f"  {len(where):7}  {kind}" + (f"  (known: {KNOWN[kind]})" if kind in KNOWN else ""))
            if kind not in KNOWN:
                for place, example in where[:3]:
                    print(f"             {place}  {example}"[:400])
        # An iteration's report is written apart: the full run's is the evidence the plan cites.
        report = cache / (f"report-resolve-{minor}-iteration.json" if partial else f"report-resolve-{minor}.json")
        report.write_text(json.dumps({k: v for k, v in kinds.items()}, indent=1), encoding="utf-8")
        print(f"  {differ} imports differ; every difference in {report}")
        failed |= differ > 0
        now = {"counts": dict(sorted(counts.items())), "kinds": {k: len(v) for k, v in sorted(kinds.items())},
               "bare venvs": sorted(bare), "extras not installed": dict(sorted(missing.items()))}
        held = expected.setdefault("resolve", {})
        if partial:
            print("  the executing oracle not run, or not every project: the counts are not held")
        elif update:
            held[minor] = now
        elif held.get(minor) != now:
            print(f"  the counts differ from {EXPECTED.name}:\n    recorded {json.dumps(held.get(minor))}\n    now      {json.dumps(now)}")
            failed = True
    if update:
        EXPECTED.write_text(json.dumps(expected, indent=1, sort_keys=True) + "\n", encoding="utf-8")
        print(f"\n{EXPECTED.name} written")
    return 1 if failed else 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cache", type=pathlib.Path, default=pathlib.Path.home() / ".cache" / "eess-py-wide")
    parser.add_argument("command", choices=["venvs", "compare"])
    parser.add_argument("pythons", nargs="+")
    parser.add_argument("--update", action="store_true", help="record the counts in wide-expected.json")
    parser.add_argument("--no-executing", action="store_true",
                        help="while iterating: the non-executing oracle only, nothing held or recorded")
    parser.add_argument("--only", action="append", help="while iterating: this project only (repeatable), nothing held")
    args = parser.parse_args()
    if args.update and (args.no_executing or args.only):
        parser.error("--update records every project's counts with both oracles: not with --no-executing or --only")
    if os.environ.get("CI") and (args.no_executing or args.only):
        parser.error("--no-executing and --only hold nothing: not where CI is set")
    if args.command == "venvs":
        return venvs(args.cache, args.pythons)
    return compare(args.cache, args.pythons, args.update, not args.no_executing, args.only)


if __name__ == "__main__":
    sys.exit(main())
